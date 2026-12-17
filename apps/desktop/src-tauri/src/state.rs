use crate::config::{hotkey_allowed, Config, ConfigPatch, Hotkey, Limits, Mode, LIMITS};
use crate::engine::{ClickParams, StopReason};
use crate::error::ErrorCode;
pub use crate::platform::Keymap;
use crate::platform::{InputEvent, Permissions, Target, Trigger};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Phase {
    Idle,
    Capturing,
    Running,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BlockReason {
    Permission,
    Hook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum CaptureResult {
    Captured(Hotkey),
    Cancelled,
    Rejected(ErrorCode),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Start,
    Stop,
    StartCapture,
    CancelCapture,
    SelectTarget,
    CancelSelect,
    Physical(InputEvent),
    Foreground {
        target: Target,
        is_self: bool,
    },
    /// Die Engine hat den Lauf mit dieser Nummer selbst beendet.
    EngineStopped(StopReason, u64),
    Permissions(Permissions),
    HookLost,
    HookRestored,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Startet einen Lauf. Die Nummer kommt in `Input::EngineStopped` zurück.
    EngineStart(ClickParams, u64),
    EngineUpdate(ClickParams),
    EngineStop,
    SaveConfig,
    Capture(CaptureResult),
    Error(ErrorCode),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub phase: Phase,
    pub config: Config,
    pub limits: Limits,
    pub over_rule_limit: bool,
    pub last_stop: Option<StopReason>,
    pub block: Option<BlockReason>,
    pub permissions: Permissions,
    pub target_name: Option<String>,
    pub selecting_target: bool,
    pub settings_error: bool,
    /// Steigt mit jeder sichtbaren Änderung. Die Oberfläche verwirft ältere Stände.
    pub revision: u64,
}

/// Zustandsautomat der App. Reine Logik: Eingaben rein, Effekte raus.
pub struct Machine {
    phase: Phase,
    config: Config,
    keymap: Keymap,
    /// Physisch gedrückte Tasten. Grundlage für Key-Repeat und Aufnahme.
    held: Vec<Trigger>,
    permissions: Permissions,
    block: Option<BlockReason>,
    hook_ok: bool,
    target: Option<Target>,
    selecting: bool,
    last_stop: Option<StopReason>,
    settings_error: bool,
    revision: u64,
    /// Nummer des letzten gestarteten Laufs.
    run: u64,
}

impl Machine {
    pub fn new(
        config: Config,
        keymap: Keymap,
        permissions: Permissions,
        settings_error: bool,
    ) -> Self {
        let blocked = !permissions.all();
        Self {
            phase: if blocked { Phase::Blocked } else { Phase::Idle },
            config,
            keymap,
            held: Vec::new(),
            permissions,
            block: blocked.then_some(BlockReason::Permission),
            hook_ok: true,
            target: None,
            selecting: false,
            last_stop: None,
            settings_error,
            revision: 0,
            run: 0,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Ob der Automat die Taste für physisch gedrückt hält.
    pub fn holds(&self, trigger: Trigger) -> bool {
        self.held.contains(&trigger)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            phase: self.phase,
            config: self.config.clone(),
            limits: LIMITS,
            over_rule_limit: self.config.over_rule_limit(),
            last_stop: self.last_stop,
            block: self.block,
            permissions: self.permissions,
            target_name: self.target.as_ref().map(|t| t.name.clone()),
            selecting_target: self.selecting,
            settings_error: self.settings_error,
            revision: self.revision,
        }
    }

    pub fn apply(&mut self, input: Input) -> Vec<Effect> {
        let before = self.snapshot();
        let effects = self.apply_inner(input);
        self.bump(&before);
        effects
    }

    /// Zählt die Revision hoch, wenn sich der sichtbare Zustand geändert hat.
    fn bump(&mut self, before: &Snapshot) {
        if self.snapshot() != *before {
            self.revision += 1;
        }
    }

    fn apply_inner(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Start => self.start(),
            Input::Stop => self.stop(StopReason::User),
            Input::StartCapture => self.start_capture(),
            Input::CancelCapture => {
                if self.phase == Phase::Capturing {
                    self.phase = Phase::Idle;
                    vec![Effect::Capture(CaptureResult::Cancelled)]
                } else {
                    vec![]
                }
            }
            Input::SelectTarget => {
                if self.phase == Phase::Idle {
                    self.selecting = !self.selecting;
                }
                vec![]
            }
            Input::CancelSelect => {
                self.selecting = false;
                vec![]
            }
            Input::Physical(InputEvent::Down(trigger)) => self.key_down(trigger),
            Input::Physical(InputEvent::Up(trigger)) => self.key_up(trigger),
            Input::Foreground { target, is_self } => {
                if self.selecting && !is_self {
                    self.target = Some(target);
                    self.selecting = false;
                }
                vec![]
            }
            Input::EngineStopped(reason, run) => {
                // Meldungen zu einem älteren Lauf dürfen den aktuellen nicht beenden.
                if self.phase == Phase::Running && run == self.run {
                    self.phase = Phase::Idle;
                    self.last_stop = Some(reason);
                }
                vec![]
            }
            Input::Permissions(permissions) => {
                self.permissions = permissions;
                self.refresh_block(StopReason::PermissionLost)
            }
            Input::HookLost => {
                self.hook_ok = false;
                // Ohne Hook kommt kein Loslassen mehr an: Der Tastenstand ist unbekannt.
                self.held.clear();
                self.refresh_block(StopReason::HookFailed)
            }
            Input::HookRestored => {
                self.hook_ok = true;
                self.held.clear();
                self.refresh_block(StopReason::HookFailed)
            }
        }
    }

    /// Prüft und übernimmt ein Teil-Update. Bei einem Fehler bleibt alles unverändert.
    pub fn update_config(&mut self, patch: &ConfigPatch) -> Result<Vec<Effect>, ErrorCode> {
        let before = self.snapshot();
        let result = self.update_config_inner(patch);
        self.bump(&before);
        result
    }

    fn update_config_inner(&mut self, patch: &ConfigPatch) -> Result<Vec<Effect>, ErrorCode> {
        let next = self.config.with_patch(patch)?;
        if next == self.config {
            return Ok(vec![]);
        }
        let params_before = self.params();
        let trigger_changed = next.mode != self.config.mode || next.hotkey != self.config.hotkey;
        self.config = next;
        let mut effects = vec![Effect::SaveConfig];
        if self.phase == Phase::Running {
            // Im Hold-Modus läuft die Engine nur, solange der Hotkey gedrückt ist. Ändert sich
            // Modus oder Hotkey und ist das nicht mehr erfüllt, stoppt sie.
            let hotkey_held = self
                .config
                .hotkey
                .as_ref()
                .is_some_and(|h| self.held.contains(&h.trigger));
            if trigger_changed && self.config.mode == Mode::Hold && !hotkey_held {
                effects.extend(self.stop(StopReason::User));
            } else if self.config.focus_check_enabled && self.target.is_none() {
                effects.extend(self.stop(StopReason::User));
                effects.push(Effect::Error(ErrorCode::NoTarget));
            } else {
                let params = self.params();
                if params != params_before {
                    effects.push(Effect::EngineUpdate(params));
                }
            }
        }
        Ok(effects)
    }

    fn params(&self) -> ClickParams {
        ClickParams {
            cps: self.config.cps,
            button: self.config.click_button,
            hold_ms: self.config.hold_ms,
            randomizer: self
                .config
                .randomizer_enabled
                .then_some(self.config.randomizer_strength),
            target: if self.config.focus_check_enabled {
                self.target.as_ref().map(|t| t.id.clone())
            } else {
                None
            },
        }
    }

    fn start(&mut self) -> Vec<Effect> {
        match self.phase {
            Phase::Running | Phase::Capturing => vec![],
            Phase::Blocked => vec![Effect::Error(ErrorCode::PermissionMissing)],
            Phase::Idle => {
                if self.config.focus_check_enabled && self.target.is_none() {
                    return vec![Effect::Error(ErrorCode::NoTarget)];
                }
                self.phase = Phase::Running;
                self.last_stop = None;
                self.selecting = false;
                self.run += 1;
                vec![Effect::EngineStart(self.params(), self.run)]
            }
        }
    }

    fn stop(&mut self, reason: StopReason) -> Vec<Effect> {
        if self.phase != Phase::Running {
            return vec![];
        }
        self.phase = Phase::Idle;
        self.last_stop = Some(reason);
        vec![Effect::EngineStop]
    }

    fn start_capture(&mut self) -> Vec<Effect> {
        match self.phase {
            Phase::Capturing => vec![],
            Phase::Blocked => vec![Effect::Error(ErrorCode::PermissionMissing)],
            Phase::Idle | Phase::Running => {
                let effects = self.stop(StopReason::User);
                self.phase = Phase::Capturing;
                self.selecting = false;
                effects
            }
        }
    }

    /// Leitet Phase und Blockgrund aus den beiden unabhängigen Ursachen ab: fehlende
    /// Berechtigung und ausgefallener Hook. Keine Ursache überschreibt die andere.
    fn refresh_block(&mut self, stop: StopReason) -> Vec<Effect> {
        self.block = if !self.permissions.all() {
            Some(BlockReason::Permission)
        } else if !self.hook_ok {
            Some(BlockReason::Hook)
        } else {
            None
        };
        if self.block.is_none() {
            if self.phase == Phase::Blocked {
                self.phase = Phase::Idle;
            }
            return vec![];
        }
        let effects = match self.phase {
            Phase::Running => {
                self.last_stop = Some(stop);
                vec![Effect::EngineStop]
            }
            Phase::Capturing => vec![Effect::Capture(CaptureResult::Cancelled)],
            Phase::Idle | Phase::Blocked => vec![],
        };
        self.phase = Phase::Blocked;
        self.selecting = false;
        effects
    }

    fn is_hotkey(&self, trigger: Trigger) -> bool {
        self.config.hotkey.as_ref().map(|h| h.trigger) == Some(trigger)
    }

    fn key_down(&mut self, trigger: Trigger) -> Vec<Effect> {
        if self.held.contains(&trigger) {
            // Key-Repeat oder eine Taste, die schon vor diesem Zustand gedrückt war.
            return vec![];
        }
        self.held.push(trigger);
        if self.selecting && trigger == self.keymap.esc {
            self.selecting = false;
            return vec![];
        }
        match self.phase {
            Phase::Blocked => vec![],
            Phase::Capturing => {
                self.phase = Phase::Idle;
                if trigger == self.keymap.esc {
                    return vec![Effect::Capture(CaptureResult::Cancelled)];
                }
                if !hotkey_allowed(self.config.mode, trigger) {
                    return vec![Effect::Capture(CaptureResult::Rejected(
                        ErrorCode::HotkeyNotAllowed,
                    ))];
                }
                let hotkey = Hotkey {
                    trigger,
                    label: (self.keymap.label)(trigger),
                };
                self.config.hotkey = Some(hotkey.clone());
                vec![
                    Effect::SaveConfig,
                    Effect::Capture(CaptureResult::Captured(hotkey)),
                ]
            }
            Phase::Idle | Phase::Running => {
                if !self.is_hotkey(trigger) {
                    return vec![];
                }
                match (self.config.mode, self.phase) {
                    (Mode::Toggle, Phase::Running) => self.stop(StopReason::Hotkey),
                    (_, Phase::Running) => vec![],
                    _ => self.start(),
                }
            }
        }
    }

    fn key_up(&mut self, trigger: Trigger) -> Vec<Effect> {
        self.held.retain(|held| *held != trigger);
        if self.phase == Phase::Running && self.config.mode == Mode::Hold && self.is_hotkey(trigger)
        {
            return self.stop(StopReason::Hotkey);
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigPatch, Hotkey, Mode};
    use crate::platform::mock::target;
    use crate::platform::{ClickButton, InputEvent, MouseButton, Permissions, Trigger};

    const ESC: Trigger = Trigger::Key(27);
    const F: Trigger = Trigger::Key(70);
    const G: Trigger = Trigger::Key(71);
    const LEFT: Trigger = Trigger::Mouse(MouseButton::Left);
    const X1: Trigger = Trigger::Mouse(MouseButton::X1);

    fn label(trigger: Trigger) -> String {
        format!("{trigger:?}")
    }

    fn keymap() -> Keymap {
        Keymap { esc: ESC, label }
    }

    fn machine(mode: Mode, hotkey: Option<Trigger>) -> Machine {
        let config = Config {
            mode,
            hotkey: hotkey.map(|trigger| Hotkey {
                trigger,
                label: label(trigger),
            }),
            ..Config::default()
        };
        Machine::new(config, keymap(), Permissions::GRANTED, false)
    }

    fn down(m: &mut Machine, t: Trigger) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Down(t)))
    }

    fn up(m: &mut Machine, t: Trigger) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Up(t)))
    }

    fn is_start(effects: &[Effect]) -> bool {
        matches!(effects, [Effect::EngineStart(..)])
    }

    #[test]
    fn starts_idle_and_builds_params_from_config() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.phase(), Phase::Idle);
        let effects = m.apply(Input::Start);
        assert_eq!(
            effects,
            vec![Effect::EngineStart(
                ClickParams {
                    cps: 14.0,
                    button: ClickButton::Left,
                    hold_ms: 25,
                    randomizer: None,
                    target: None,
                },
                1
            )]
        );
        assert_eq!(m.phase(), Phase::Running);
    }

    #[test]
    fn start_and_stop_are_idempotent() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.apply(Input::Stop), vec![]);
        assert!(is_start(&m.apply(Input::Start)));
        assert_eq!(m.apply(Input::Start), vec![]);
        assert_eq!(m.apply(Input::Stop), vec![Effect::EngineStop]);
        assert_eq!(m.apply(Input::Stop), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::User));
    }

    #[test]
    fn hold_runs_only_while_hotkey_is_down() {
        let mut m = machine(Mode::Hold, Some(F));
        assert!(is_start(&down(&mut m, F)));
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(up(&mut m, F), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::Hotkey));
    }

    #[test]
    fn key_repeat_is_ignored() {
        let mut hold = machine(Mode::Hold, Some(F));
        assert!(is_start(&down(&mut hold, F)));
        assert_eq!(down(&mut hold, F), vec![]);
        assert_eq!(down(&mut hold, F), vec![]);
        assert_eq!(hold.phase(), Phase::Running);

        let mut toggle = machine(Mode::Toggle, Some(F));
        assert!(is_start(&down(&mut toggle, F)));
        assert_eq!(down(&mut toggle, F), vec![]);
        assert_eq!(toggle.phase(), Phase::Running);
    }

    #[test]
    fn toggle_switches_on_press_and_ignores_release() {
        let mut m = machine(Mode::Toggle, Some(X1));
        assert!(is_start(&down(&mut m, X1)));
        assert_eq!(up(&mut m, X1), vec![]);
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(down(&mut m, X1), vec![Effect::EngineStop]);
        assert_eq!(up(&mut m, X1), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut m = machine(Mode::Hold, Some(F));
        assert_eq!(down(&mut m, G), vec![]);
        assert_eq!(up(&mut m, G), vec![]);
        assert_eq!(down(&mut m, LEFT), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn capture_sets_hotkey_and_does_not_start() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.apply(Input::StartCapture), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        let expected = Hotkey {
            trigger: X1,
            label: label(X1),
        };
        assert_eq!(
            down(&mut m, X1),
            vec![
                Effect::SaveConfig,
                Effect::Capture(CaptureResult::Captured(expected.clone()))
            ]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.config().hotkey, Some(expected));
        // Das Loslassen der aufgenommenen Taste startet oder stoppt nichts.
        assert_eq!(up(&mut m, X1), vec![]);
        assert!(is_start(&down(&mut m, X1)));
    }

    #[test]
    fn capture_never_clicks_and_ignores_old_hotkey() {
        let mut m = machine(Mode::Hold, Some(F));
        m.apply(Input::StartCapture);
        assert_eq!(m.apply(Input::Start), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        let effects = down(&mut m, F);
        assert!(!effects.iter().any(|e| matches!(e, Effect::EngineStart(..))));
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn capture_is_cancelled_by_esc_and_by_command() {
        let mut m = machine(Mode::Hold, Some(F));
        m.apply(Input::StartCapture);
        assert_eq!(
            down(&mut m, ESC),
            vec![Effect::Capture(CaptureResult::Cancelled)]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.config().hotkey.as_ref().map(|h| h.trigger), Some(F));

        m.apply(Input::StartCapture);
        assert_eq!(
            m.apply(Input::CancelCapture),
            vec![Effect::Capture(CaptureResult::Cancelled)]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.apply(Input::CancelCapture), vec![]);
    }

    #[test]
    fn capture_ignores_keys_already_held() {
        let mut m = machine(Mode::Hold, None);
        // Enter löst den Aufnahme-Button aus und ist beim Start der Aufnahme noch gedrückt.
        let enter = Trigger::Key(13);
        down(&mut m, enter);
        m.apply(Input::StartCapture);
        assert_eq!(down(&mut m, enter), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        up(&mut m, enter);
        assert!(matches!(
            down(&mut m, G).as_slice(),
            [
                Effect::SaveConfig,
                Effect::Capture(CaptureResult::Captured(_))
            ]
        ));
    }

    #[test]
    fn left_mouse_is_rejected_as_toggle_hotkey() {
        let mut toggle = machine(Mode::Toggle, Some(F));
        toggle.apply(Input::StartCapture);
        assert_eq!(
            down(&mut toggle, LEFT),
            vec![Effect::Capture(CaptureResult::Rejected(
                ErrorCode::HotkeyNotAllowed
            ))]
        );
        assert_eq!(toggle.phase(), Phase::Idle);
        assert_eq!(toggle.config().hotkey.as_ref().map(|h| h.trigger), Some(F));

        let mut hold = machine(Mode::Hold, None);
        hold.apply(Input::StartCapture);
        assert!(matches!(
            down(&mut hold, LEFT).as_slice(),
            [
                Effect::SaveConfig,
                Effect::Capture(CaptureResult::Captured(_))
            ]
        ));
    }

    #[test]
    fn capture_while_running_stops_first() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        up(&mut m, F);
        assert_eq!(m.apply(Input::StartCapture), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Capturing);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::User));
    }

    #[test]
    fn engine_stop_event_returns_to_idle_without_restart() {
        let mut m = machine(Mode::Hold, Some(F));
        down(&mut m, F);
        assert_eq!(
            m.apply(Input::EngineStopped(StopReason::FocusLost, 1)),
            vec![]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::FocusLost));
        // Die Taste ist noch gedrückt: kein automatischer Neustart, auch nicht durch Key-Repeat.
        assert_eq!(down(&mut m, F), vec![]);
        assert_eq!(up(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert!(is_start(&down(&mut m, F)));
    }

    #[test]
    fn focus_check_needs_a_target() {
        let mut m = machine(Mode::Hold, Some(F));
        m.update_config(&ConfigPatch {
            focus_check_enabled: Some(true),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            m.apply(Input::Start),
            vec![Effect::Error(ErrorCode::NoTarget)]
        );
        assert_eq!(down(&mut m, F), vec![Effect::Error(ErrorCode::NoTarget)]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn target_selection_takes_next_foreign_window() {
        let mut m = machine(Mode::Hold, None);
        m.update_config(&ConfigPatch {
            focus_check_enabled: Some(true),
            ..Default::default()
        })
        .unwrap();
        m.apply(Input::SelectTarget);
        assert!(m.snapshot().selecting_target);
        m.apply(Input::Foreground {
            target: target(1, "fabi.ac Clicker"),
            is_self: true,
        });
        assert!(m.snapshot().selecting_target);
        m.apply(Input::Foreground {
            target: target(7, "Minecraft"),
            is_self: false,
        });
        let snap = m.snapshot();
        assert!(!snap.selecting_target);
        assert_eq!(snap.target_name.as_deref(), Some("Minecraft"));
        // Spätere Fensterwechsel ändern das Ziel nicht mehr.
        m.apply(Input::Foreground {
            target: target(8, "Browser"),
            is_self: false,
        });
        assert_eq!(m.snapshot().target_name.as_deref(), Some("Minecraft"));

        let effects = m.apply(Input::Start);
        match effects.as_slice() {
            [Effect::EngineStart(params, _)] => assert_eq!(params.target, Some(target(7, "x").id)),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn target_selection_can_be_cancelled() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::SelectTarget);
        assert_eq!(down(&mut m, ESC), vec![]);
        assert!(!m.snapshot().selecting_target);

        m.apply(Input::SelectTarget);
        m.apply(Input::SelectTarget);
        assert!(!m.snapshot().selecting_target);

        m.apply(Input::SelectTarget);
        m.apply(Input::CancelSelect);
        assert!(!m.snapshot().selecting_target);
        m.apply(Input::Foreground {
            target: target(7, "Minecraft"),
            is_self: false,
        });
        assert_eq!(m.snapshot().target_name, None);
    }

    #[test]
    fn focus_check_off_sends_no_target() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::SelectTarget);
        m.apply(Input::Foreground {
            target: target(7, "Minecraft"),
            is_self: false,
        });
        match m.apply(Input::Start).as_slice() {
            [Effect::EngineStart(params, _)] => assert_eq!(params.target, None),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn missing_permission_blocks_and_recovers_without_start() {
        let denied = Permissions {
            accessibility: false,
            input_monitoring: true,
        };
        let mut m = Machine::new(Config::default(), keymap(), denied, false);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Permission));
        assert_eq!(
            m.apply(Input::Start),
            vec![Effect::Error(ErrorCode::PermissionMissing)]
        );
        assert_eq!(
            m.apply(Input::StartCapture),
            vec![Effect::Error(ErrorCode::PermissionMissing)]
        );
        assert_eq!(m.apply(Input::Permissions(Permissions::GRANTED)), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().block, None);
    }

    #[test]
    fn permission_loss_while_running_stops_and_blocks() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        let denied = Permissions {
            accessibility: true,
            input_monitoring: false,
        };
        assert_eq!(
            m.apply(Input::Permissions(denied)),
            vec![Effect::EngineStop]
        );
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::PermissionLost));
        up(&mut m, F);
        assert_eq!(down(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Blocked);
    }

    #[test]
    fn hook_loss_blocks_until_restored() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        assert_eq!(m.apply(Input::HookLost), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Hook));
        assert_eq!(m.snapshot().last_stop, Some(StopReason::HookFailed));
        // Erteilte Berechtigungen allein heben einen Hook-Ausfall nicht auf.
        m.apply(Input::Permissions(Permissions::GRANTED));
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.apply(Input::HookRestored), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn blocking_cancels_capture() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::StartCapture);
        assert_eq!(
            m.apply(Input::HookLost),
            vec![Effect::Capture(CaptureResult::Cancelled)]
        );
        assert_eq!(m.phase(), Phase::Blocked);
    }

    #[test]
    fn config_update_saves_and_updates_running_engine() {
        let mut m = machine(Mode::Toggle, Some(F));
        assert_eq!(
            m.update_config(&ConfigPatch {
                cps: Some(10.0),
                ..Default::default()
            }),
            Ok(vec![Effect::SaveConfig])
        );
        assert_eq!(
            m.update_config(&ConfigPatch {
                cps: Some(10.0),
                ..Default::default()
            }),
            Ok(vec![])
        );
        down(&mut m, F);
        let effects = m
            .update_config(&ConfigPatch {
                cps: Some(12.0),
                randomizer_enabled: Some(true),
                ..Default::default()
            })
            .unwrap();
        match effects.as_slice() {
            [Effect::SaveConfig, Effect::EngineUpdate(params)] => {
                assert_eq!(params.cps, 12.0);
                assert_eq!(params.randomizer, Some(0.10));
            }
            other => panic!("unexpected {other:?}"),
        }
        // Eine Änderung ohne Einfluss auf die Klicks startet das Raster nicht neu.
        assert_eq!(
            m.update_config(&ConfigPatch {
                language: Some(crate::config::Language::En),
                ..Default::default()
            }),
            Ok(vec![Effect::SaveConfig])
        );
    }

    #[test]
    fn invalid_config_update_changes_nothing() {
        let mut m = machine(Mode::Hold, Some(LEFT));
        let before = m.config().clone();
        assert_eq!(
            m.update_config(&ConfigPatch {
                cps: Some(99.0),
                ..Default::default()
            }),
            Err(ErrorCode::InvalidValue)
        );
        assert_eq!(
            m.update_config(&ConfigPatch {
                mode: Some(Mode::Toggle),
                ..Default::default()
            }),
            Err(ErrorCode::HotkeyNotAllowed)
        );
        assert_eq!(m.config(), &before);
    }

    #[test]
    fn enabling_focus_check_without_target_stops_a_running_engine() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        let effects = m
            .update_config(&ConfigPatch {
                focus_check_enabled: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            effects,
            vec![
                Effect::SaveConfig,
                Effect::EngineStop,
                Effect::Error(ErrorCode::NoTarget)
            ]
        );
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn mode_change_while_hotkey_held() {
        let mut m = machine(Mode::Hold, Some(F));
        down(&mut m, F);
        m.update_config(&ConfigPatch {
            mode: Some(Mode::Toggle),
            ..Default::default()
        })
        .unwrap();
        // Im Toggle-Modus stoppt das Loslassen nicht mehr, erst der nächste Druck.
        assert_eq!(up(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(down(&mut m, F), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn snapshot_reports_rule_limit_and_serializes() {
        let mut m = Machine::new(Config::default(), keymap(), Permissions::GRANTED, true);
        assert!(!m.snapshot().over_rule_limit);
        assert!(m.snapshot().settings_error);
        m.update_config(&ConfigPatch {
            cps: Some(14.1),
            ..Default::default()
        })
        .unwrap();
        let snap = m.snapshot();
        assert!(snap.over_rule_limit);
        assert_eq!(snap.limits.cps_max, 22.0);
        let json = serde_json::to_value(&snap).unwrap();
        assert_eq!(json["phase"], "Idle");
        assert_eq!(json["config"]["cps"], 14.1);
        assert_eq!(json["limits"]["rule_cps_limit"], 14.0);
        assert_eq!(json["permissions"]["accessibility"], true);
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;
    use crate::config::{ConfigPatch, Hotkey, Mode};
    use crate::platform::{InputEvent, Permissions, Trigger};

    const F: Trigger = Trigger::Key(70);

    fn label(trigger: Trigger) -> String {
        format!("{trigger:?}")
    }

    fn machine(mode: Mode) -> Machine {
        let config = Config {
            mode,
            hotkey: Some(Hotkey {
                trigger: F,
                label: label(F),
            }),
            ..Config::default()
        };
        let keymap = Keymap {
            esc: Trigger::Key(27),
            label,
        };
        Machine::new(config, keymap, Permissions::GRANTED, false)
    }

    fn down(m: &mut Machine) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Down(F)))
    }

    fn up(m: &mut Machine) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Up(F)))
    }

    const DENIED: Permissions = Permissions {
        accessibility: false,
        input_monitoring: true,
    };

    #[test]
    fn hook_loss_survives_a_permission_roundtrip() {
        // macOS: Rechteentzug deaktiviert auch den Tap, beide Meldungen kommen.
        let mut m = machine(Mode::Toggle);
        m.apply(Input::Permissions(DENIED));
        m.apply(Input::HookLost);
        m.apply(Input::Permissions(Permissions::GRANTED));
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Hook));
        m.apply(Input::HookRestored);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().block, None);
    }

    #[test]
    fn permission_loss_survives_a_hook_roundtrip() {
        let mut m = machine(Mode::Toggle);
        m.apply(Input::HookLost);
        m.apply(Input::Permissions(DENIED));
        m.apply(Input::HookRestored);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Permission));
        m.apply(Input::Permissions(Permissions::GRANTED));
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn hotkey_works_again_after_the_hook_lost_its_release() {
        let mut m = machine(Mode::Toggle);
        down(&mut m);
        m.apply(Input::HookLost);
        // Das Loslassen geht mit dem toten Hook verloren.
        m.apply(Input::HookRestored);
        assert_eq!(m.phase(), Phase::Idle);
        assert!(matches!(down(&mut m).as_slice(), [Effect::EngineStart(..)]));
    }

    #[test]
    fn switching_to_hold_without_a_held_hotkey_stops() {
        let mut m = machine(Mode::Toggle);
        down(&mut m);
        up(&mut m);
        let effects = m
            .update_config(&ConfigPatch {
                mode: Some(Mode::Hold),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(effects, vec![Effect::SaveConfig, Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn switching_to_hold_with_the_hotkey_held_keeps_running() {
        let mut m = machine(Mode::Toggle);
        down(&mut m);
        m.update_config(&ConfigPatch {
            mode: Some(Mode::Hold),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(up(&mut m), vec![Effect::EngineStop]);
    }

    #[test]
    fn clearing_the_hotkey_in_hold_mode_stops() {
        let mut m = machine(Mode::Hold);
        down(&mut m);
        let effects = m
            .update_config(&ConfigPatch {
                clear_hotkey: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(effects, vec![Effect::SaveConfig, Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn stale_engine_stop_does_not_end_a_newer_run() {
        let mut m = machine(Mode::Toggle);
        let first = match down(&mut m).as_slice() {
            [Effect::EngineStart(_, run)] => *run,
            other => panic!("unexpected {other:?}"),
        };
        up(&mut m);
        // Die Engine stoppt selbst, die Meldung ist noch unterwegs. Der Nutzer schaltet aus und wieder an.
        down(&mut m);
        up(&mut m);
        let second = match down(&mut m).as_slice() {
            [Effect::EngineStart(_, run)] => *run,
            other => panic!("unexpected {other:?}"),
        };
        assert_ne!(first, second);
        m.apply(Input::EngineStopped(StopReason::FocusLost, first));
        assert_eq!(m.phase(), Phase::Running);
        m.apply(Input::EngineStopped(StopReason::FocusLost, second));
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::FocusLost));
    }
}

#[cfg(test)]
mod holds_tests {
    use super::*;
    use crate::platform::mouse_label;

    fn label(trigger: Trigger) -> String {
        match trigger {
            Trigger::Key(code) => format!("Key {code}"),
            Trigger::Mouse(button) => mouse_label(button).to_string(),
        }
    }

    #[test]
    fn holds_follows_physical_down_up_and_hook_loss() {
        let keymap = Keymap {
            esc: Trigger::Key(27),
            label,
        };
        let mut m = Machine::new(Config::default(), keymap, Permissions::GRANTED, false);
        let f = Trigger::Key(70);
        assert!(!m.holds(f));
        m.apply(Input::Physical(InputEvent::Down(f)));
        assert!(m.holds(f));
        m.apply(Input::Physical(InputEvent::Up(f)));
        assert!(!m.holds(f));
        m.apply(Input::Physical(InputEvent::Down(f)));
        m.apply(Input::HookLost);
        assert!(!m.holds(f));
    }
}
