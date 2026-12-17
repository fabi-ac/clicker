use crate::config::HOLD_MAX_FRACTION;
use crate::platform::{ClickButton, Clock, Platform, TargetId};
use serde::Serialize;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// Kleiner xorshift-Generator. Reicht für die Streuung, ist kein Kryptozufall.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// Gleichverteilt in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Abstand des Klicks `k` zur Startzeit: `k·T` plus Versatz in `[0, s·T)`.
/// Der Versatz hängt am festen Raster, nicht am vorherigen Klick. Dadurch
/// bleibt das mittlere Intervall `T` und der kleinste Abstand `T·(1 − s)`.
pub fn press_offset(k: u64, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration {
    let t = 1.0 / cps;
    let jitter = match strength {
        Some(s) => s * t * rng.next_f64(),
        None => 0.0,
    };
    Duration::from_secs_f64(k as f64 * t + jitter)
}

/// Tastendauer: Grundwert, mit Randomizer um `±s` gestreut, höchstens die
/// Hälfte des Intervalls und mindestens 1 ms.
pub fn hold_duration(hold_ms: u32, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration {
    let t = 1.0 / cps;
    let base = f64::from(hold_ms) / 1000.0;
    let factor = match strength {
        Some(s) => 1.0 - s + 2.0 * s * rng.next_f64(),
        None => 1.0,
    };
    Duration::from_secs_f64((base * factor).min(t * HOLD_MAX_FRACTION).max(0.001))
}

/// Kleinster Abstand zweier ausgeführter Klicks in Intervallen. Die Soll-Zeitpunkte
/// liegen mindestens `T·(1 − s)` auseinander. Kommt ein Klick verspätet, gilt für den
/// folgenden diese Untergrenze, gemessen am tatsächlichen Zeitpunkt.
const MIN_ACTUAL_GAP: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct ClickParams {
    pub cps: f64,
    pub button: ClickButton,
    pub hold_ms: u32,
    /// Stärke des Randomizers, `None` wenn er aus ist.
    pub randomizer: Option<f64>,
    /// Zielfenster des Fokus-Checks, `None` wenn er aus ist.
    pub target: Option<TargetId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum StopReason {
    User,
    Hotkey,
    FocusLost,
    PermissionLost,
    HookFailed,
    PlatformError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEvent {
    Stopped(StopReason),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Startet einen Lauf. Die Nummer kommt in der Stopp-Meldung zurück, damit der
    /// Empfänger Meldungen zu einem älteren Lauf erkennt.
    Start(ClickParams, u64),
    Update(ClickParams),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    WaitPress { at: Duration },
    WaitRelease { at: Duration },
}

/// Synchroner Kern der Engine. Er kennt keine echte Zeit: Der Aufrufer fragt
/// `next_deadline` ab und ruft `tick` mit der aktuellen Zeit auf.
pub struct EngineCore {
    platform: Arc<dyn Platform>,
    rng: Rng,
    params: Option<ClickParams>,
    t0: Duration,
    k: u64,
    phase: Phase,
    pressed: Option<ClickButton>,
    /// Zeitpunkt des letzten tatsächlich ausgeführten Klicks, auch über Stop und Update hinweg.
    last_press: Option<Duration>,
}

impl EngineCore {
    pub fn new(platform: Arc<dyn Platform>, seed: u64) -> Self {
        Self {
            platform,
            rng: Rng::new(seed),
            params: None,
            t0: Duration::ZERO,
            k: 0,
            phase: Phase::Idle,
            pressed: None,
            last_press: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn next_deadline(&self) -> Option<Duration> {
        match self.phase {
            Phase::Idle => None,
            Phase::WaitPress { at } | Phase::WaitRelease { at } => Some(at),
        }
    }

    /// Startet das Raster bei `now`. Läuft die Engine schon, passiert nichts.
    pub fn start(&mut self, params: ClickParams, now: Duration) {
        if self.is_running() {
            return;
        }
        self.begin(params, now);
    }

    /// Übernimmt neue Werte und beginnt das Raster neu. Im Leerlauf passiert nichts.
    pub fn update(&mut self, params: ClickParams, now: Duration) {
        if !self.is_running() {
            return;
        }
        self.release();
        self.begin(params, now);
    }

    /// Stoppt und gibt eine synthetisch gedrückte Taste frei. Mehrfach aufrufbar.
    pub fn stop(&mut self) {
        self.release();
        self.phase = Phase::Idle;
        self.params = None;
    }

    pub fn tick(&mut self, now: Duration) -> Option<EngineEvent> {
        let params = self.params.as_ref()?;
        let (button, hold_ms, cps, randomizer, target) = (
            params.button,
            params.hold_ms,
            params.cps,
            params.randomizer,
            params.target.clone(),
        );
        match self.phase {
            Phase::WaitPress { at } if now >= at => {
                // Ein ganzes Intervall zu spät: Der Klick entfällt, es gibt kein Nachholen.
                if (now - at).as_secs_f64() * cps >= 1.0 {
                    self.schedule_next(now, cps, randomizer);
                    return None;
                }
                // Über dem eigenen Fenster entfällt der Klick. Sonst träfe ein per Button
                // gestarteter Lauf sofort den Stop-Button.
                if self.platform.pointer_over_own_window() {
                    self.schedule_next(now, cps, randomizer);
                    return None;
                }
                if let Some(target) = target {
                    match self.platform.foreground() {
                        Ok(Some(foreground)) if foreground.id == target => {}
                        Ok(_) => return Some(self.fail(StopReason::FocusLost)),
                        Err(_) => return Some(self.fail(StopReason::PlatformError)),
                    }
                }
                if self.platform.mouse_down(button).is_err() {
                    return Some(self.fail(StopReason::PlatformError));
                }
                self.pressed = Some(button);
                self.last_press = Some(now);
                let hold = hold_duration(hold_ms, cps, randomizer, &mut self.rng);
                self.phase = Phase::WaitRelease { at: now + hold };
                None
            }
            Phase::WaitRelease { at } if now >= at => {
                self.pressed = None;
                if self.platform.mouse_up(button).is_err() {
                    return Some(self.fail(StopReason::PlatformError));
                }
                self.schedule_next(now, cps, randomizer);
                None
            }
            _ => None,
        }
    }

    /// Wählt den nächsten Rasterpunkt, der nicht in der Vergangenheit liegt und
    /// mindestens `MIN_ACTUAL_GAP` Intervalle nach dem letzten ausgeführten Klick.
    /// Verpasste Rasterpunkte werden ausgelassen, es gibt kein Nachholen.
    fn schedule_next(&mut self, now: Duration, cps: f64, randomizer: Option<f64>) {
        let earliest = match self.last_press {
            Some(last) => now.max(last + Duration::from_secs_f64(MIN_ACTUAL_GAP / cps)),
            None => now,
        };
        let elapsed = now.saturating_sub(self.t0).as_secs_f64();
        let mut k = (self.k + 1).max((elapsed * cps).floor() as u64);
        let mut next = self.t0 + press_offset(k, cps, randomizer, &mut self.rng);
        while next < earliest {
            k += 1;
            next = self.t0 + press_offset(k, cps, randomizer, &mut self.rng);
        }
        self.k = k;
        self.phase = Phase::WaitPress { at: next };
    }

    fn begin(&mut self, params: ClickParams, now: Duration) {
        // Das neue Raster beginnt frühestens ein Intervall nach dem letzten Klick. Sonst
        // erzeugte jedes Update und jeder schnelle Neustart einen zusätzlichen Klick.
        let start = match self.last_press {
            Some(last) => now.max(last + Duration::from_secs_f64(1.0 / params.cps)),
            None => now,
        };
        self.t0 = start;
        self.k = 0;
        let first = start + press_offset(0, params.cps, params.randomizer, &mut self.rng);
        self.params = Some(params);
        self.phase = Phase::WaitPress { at: first };
    }

    fn release(&mut self) {
        if let Some(button) = self.pressed.take() {
            // Ein Fehler beim Freigeben lässt sich hier nicht beheben. Der Zustand wird trotzdem Idle.
            let _ = self.platform.mouse_up(button);
        }
    }

    fn fail(&mut self, reason: StopReason) -> EngineEvent {
        self.stop();
        EngineEvent::Stopped(reason)
    }
}

impl Drop for EngineCore {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Der eine Worker-Thread der App. Er wartet abbrechbar auf den nächsten
/// Zeitpunkt oder die nächste Nachricht, ohne Busy-Wait.
pub struct EngineHandle {
    tx: Sender<Command>,
    join: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn spawn(
        platform: Arc<dyn Platform>,
        clock: Arc<dyn Clock>,
        on_event: Box<dyn Fn(EngineEvent, u64) + Send>,
    ) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let seed = clock.now().as_nanos() as u64 ^ 0x9E37_79B9_7F4A_7C15;
        let core = EngineCore::new(platform.clone(), seed);
        let join = std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || run(core, platform, clock, rx, on_event))?;
        Ok(Self {
            tx,
            join: Some(join),
        })
    }

    /// Liefert `false`, wenn der Worker nicht mehr läuft.
    pub fn send(&self, command: Command) -> bool {
        self.tx.send(command).is_ok()
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run(
    mut core: EngineCore,
    platform: Arc<dyn Platform>,
    clock: Arc<dyn Clock>,
    rx: Receiver<Command>,
    on_event: Box<dyn Fn(EngineEvent, u64) + Send>,
) {
    let mut run = 0;
    // Die höhere Timer-Auflösung gilt nur, solange geklickt wird.
    let mut precise = false;
    loop {
        let message = match core.next_deadline() {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(deadline) => rx.recv_timeout(deadline.saturating_sub(clock.now())),
        };
        let now = clock.now();
        match message {
            Ok(Command::Start(params, id)) => {
                run = id;
                core.start(params, now);
            }
            Ok(Command::Update(params)) => core.update(params, now),
            Ok(Command::Stop) => core.stop(),
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                core.stop();
                if precise {
                    platform.precise_timing(false);
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(event) = core.tick(now) {
                    on_event(event, run);
                }
            }
        }
        let running = core.is_running();
        if running != precise {
            platform.precise_timing(running);
            precise = running;
        }
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::*;

    fn press_times(cps: f64, strength: Option<f64>, count: u64, seed: u64) -> Vec<f64> {
        let mut rng = Rng::new(seed);
        (0..count)
            .map(|k| press_offset(k, cps, strength, &mut rng).as_secs_f64())
            .collect()
    }

    #[test]
    fn rng_stays_in_unit_interval_and_varies() {
        let mut rng = Rng::new(1);
        let values: Vec<f64> = (0..10_000).map(|_| rng.next_f64()).collect();
        assert!(values.iter().all(|v| (0.0..1.0).contains(v)));
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        assert!((mean - 0.5).abs() < 0.02, "mean {mean}");
        let mut zero = Rng::new(0);
        assert_ne!(zero.next_f64(), zero.next_f64());
    }

    #[test]
    fn grid_without_randomizer_is_exact() {
        let times = press_times(14.0, None, 29, 1);
        for (k, t) in times.iter().enumerate() {
            assert!((t - k as f64 / 14.0).abs() < 1e-9, "k {k}");
        }
    }

    #[test]
    fn randomizer_keeps_minimum_gap() {
        for cps in [1.0, 14.0, 22.0] {
            let t = 1.0 / cps;
            let times = press_times(cps, Some(0.25), 5_000, 7);
            for pair in times.windows(2) {
                let gap = pair[1] - pair[0];
                assert!(gap >= 0.75 * t - 1e-9, "cps {cps} gap {gap}");
                assert!(gap <= 1.25 * t + 1e-9, "cps {cps} gap {gap}");
            }
        }
    }

    #[test]
    fn randomizer_does_not_drift() {
        let cps = 14.0;
        let n = 20_000u64;
        let times = press_times(cps, Some(0.25), n, 99);
        let mean_interval = (times[times.len() - 1] - times[0]) / (n - 1) as f64;
        assert!(
            (mean_interval - 1.0 / cps).abs() < 1e-5,
            "mean {mean_interval}"
        );
    }

    #[test]
    fn no_second_window_exceeds_target_plus_one() {
        for (cps, limit) in [(14.0, 15usize), (22.0, 23), (13.5, 15), (1.0, 2)] {
            let times = press_times(cps, Some(0.25), 6_000, 3);
            let mut start = 0;
            for end in 0..times.len() {
                while times[end] - times[start] >= 1.0 {
                    start += 1;
                }
                assert!(end - start < limit, "cps {cps}: {} clicks", end - start + 1);
            }
        }
    }

    #[test]
    fn hold_is_capped_at_half_interval() {
        let mut rng = Rng::new(5);
        assert_eq!(
            hold_duration(25, 14.0, None, &mut rng),
            Duration::from_millis(25)
        );
        let capped = hold_duration(100, 22.0, None, &mut rng).as_secs_f64();
        assert!((capped - 0.5 / 22.0).abs() < 1e-9);
        for _ in 0..2_000 {
            let h = hold_duration(100, 22.0, Some(0.25), &mut rng).as_secs_f64();
            assert!(h <= 0.5 / 22.0 + 1e-9);
            assert!(h >= 0.001);
        }
    }

    #[test]
    fn hold_varies_within_strength() {
        let mut rng = Rng::new(11);
        let holds: Vec<f64> = (0..2_000)
            .map(|_| hold_duration(20, 5.0, Some(0.25), &mut rng).as_secs_f64())
            .collect();
        assert!(holds
            .iter()
            .all(|h| *h >= 0.015 - 1e-9 && *h <= 0.025 + 1e-9));
        let min = holds.iter().cloned().fold(f64::MAX, f64::min);
        let max = holds.iter().cloned().fold(f64::MIN, f64::max);
        assert!(max - min > 0.005, "spread {}", max - min);
    }
}

#[cfg(test)]
mod core_tests {
    use super::*;
    use crate::platform::mock::{target, Call, MockPlatform};
    use crate::platform::ClickButton;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn params(cps: f64) -> ClickParams {
        ClickParams {
            cps,
            button: ClickButton::Left,
            hold_ms: 25,
            randomizer: None,
            target: None,
        }
    }

    /// Führt alle fälligen Schritte bis einschließlich `end` aus, jeweils genau zum Fälligkeitszeitpunkt.
    fn run_until(core: &mut EngineCore, end: Duration) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Some(deadline) = core.next_deadline() {
            if deadline > end {
                break;
            }
            if let Some(event) = core.tick(deadline) {
                events.push(event);
            }
        }
        events
    }

    #[test]
    fn idle_core_has_no_deadline_and_does_nothing() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
        assert_eq!(core.tick(ms(500)), None);
        core.stop();
        assert!(p.calls().is_empty());
    }

    #[test]
    fn clicks_at_target_rate_with_down_up_pairs() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(1000));
        assert!(core.is_running());
        let events = run_until(&mut core, ms(1999));
        assert!(events.is_empty());
        assert_eq!(p.downs(), 10);
        assert_eq!(p.ups(), 10);
        for pair in p.calls().chunks(2) {
            assert_eq!(
                pair,
                [Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]
            );
        }
    }

    #[test]
    fn first_click_comes_immediately_and_release_after_hold() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(1000));
        assert_eq!(core.next_deadline(), Some(ms(1000)));
        core.tick(ms(1000));
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Left)]);
        assert_eq!(core.next_deadline(), Some(ms(1025)));
        core.tick(ms(1024));
        assert_eq!(p.ups(), 0);
        core.tick(ms(1025));
        assert_eq!(p.ups(), 1);
        assert_eq!(core.next_deadline(), Some(ms(1100)));
    }

    #[test]
    fn no_click_while_the_pointer_is_over_the_own_window() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        p.set_pointer_over_own_window(true);
        core.start(params(10.0), ms(1000));
        assert_eq!(core.tick(ms(1000)), None);
        assert_eq!(p.calls(), vec![]);
        assert_eq!(core.next_deadline(), Some(ms(1100)));
        p.set_pointer_over_own_window(false);
        core.tick(ms(1100));
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Left)]);
    }

    #[test]
    fn right_button_is_used_when_configured() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut right = params(10.0);
        right.button = ClickButton::Right;
        core.start(right, ms(0));
        run_until(&mut core, ms(50));
        assert_eq!(
            p.calls(),
            vec![Call::Down(ClickButton::Right), Call::Up(ClickButton::Right)]
        );
    }

    #[test]
    fn start_is_idempotent() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(40));
        core.start(params(20.0), ms(40));
        assert_eq!(core.next_deadline(), Some(ms(100)));
        run_until(&mut core, ms(999));
        assert_eq!(p.downs(), 10);
    }

    #[test]
    fn stop_while_pressed_releases_the_button() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 0);
        core.stop();
        assert_eq!(
            p.calls(),
            vec![Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]
        );
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
        core.stop();
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn stop_between_clicks_sends_nothing() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(50));
        core.stop();
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 1);
        assert_eq!(core.tick(ms(100)), None);
        assert_eq!(p.downs(), 1);
    }

    #[test]
    fn drop_while_pressed_releases_the_button() {
        let p = MockPlatform::new();
        {
            let mut core = EngineCore::new(p.clone(), 1);
            core.start(params(10.0), ms(0));
            core.tick(ms(0));
        }
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn stop_survives_failing_release() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        p.set_fail_up(true);
        core.stop();
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn failing_press_stops_with_platform_error() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        p.set_fail_down(true);
        core.start(params(10.0), ms(0));
        assert_eq!(
            core.tick(ms(0)),
            Some(EngineEvent::Stopped(StopReason::PlatformError))
        );
        assert!(!core.is_running());
        assert!(p.calls().is_empty());
    }

    #[test]
    fn failing_release_stops_with_platform_error() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        p.set_fail_up(true);
        assert_eq!(
            core.tick(ms(25)),
            Some(EngineEvent::Stopped(StopReason::PlatformError))
        );
        assert!(!core.is_running());
    }

    #[test]
    fn focus_loss_stops_before_the_click() {
        let p = MockPlatform::new();
        let game = target(7, "Minecraft");
        p.set_foreground(Some(game.clone()));
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(game.id.clone());
        core.start(focused, ms(0));
        run_until(&mut core, ms(250));
        assert_eq!(p.downs(), 3);
        p.set_foreground(Some(target(8, "Browser")));
        let events = run_until(&mut core, ms(1000));
        assert_eq!(events, vec![EngineEvent::Stopped(StopReason::FocusLost)]);
        assert_eq!(p.downs(), 3);
        assert_eq!(p.ups(), 3);
        assert!(!core.is_running());
    }

    #[test]
    fn missing_foreground_counts_as_focus_loss() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(target(7, "Minecraft").id);
        core.start(focused, ms(0));
        assert_eq!(
            core.tick(ms(0)),
            Some(EngineEvent::Stopped(StopReason::FocusLost))
        );
        assert_eq!(p.downs(), 0);
    }

    #[test]
    fn foreground_error_stops_with_platform_error() {
        let p = MockPlatform::new();
        p.set_fail_foreground(true);
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(target(7, "Minecraft").id);
        core.start(focused, ms(0));
        assert_eq!(
            core.tick(ms(0)),
            Some(EngineEvent::Stopped(StopReason::PlatformError))
        );
        assert_eq!(p.downs(), 0);
    }

    #[test]
    fn update_restarts_the_grid_with_new_rate() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(50));
        core.update(params(20.0), ms(60));
        assert_eq!(core.next_deadline(), Some(ms(60)));
        run_until(&mut core, ms(1059));
        assert_eq!(p.downs(), 1 + 20);
    }

    #[test]
    fn update_while_pressed_releases_first() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        core.update(params(20.0), ms(10));
        assert_eq!(
            p.calls(),
            vec![Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]
        );
        assert!(core.is_running());
    }

    #[test]
    fn update_while_idle_does_not_start() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.update(params(20.0), ms(10));
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn late_wakeup_skips_missed_grid_points() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        // Der Worker wacht erst bei 480 ms wieder auf. Die Rasterpunkte 100 bis 400 sind vorbei.
        core.tick(ms(480));
        assert_eq!(p.ups(), 1);
        assert_eq!(core.next_deadline(), Some(ms(500)));
        run_until(&mut core, ms(999));
        assert_eq!(p.downs(), 1 + 5);
    }

    #[test]
    fn long_pause_does_not_burst() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut fast = params(22.0);
        fast.randomizer = Some(0.25);
        core.start(fast, ms(0));
        core.tick(ms(0));
        // Ruhezustand: zehn Minuten später.
        let wake = Duration::from_secs(600);
        core.tick(wake);
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 1);
        let next = core.next_deadline().unwrap();
        assert!(next >= wake);
        assert!(next <= wake + Duration::from_secs_f64(1.25 / 22.0));
        run_until(&mut core, wake + Duration::from_secs(1));
        assert!(p.downs() <= 1 + 23, "downs {}", p.downs());
    }

    #[test]
    fn randomized_run_never_overlaps_and_keeps_rate() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 42);
        let mut random = params(14.0);
        random.randomizer = Some(0.25);
        random.hold_ms = 100;
        core.start(random, ms(0));
        run_until(&mut core, Duration::from_secs(100));
        let calls = p.calls();
        for pair in calls.chunks(2) {
            assert!(matches!(pair, [Call::Down(_), Call::Up(_)]), "{pair:?}");
        }
        let downs = p.downs();
        assert!((1395..=1405).contains(&downs), "downs {downs}");
    }
}

#[cfg(test)]
mod thread_tests {
    use super::*;
    use crate::platform::mock::MockPlatform;
    use crate::platform::{ClickButton, SystemClock};
    use std::sync::{Arc, Mutex};

    fn fast() -> ClickParams {
        ClickParams {
            cps: 22.0,
            button: ClickButton::Left,
            hold_ms: 5,
            randomizer: None,
            target: None,
        }
    }

    type Events = Arc<Mutex<Vec<(EngineEvent, u64)>>>;

    fn spawn(p: &Arc<MockPlatform>) -> (EngineHandle, Events) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let handle = EngineHandle::spawn(
            p.clone(),
            Arc::new(SystemClock::new()),
            Box::new(move |event, run| sink.lock().unwrap().push((event, run))),
        )
        .unwrap();
        (handle, events)
    }

    #[test]
    fn worker_clicks_and_stops() {
        let p = MockPlatform::new();
        let (handle, events) = spawn(&p);
        assert!(handle.send(Command::Start(fast(), 1)));
        std::thread::sleep(Duration::from_millis(400));
        assert!(handle.send(Command::Stop));
        std::thread::sleep(Duration::from_millis(100));
        let downs = p.downs();
        // 400 ms bei 22 CPS sind rechnerisch 9 Klicks. Die Grenzen sind weit, weil der
        // Windows-Runner Wartezeiten auf rund 16 ms rundet.
        assert!((3..=10).contains(&downs), "downs {downs}");
        assert_eq!(p.ups(), downs);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(p.downs(), downs, "klickt nach Stop weiter");
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn drop_stops_the_thread_and_releases() {
        let p = MockPlatform::new();
        let (handle, _events) = spawn(&p);
        handle.send(Command::Start(fast(), 1));
        std::thread::sleep(Duration::from_millis(120));
        drop(handle);
        let downs = p.downs();
        assert!(downs >= 1);
        assert_eq!(p.ups(), downs);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(p.downs(), downs);
    }

    #[test]
    fn worker_reports_self_stop() {
        let p = MockPlatform::new();
        p.set_fail_down(true);
        let (handle, events) = spawn(&p);
        handle.send(Command::Start(fast(), 7));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            *events.lock().unwrap(),
            vec![(EngineEvent::Stopped(StopReason::PlatformError), 7)]
        );
        drop(handle);
    }
}

#[cfg(test)]
mod pacing_tests {
    use super::*;
    use crate::platform::mock::MockPlatform;
    use crate::platform::ClickButton;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn params(cps: f64) -> ClickParams {
        ClickParams {
            cps,
            button: ClickButton::Left,
            hold_ms: 25,
            randomizer: None,
            target: None,
        }
    }

    /// Lässt die Zeit in Millisekundenschritten laufen, ruft vor jedem Schritt `each`
    /// auf und liefert die Zeitpunkte aller Klicks in Millisekunden.
    fn drive(
        core: &mut EngineCore,
        p: &MockPlatform,
        total_ms: u64,
        mut each: impl FnMut(&mut EngineCore, u64),
    ) -> Vec<u64> {
        let mut presses = Vec::new();
        for t in 0..total_ms {
            each(core, t);
            let before = p.downs();
            core.tick(ms(t));
            core.tick(ms(t));
            for _ in before..p.downs() {
                presses.push(t);
            }
        }
        presses
    }

    fn assert_paced(presses: &[u64], cps: f64, total_ms: u64) {
        let min_gap = (1000.0 / cps).floor() as u64 - 1;
        for pair in presses.windows(2) {
            assert!(pair[1] - pair[0] >= min_gap, "gap {} ms", pair[1] - pair[0]);
        }
        let limit = (cps * total_ms as f64 / 1000.0).ceil() as usize + 1;
        assert!(presses.len() <= limit, "{} clicks", presses.len());
        assert!(presses.len() + 3 >= limit, "{} clicks", presses.len());
    }

    #[test]
    fn update_storm_does_not_add_clicks() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(14.0), ms(0));
        // Slider wird gezogen: alle 5 ms ein neuer Wert.
        let presses = drive(&mut core, &p, 2000, |core, t| {
            if t > 0 && t % 5 == 0 {
                let cps = if (t / 5) % 2 == 0 { 14.0 } else { 14.1 };
                core.update(params(cps), ms(t));
            }
        });
        assert_paced(&presses, 14.1, 2000);
    }

    #[test]
    fn restart_storm_does_not_add_clicks() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(14.0), ms(0));
        let presses = drive(&mut core, &p, 2000, |core, t| {
            if t > 0 && t % 5 == 0 {
                core.stop();
                core.start(params(14.0), ms(t));
            }
        });
        assert_paced(&presses, 14.0, 2000);
    }

    #[test]
    fn press_that_is_a_whole_interval_late_is_skipped() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        core.tick(ms(25));
        assert_eq!(core.next_deadline(), Some(ms(100)));
        // Der Worker wacht erst bei 250 ms auf: Der Klick von 100 ms wird nicht nachgeholt.
        assert_eq!(core.tick(ms(250)), None);
        assert_eq!(p.downs(), 1);
        assert_eq!(core.next_deadline(), Some(ms(300)));
    }

    #[test]
    fn slightly_late_press_keeps_half_an_interval_to_the_next() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        core.tick(ms(25));
        // 70 ms zu spät: Der Klick kommt noch, der Rasterpunkt bei 200 ms liegt aber
        // weniger als ein halbes Intervall dahinter und entfällt.
        core.tick(ms(170));
        assert_eq!(p.downs(), 2);
        core.tick(ms(195));
        assert_eq!(core.next_deadline(), Some(ms(300)));
    }

    #[test]
    fn sleep_while_waiting_for_a_press_does_not_click_on_wake() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(22.0), ms(0));
        core.tick(ms(0));
        core.tick(ms(25));
        let wake = Duration::from_secs(600);
        assert_eq!(core.tick(wake), None);
        assert_eq!(p.downs(), 1);
        let next = core.next_deadline().unwrap();
        assert!(next >= wake && next <= wake + Duration::from_secs_f64(1.0 / 22.0));
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    use crate::platform::mock::MockPlatform;
    use crate::platform::{ClickButton, SystemClock};

    fn slow() -> ClickParams {
        ClickParams {
            cps: 5.0,
            button: ClickButton::Left,
            hold_ms: 5,
            randomizer: None,
            target: None,
        }
    }

    /// Wartet bis zu zwei Sekunden, bis die Timer-Aufrufe dem erwarteten Stand entsprechen.
    fn wait_for_timing(p: &Arc<MockPlatform>, expected: &[bool]) {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while p.timing_calls() != expected && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(p.timing_calls(), expected);
    }

    fn spawn(p: &Arc<MockPlatform>) -> EngineHandle {
        EngineHandle::spawn(p.clone(), Arc::new(SystemClock::new()), Box::new(|_, _| {})).unwrap()
    }

    #[test]
    fn precise_timing_is_on_only_while_running() {
        let p = MockPlatform::new();
        let handle = spawn(&p);
        std::thread::sleep(Duration::from_millis(30));
        assert!(p.timing_calls().is_empty());
        handle.send(Command::Start(slow(), 1));
        wait_for_timing(&p, &[true]);
        handle.send(Command::Stop);
        wait_for_timing(&p, &[true, false]);
    }

    #[test]
    fn precise_timing_is_switched_off_on_shutdown_and_self_stop() {
        let p = MockPlatform::new();
        let handle = spawn(&p);
        handle.send(Command::Start(slow(), 1));
        wait_for_timing(&p, &[true]);
        drop(handle);
        assert_eq!(p.timing_calls(), vec![true, false]);

        let failing = MockPlatform::new();
        failing.set_fail_down(true);
        let handle = spawn(&failing);
        handle.send(Command::Start(slow(), 1));
        wait_for_timing(&failing, &[true, false]);
        drop(handle);
    }
}
