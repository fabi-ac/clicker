//! Verdrahtung der Teile: Eingabe-Hook, Zustandsautomat, Engine und die
//! regelmäßigen Systemabfragen (Berechtigungen, Vordergrundfenster, Tastenstand).

use crate::config::{self, ConfigPatch, Mode};
use crate::engine::{Command, EngineEvent, EngineHandle, StopReason};
use crate::error::ErrorCode;
use crate::platform::{
    Clock, HookEvent, InputEvent, InputHook, InputSink, PermissionKind, Permissions, Platform,
    Trigger,
};
use crate::state::{CaptureResult, Effect, Input, Machine, Phase, Snapshot};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

/// Abstand der Systemabfragen im Betrieb.
pub const TICK_INTERVAL: Duration = Duration::from_millis(250);

/// Nach dieser Zeit endet die Auswahl des Zielfensters ohne Ergebnis.
pub const SELECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Meldung an die Oberfläche.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    State(Snapshot),
    Capture(CaptureResult),
    Error(ErrorCode),
}

/// Empfängt Meldungen in der Reihenfolge der Zustandsänderungen. Der Aufruf kommt von
/// wechselnden Threads und unter der Sperre des Automaten: Der Empfänger darf den
/// `Controller` nicht aufrufen.
pub type Listener = Box<dyn Fn(Notice) + Send + Sync>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Zustand der Systemabfragen. Die Sperre darum sorgt dafür, dass nie zwei Abfragen
/// gleichzeitig laufen.
struct Watch {
    hook: Option<Box<dyn InputHook>>,
    permissions: Option<Permissions>,
    /// Der Automat weiß, dass der Hook fehlt.
    hook_down: bool,
    /// Die letzte Abfrage sah den gehaltenen Hotkey als nicht gedrückt.
    release_seen: bool,
    /// Zeitpunkt, an dem eine Abfrage die Zielauswahl zum ersten Mal sah.
    selecting_since: Option<Duration>,
}

struct Shared {
    me: Weak<Shared>,
    platform: Arc<dyn Platform>,
    clock: Arc<dyn Clock>,
    machine: Mutex<Machine>,
    engine: Mutex<Option<EngineHandle>>,
    watch: Mutex<Watch>,
    /// Vom Hook gemeldeter Ausfall, den die nächste Abfrage aufräumt.
    hook_lost: AtomicBool,
    config_path: PathBuf,
    listener: Listener,
    own_pid: u32,
}

impl Shared {
    /// Ein Mausklick auf das eigene Fenster während der Aufnahme gilt der Oberfläche
    /// (etwa dem Button „Abbrechen“) und wird nicht zum Hotkey.
    fn is_click_on_own_window_while_capturing(&self, input: InputEvent) -> bool {
        let (InputEvent::Down(trigger) | InputEvent::Up(trigger)) = input;
        matches!(trigger, Trigger::Mouse(_))
            && lock(&self.machine).snapshot().phase == Phase::Capturing
            && self.platform.pointer_over_own_window()
    }

    fn dispatch(&self, input: Input) {
        let mut machine = lock(&self.machine);
        let before = machine.snapshot();
        let effects = machine.apply(input);
        self.finish(&mut machine, before, effects);
    }

    /// Führt die Effekte aus und meldet Änderungen. Läuft unter der Sperre des Automaten,
    /// damit Befehle an die Engine und Meldungen in der richtigen Reihenfolge bleiben.
    fn finish(&self, machine: &mut Machine, before: Snapshot, effects: Vec<Effect>) {
        let mut notices = Vec::new();
        for effect in effects {
            match effect {
                Effect::EngineStart(params, run) => {
                    if !self.send(Command::Start(params, run)) {
                        machine.apply(Input::EngineStopped(StopReason::PlatformError, run));
                    }
                }
                Effect::EngineUpdate(params) => {
                    self.send(Command::Update(params));
                }
                Effect::EngineStop => {
                    self.send(Command::Stop);
                }
                Effect::SaveConfig => {
                    if config::save(&self.config_path, machine.config()).is_err() {
                        notices.push(Notice::Error(ErrorCode::PlatformError));
                    }
                }
                Effect::Capture(result) => notices.push(Notice::Capture(result)),
                Effect::Error(code) => notices.push(Notice::Error(code)),
            }
        }
        let after = machine.snapshot();
        if after != before {
            (self.listener)(Notice::State(after));
        }
        for notice in notices {
            (self.listener)(notice);
        }
    }

    fn send(&self, command: Command) -> bool {
        lock(&self.engine)
            .as_ref()
            .is_some_and(|engine| engine.send(command))
    }

    fn sink(&self) -> InputSink {
        let me = self.me.clone();
        Box::new(move |event| {
            let Some(shared) = me.upgrade() else {
                return;
            };
            match event {
                HookEvent::Input(input) => {
                    if !shared.is_click_on_own_window_while_capturing(input) {
                        shared.dispatch(Input::Physical(input));
                    }
                }
                HookEvent::Lost => {
                    shared.hook_lost.store(true, Ordering::SeqCst);
                    shared.dispatch(Input::HookLost);
                }
            }
        })
    }

    /// Eine Runde Systemabfragen. Hält die Sperre des Automaten nie, während ein Hook
    /// endet: Dessen Thread kann gerade auf genau diese Sperre warten.
    fn tick(&self) {
        let mut watch = lock(&self.watch);

        let permissions = self.platform.permissions();
        if watch.permissions != Some(permissions) {
            watch.permissions = Some(permissions);
            self.dispatch(Input::Permissions(permissions));
        }

        if self.hook_lost.swap(false, Ordering::SeqCst) {
            watch.hook = None;
            watch.hook_down = true;
        }
        if !permissions.all() {
            watch.hook = None;
        } else if watch.hook.is_none() {
            match self.platform.start_input_hook(self.sink()) {
                Ok(hook) => {
                    watch.hook = Some(hook);
                    if watch.hook_down {
                        watch.hook_down = false;
                        self.dispatch(Input::HookRestored);
                    }
                }
                Err(_) => {
                    if !watch.hook_down {
                        watch.hook_down = true;
                        self.dispatch(Input::HookLost);
                    }
                }
            }
        }

        let (snapshot, hotkey_held) = {
            let machine = lock(&self.machine);
            let snapshot = machine.snapshot();
            let held = snapshot
                .config
                .hotkey
                .as_ref()
                .is_some_and(|hotkey| machine.holds(hotkey.trigger));
            (snapshot, held)
        };

        if snapshot.selecting_target {
            let now = self.clock.now();
            let since = *watch.selecting_since.get_or_insert(now);
            if now.saturating_sub(since) >= SELECT_TIMEOUT {
                watch.selecting_since = None;
                self.dispatch(Input::CancelSelect);
            } else if let Ok(Some(target)) = self.platform.foreground() {
                let is_self = target.id.pid == self.own_pid;
                self.dispatch(Input::Foreground { target, is_self });
            }
        } else {
            watch.selecting_since = None;
        }

        // Abgleich für ein Loslassen, das dem Hook entgangen ist: Der Automat hält den
        // Hotkey für gedrückt, das System nicht. Erst die zweite Abfrage in Folge zählt,
        // weil das System den Tastenstand kurz nach dem Druck noch nicht nachgeführt hat.
        let trigger = snapshot.config.hotkey.as_ref().map(|hotkey| hotkey.trigger);
        let released = match trigger {
            Some(trigger)
                if snapshot.phase == Phase::Running
                    && snapshot.config.mode == Mode::Hold
                    && hotkey_held =>
            {
                (self.platform.is_pressed(trigger) == Some(false)).then_some(trigger)
            }
            _ => None,
        };
        match released {
            Some(trigger) if watch.release_seen => {
                watch.release_seen = false;
                self.dispatch(Input::Physical(InputEvent::Up(trigger)));
            }
            other => watch.release_seen = other.is_some(),
        }
    }
}

/// Besitzt Engine, Hook und den Thread für die Systemabfragen. Drop beendet alles und
/// gibt eine synthetisch gedrückte Maustaste frei.
pub struct Controller {
    shared: Arc<Shared>,
    stop: Option<Sender<()>>,
    ticker: Option<JoinHandle<()>>,
}

impl Controller {
    pub fn start(
        platform: Arc<dyn Platform>,
        clock: Arc<dyn Clock>,
        config_path: PathBuf,
        listener: Listener,
        interval: Duration,
    ) -> std::io::Result<Controller> {
        let (config, settings_error) = config::load(&config_path);
        let machine = Machine::new(
            config,
            platform.keymap(),
            platform.permissions(),
            settings_error.is_some(),
        );
        let shared = Arc::new_cyclic(|me| Shared {
            me: me.clone(),
            platform: platform.clone(),
            clock: clock.clone(),
            machine: Mutex::new(machine),
            engine: Mutex::new(None),
            watch: Mutex::new(Watch {
                hook: None,
                permissions: None,
                hook_down: false,
                release_seen: false,
                selecting_since: None,
            }),
            hook_lost: AtomicBool::new(false),
            config_path,
            listener,
            own_pid: std::process::id(),
        });

        let for_engine = Arc::downgrade(&shared);
        let engine = EngineHandle::spawn(
            platform,
            clock,
            Box::new(move |event, run| {
                if let Some(shared) = for_engine.upgrade() {
                    let EngineEvent::Stopped(reason) = event;
                    shared.dispatch(Input::EngineStopped(reason, run));
                }
            }),
        )?;
        *lock(&shared.engine) = Some(engine);

        shared.tick();

        let (stop, stopped) = mpsc::channel::<()>();
        let for_ticker = shared.clone();
        let ticker = std::thread::Builder::new()
            .name("watch".into())
            .spawn(move || {
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(interval) {
                    for_ticker.tick();
                }
            })?;
        Ok(Controller {
            shared,
            stop: Some(stop),
            ticker: Some(ticker),
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.shared.machine).snapshot()
    }

    pub fn input(&self, input: Input) {
        self.shared.dispatch(input);
    }

    pub fn update_config(&self, patch: &ConfigPatch) -> Result<Snapshot, ErrorCode> {
        let mut machine = lock(&self.shared.machine);
        let before = machine.snapshot();
        let effects = machine.update_config(patch)?;
        self.shared.finish(&mut machine, before, effects);
        Ok(machine.snapshot())
    }

    /// Fragt Berechtigungen, Hook und Vordergrundfenster sofort ab.
    pub fn check_now(&self) {
        self.shared.tick();
    }

    pub fn open_permission_settings(&self, kind: PermissionKind) -> Result<(), ErrorCode> {
        self.shared
            .platform
            .open_permission_settings(kind)
            .map_err(|_| ErrorCode::PlatformError)
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        // Reihenfolge: erst die Abfragen, dann der Hook, zuletzt die Engine. Keiner der
        // Schritte hält dabei die Sperre des Automaten.
        self.stop = None;
        if let Some(ticker) = self.ticker.take() {
            let _ = ticker.join();
        }
        let hook = lock(&self.shared.watch).hook.take();
        drop(hook);
        let engine = lock(&self.shared.engine).take();
        drop(engine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Hotkey};
    use crate::platform::mock::MockPlatform;
    use crate::platform::{MouseButton, SystemClock, Target, TargetId, Trigger};
    use crate::state::BlockReason;
    use std::sync::atomic::AtomicU32;

    const F: Trigger = Trigger::Key(70);
    /// So lang, dass der Abfrage-Thread im Test nie von selbst läuft.
    const NEVER: Duration = Duration::from_secs(3600);

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    struct Fixture {
        platform: Arc<MockPlatform>,
        notices: Arc<Mutex<Vec<Notice>>>,
        path: PathBuf,
        controller: Controller,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn temp_path() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "fabi-clicker-controller-{}-{n}.json",
            std::process::id()
        ))
    }

    /// Einstellungen mit Hotkey F und 20 CPS im Hold-Modus.
    fn hold_config() -> Config {
        Config {
            cps: 20.0,
            hotkey: Some(Hotkey {
                trigger: F,
                label: "Key 70".into(),
            }),
            ..Config::default()
        }
    }

    fn fixture_with(platform: Arc<MockPlatform>, config: Option<Config>) -> Fixture {
        let path = temp_path();
        if let Some(config) = config {
            config::save(&path, &config).unwrap();
        }
        let notices = Arc::new(Mutex::new(Vec::new()));
        let sink = notices.clone();
        let controller = Controller::start(
            platform.clone(),
            Arc::new(SystemClock::new()),
            path.clone(),
            Box::new(move |notice| sink.lock().unwrap().push(notice)),
            NEVER,
        )
        .unwrap();
        Fixture {
            platform,
            notices,
            path,
            controller,
        }
    }

    fn fixture() -> Fixture {
        fixture_with(MockPlatform::new(), Some(hold_config()))
    }

    fn down(trigger: Trigger) -> HookEvent {
        HookEvent::Input(InputEvent::Down(trigger))
    }

    fn up(trigger: Trigger) -> HookEvent {
        HookEvent::Input(InputEvent::Up(trigger))
    }

    fn other_app() -> Target {
        Target {
            id: TargetId {
                handle: 7,
                pid: std::process::id() + 1,
                app: "game".into(),
            },
            name: "Game".into(),
        }
    }

    #[test]
    fn holding_the_hotkey_clicks_and_releasing_stops() {
        let f = fixture();
        assert_eq!(f.controller.snapshot().phase, Phase::Idle);
        f.platform.emit(down(F));
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        std::thread::sleep(Duration::from_millis(200));
        f.platform.emit(up(F));
        assert_eq!(f.controller.snapshot().phase, Phase::Idle);
        std::thread::sleep(Duration::from_millis(100));
        let downs = f.platform.downs();
        assert!(downs >= 2, "nur {downs} Klicks");
        assert_eq!(downs, f.platform.ups());
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(f.platform.downs(), downs, "Klicks nach dem Stopp");
    }

    #[test]
    fn missing_permission_blocks_without_hook_until_granted() {
        let platform = MockPlatform::new();
        platform.set_permissions(Permissions {
            accessibility: false,
            input_monitoring: true,
        });
        let f = fixture_with(platform, Some(hold_config()));
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Blocked);
        assert_eq!(snapshot.block, Some(BlockReason::Permission));
        assert!(!f.platform.hook_running());

        f.platform.set_permissions(Permissions::GRANTED);
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Idle);
        assert!(f.platform.hook_running());
    }

    #[test]
    fn losing_permission_while_running_stops_and_removes_the_hook() {
        let f = fixture();
        f.platform.emit(down(F));
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        f.platform.set_permissions(Permissions {
            accessibility: true,
            input_monitoring: false,
        });
        f.controller.check_now();
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Blocked);
        assert_eq!(snapshot.last_stop, Some(StopReason::PermissionLost));
        assert!(!f.platform.hook_running());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.platform.downs(), f.platform.ups());
    }

    #[test]
    fn failed_hook_start_blocks_and_recovers_on_a_later_check() {
        let platform = MockPlatform::new();
        platform.set_fail_hook(true);
        let f = fixture_with(platform, Some(hold_config()));
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Blocked);
        assert_eq!(snapshot.block, Some(BlockReason::Hook));

        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Blocked);

        f.platform.set_fail_hook(false);
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Idle);
        assert!(f.platform.hook_running());
    }

    #[test]
    fn hook_loss_stops_the_run_and_the_next_check_restarts_the_hook() {
        let f = fixture();
        f.platform.emit(down(F));
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        f.platform.emit(HookEvent::Lost);
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Blocked);
        assert_eq!(snapshot.block, Some(BlockReason::Hook));
        assert_eq!(snapshot.last_stop, Some(StopReason::HookFailed));

        f.controller.check_now();
        let snapshot = f.controller.snapshot();
        // Der Hook läuft wieder, die Engine startet nicht von selbst neu.
        assert_eq!(snapshot.phase, Phase::Idle);
        assert!(f.platform.hook_running());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.platform.downs(), f.platform.ups());
    }

    #[test]
    fn target_selection_takes_the_next_foreign_foreground_window() {
        let f = fixture();
        f.controller.input(Input::SelectTarget);
        assert!(f.controller.snapshot().selecting_target);

        let mut own = other_app();
        own.id.pid = std::process::id();
        f.platform.set_foreground(Some(own));
        f.controller.check_now();
        assert!(f.controller.snapshot().selecting_target);

        f.platform.set_foreground(Some(other_app()));
        f.controller.check_now();
        let snapshot = f.controller.snapshot();
        assert!(!snapshot.selecting_target);
        assert_eq!(snapshot.target_name.as_deref(), Some("Game"));
    }

    struct ManualClock(Mutex<Duration>);

    impl Clock for ManualClock {
        fn now(&self) -> Duration {
            *self.0.lock().unwrap()
        }
    }

    #[test]
    fn target_selection_ends_without_result_after_thirty_seconds() {
        let clock = Arc::new(ManualClock(Mutex::new(Duration::from_secs(100))));
        let path = temp_path();
        let controller = Controller::start(
            MockPlatform::new(),
            clock.clone(),
            path.clone(),
            Box::new(|_| {}),
            NEVER,
        )
        .unwrap();
        controller.input(Input::SelectTarget);
        controller.check_now();
        *clock.0.lock().unwrap() = Duration::from_secs(129);
        controller.check_now();
        assert!(controller.snapshot().selecting_target);
        *clock.0.lock().unwrap() = Duration::from_secs(130);
        controller.check_now();
        let snapshot = controller.snapshot();
        assert!(!snapshot.selecting_target);
        assert_eq!(snapshot.target_name, None);

        // Eine neue Auswahl bekommt wieder die volle Zeit.
        controller.input(Input::SelectTarget);
        controller.check_now();
        *clock.0.lock().unwrap() = Duration::from_secs(150);
        controller.check_now();
        assert!(controller.snapshot().selecting_target);
        drop(controller);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_system_without_adapter_starts_blocked() {
        let path = temp_path();
        let controller = Controller::start(
            Arc::new(crate::platform::UnsupportedPlatform),
            Arc::new(SystemClock::new()),
            path.clone(),
            Box::new(|_| {}),
            NEVER,
        )
        .unwrap();
        let snapshot = controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Blocked);
        assert_eq!(snapshot.block, Some(BlockReason::Hook));
        controller.input(Input::Start);
        assert_eq!(controller.snapshot().phase, Phase::Blocked);
        drop(controller);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missed_key_up_is_reconciled_against_the_system_key_state() {
        let f = fixture();
        f.platform.emit(down(F));
        // Keine Auskunft und „gedrückt“ ändern nichts.
        f.controller.check_now();
        f.platform.set_pressed(Some(true));
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Running);

        // Eine einzelne Abfrage reicht nicht: Direkt nach dem Druck kann das System
        // die Taste noch als nicht gedrückt melden.
        f.platform.set_pressed(Some(false));
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        f.controller.check_now();
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Idle);
        assert_eq!(snapshot.last_stop, Some(StopReason::Hotkey));
    }

    #[test]
    fn a_single_not_pressed_reading_does_not_stop_a_held_hotkey() {
        let f = fixture();
        f.platform.emit(down(F));
        f.platform.set_pressed(Some(false));
        f.controller.check_now();
        f.platform.set_pressed(Some(true));
        f.controller.check_now();
        f.platform.set_pressed(Some(false));
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        f.platform.emit(up(F));
    }

    #[test]
    fn a_run_started_from_the_ui_is_not_reconciled_away() {
        let f = fixture();
        f.platform.set_pressed(Some(false));
        f.controller.input(Input::Start);
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Running);
        f.controller.input(Input::Stop);
    }

    #[test]
    fn a_mouse_click_on_the_own_window_does_not_become_the_hotkey() {
        let f = fixture();
        let before = f.controller.snapshot().config.hotkey;
        f.controller.input(Input::StartCapture);
        f.platform.set_pointer_over_own_window(true);
        f.platform.emit(down(Trigger::Mouse(MouseButton::Left)));
        f.platform.emit(up(Trigger::Mouse(MouseButton::Left)));
        assert_eq!(f.controller.snapshot().phase, Phase::Capturing);
        f.controller.input(Input::CancelCapture);
        let after = f.controller.snapshot();
        assert_eq!(after.phase, Phase::Idle);
        assert_eq!(after.config.hotkey, before);
    }

    #[test]
    fn a_mouse_click_elsewhere_is_captured_as_hotkey() {
        let f = fixture();
        f.controller.input(Input::StartCapture);
        f.platform.emit(down(Trigger::Mouse(MouseButton::X1)));
        let after = f.controller.snapshot();
        assert_eq!(after.phase, Phase::Idle);
        assert_eq!(
            after.config.hotkey.map(|h| h.trigger),
            Some(Trigger::Mouse(MouseButton::X1))
        );
    }

    #[test]
    fn the_revision_rises_with_every_visible_change_and_only_then() {
        let f = fixture();
        let start = f.controller.snapshot().revision;
        f.platform.emit(down(Trigger::Key(999)));
        f.platform.emit(up(Trigger::Key(999)));
        assert_eq!(f.controller.snapshot().revision, start);
        f.platform.emit(down(F));
        let running = f.controller.snapshot().revision;
        assert!(running > start);
        f.platform.emit(up(F));
        assert!(f.controller.snapshot().revision > running);
    }

    #[test]
    fn capture_through_the_hook_stores_the_hotkey_on_disk() {
        let f = fixture_with(MockPlatform::new(), None);
        f.controller.input(Input::StartCapture);
        f.platform.emit(down(Trigger::Key(71)));
        let expected = Hotkey {
            trigger: Trigger::Key(71),
            label: "Key 71".into(),
        };
        assert!(f
            .notices
            .lock()
            .unwrap()
            .contains(&Notice::Capture(CaptureResult::Captured(expected.clone()))));
        let (stored, error) = config::load(&f.path);
        assert_eq!(error, None);
        assert_eq!(stored.hotkey, Some(expected));
    }

    #[test]
    fn config_updates_are_validated_saved_and_reported() {
        let f = fixture();
        let patch = ConfigPatch {
            cps: Some(9.5),
            ..ConfigPatch::default()
        };
        let snapshot = f.controller.update_config(&patch).unwrap();
        assert_eq!(snapshot.config.cps, 9.5);
        assert_eq!(config::load(&f.path).0.cps, 9.5);
        assert!(f.notices.lock().unwrap().contains(&Notice::State(snapshot)));

        let invalid = ConfigPatch {
            cps: Some(500.0),
            ..ConfigPatch::default()
        };
        assert_eq!(
            f.controller.update_config(&invalid),
            Err(ErrorCode::InvalidValue)
        );
        assert_eq!(f.controller.snapshot().config.cps, 9.5);
    }

    #[test]
    fn unreadable_settings_fall_back_to_defaults_and_are_flagged() {
        let path = temp_path();
        std::fs::write(&path, "{ kaputt").unwrap();
        let controller = Controller::start(
            MockPlatform::new(),
            Arc::new(SystemClock::new()),
            path.clone(),
            Box::new(|_| {}),
            NEVER,
        )
        .unwrap();
        let snapshot = controller.snapshot();
        assert!(snapshot.settings_error);
        assert_eq!(snapshot.config, Config::default());
        drop(controller);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn dropping_the_controller_releases_the_button_and_ends_the_hook() {
        let f = fixture();
        f.platform.emit(down(F));
        std::thread::sleep(Duration::from_millis(120));
        let platform = f.platform.clone();
        drop(f);
        assert!(!platform.hook_running());
        assert!(platform.downs() >= 1);
        assert_eq!(platform.downs(), platform.ups());
        assert_eq!(platform.timing_calls().last(), Some(&false));
    }

    #[test]
    fn the_watch_thread_checks_on_its_own() {
        let platform = MockPlatform::new();
        platform.set_fail_hook(true);
        let path = temp_path();
        let controller = Controller::start(
            platform.clone(),
            Arc::new(SystemClock::new()),
            path.clone(),
            Box::new(|_| {}),
            Duration::from_millis(20),
        )
        .unwrap();
        assert_eq!(controller.snapshot().phase, Phase::Blocked);
        platform.set_fail_hook(false);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(controller.snapshot().phase, Phase::Idle);
        drop(controller);
        let _ = std::fs::remove_file(path);
    }
}
