use super::{
    mouse_label, ClickButton, HookEvent, InputHook, InputSink, Keymap, PermissionKind, Permissions,
    Platform, PlatformError, Target, TargetId, Trigger,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    Down(ClickButton),
    Up(ClickButton),
}

pub struct MockPlatform {
    calls: Mutex<Vec<Call>>,
    foreground: Mutex<Option<Target>>,
    fail_down: AtomicBool,
    fail_up: AtomicBool,
    fail_foreground: AtomicBool,
    fail_hook: AtomicBool,
    sink: Mutex<Option<InputSink>>,
    hook_running: Arc<AtomicBool>,
    timing_calls: Mutex<Vec<bool>>,
    permissions: Mutex<Permissions>,
    pressed: Mutex<Option<bool>>,
    over_own_window: Mutex<bool>,
}

struct MockHook {
    running: Arc<AtomicBool>,
}

impl InputHook for MockHook {}

impl Drop for MockHook {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

fn mock_label(trigger: Trigger) -> String {
    match trigger {
        Trigger::Key(code) => format!("Key {code}"),
        Trigger::Mouse(button) => mouse_label(button).to_string(),
    }
}

pub fn target(handle: u64, name: &str) -> Target {
    Target {
        id: TargetId {
            handle,
            pid: 100,
            app: String::new(),
        },
        name: name.to_string(),
    }
}

impl MockPlatform {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            foreground: Mutex::new(None),
            fail_down: AtomicBool::new(false),
            fail_up: AtomicBool::new(false),
            fail_foreground: AtomicBool::new(false),
            fail_hook: AtomicBool::new(false),
            sink: Mutex::new(None),
            hook_running: Arc::new(AtomicBool::new(false)),
            timing_calls: Mutex::new(Vec::new()),
            permissions: Mutex::new(Permissions::GRANTED),
            pressed: Mutex::new(None),
            over_own_window: Mutex::new(false),
        })
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn downs(&self) -> usize {
        self.calls()
            .iter()
            .filter(|c| matches!(c, Call::Down(_)))
            .count()
    }

    pub fn ups(&self) -> usize {
        self.calls()
            .iter()
            .filter(|c| matches!(c, Call::Up(_)))
            .count()
    }

    pub fn set_foreground(&self, target: Option<Target>) {
        *self.foreground.lock().unwrap() = target;
    }

    pub fn set_fail_down(&self, fail: bool) {
        self.fail_down.store(fail, Ordering::SeqCst);
    }

    pub fn set_fail_up(&self, fail: bool) {
        self.fail_up.store(fail, Ordering::SeqCst);
    }

    pub fn set_fail_foreground(&self, fail: bool) {
        self.fail_foreground.store(fail, Ordering::SeqCst);
    }

    pub fn set_fail_hook(&self, fail: bool) {
        self.fail_hook.store(fail, Ordering::SeqCst);
    }

    pub fn hook_running(&self) -> bool {
        self.hook_running.load(Ordering::SeqCst)
    }

    /// Spielt eine Hook-Meldung ein, als käme sie vom System.
    pub fn emit(&self, event: HookEvent) {
        if !self.hook_running() {
            return;
        }
        if let Some(sink) = self.sink.lock().unwrap().as_ref() {
            sink(event);
        }
    }

    pub fn set_permissions(&self, permissions: Permissions) {
        *self.permissions.lock().unwrap() = permissions;
    }

    /// Antwort auf `is_pressed`, für jede Taste gleich.
    pub fn set_pressed(&self, pressed: Option<bool>) {
        *self.pressed.lock().unwrap() = pressed;
    }

    pub fn set_pointer_over_own_window(&self, over: bool) {
        *self.over_own_window.lock().unwrap() = over;
    }

    pub fn timing_calls(&self) -> Vec<bool> {
        self.timing_calls.lock().unwrap().clone()
    }
}

impl Platform for MockPlatform {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError> {
        if self.fail_down.load(Ordering::SeqCst) {
            return Err(PlatformError("down".into()));
        }
        self.calls.lock().unwrap().push(Call::Down(button));
        Ok(())
    }

    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError> {
        if self.fail_up.load(Ordering::SeqCst) {
            return Err(PlatformError("up".into()));
        }
        self.calls.lock().unwrap().push(Call::Up(button));
        Ok(())
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        if self.fail_foreground.load(Ordering::SeqCst) {
            return Err(PlatformError("foreground".into()));
        }
        Ok(self.foreground.lock().unwrap().clone())
    }

    fn permissions(&self) -> Permissions {
        *self.permissions.lock().unwrap()
    }

    fn is_pressed(&self, _trigger: Trigger) -> Option<bool> {
        *self.pressed.lock().unwrap()
    }

    fn pointer_over_own_window(&self) -> bool {
        *self.over_own_window.lock().unwrap()
    }

    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Ok(())
    }

    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
        if self.fail_hook.load(Ordering::SeqCst) {
            return Err(PlatformError("hook".into()));
        }
        *self.sink.lock().unwrap() = Some(sink);
        self.hook_running.store(true, Ordering::SeqCst);
        Ok(Box::new(MockHook {
            running: self.hook_running.clone(),
        }))
    }

    fn keymap(&self) -> Keymap {
        Keymap {
            esc: Trigger::Key(27),
            label: mock_label,
        }
    }

    fn precise_timing(&self, on: bool) {
        self.timing_calls.lock().unwrap().push(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_calls_in_order() {
        let p = MockPlatform::new();
        p.mouse_down(ClickButton::Left).unwrap();
        p.mouse_up(ClickButton::Left).unwrap();
        p.mouse_down(ClickButton::Right).unwrap();
        assert_eq!(
            p.calls(),
            vec![
                Call::Down(ClickButton::Left),
                Call::Up(ClickButton::Left),
                Call::Down(ClickButton::Right)
            ]
        );
        assert_eq!(p.downs(), 2);
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn failures_are_switchable_and_not_recorded() {
        let p = MockPlatform::new();
        p.set_fail_down(true);
        assert!(p.mouse_down(ClickButton::Left).is_err());
        p.set_fail_up(true);
        assert!(p.mouse_up(ClickButton::Left).is_err());
        assert!(p.calls().is_empty());
        p.set_fail_foreground(true);
        assert!(p.foreground().is_err());
    }

    #[test]
    fn foreground_is_settable() {
        let p = MockPlatform::new();
        assert_eq!(p.foreground(), Ok(None));
        p.set_foreground(Some(target(7, "Minecraft")));
        assert_eq!(p.foreground().unwrap().unwrap().name, "Minecraft");
        assert_eq!(target(7, "a").id, target(7, "b").id);
        assert_ne!(target(7, "a").id, target(8, "a").id);
    }
}

#[cfg(test)]
mod hook_tests {
    use super::*;
    use crate::platform::{HookEvent, InputEvent, Trigger};

    #[test]
    fn hook_delivers_events_until_it_is_dropped() {
        let p = MockPlatform::new();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink_seen = seen.clone();
        assert!(!p.hook_running());
        let hook = p
            .start_input_hook(Box::new(move |event| sink_seen.lock().unwrap().push(event)))
            .unwrap();
        assert!(p.hook_running());
        let down = HookEvent::Input(InputEvent::Down(Trigger::Key(70)));
        p.emit(down);
        drop(hook);
        assert!(!p.hook_running());
        p.emit(HookEvent::Lost);
        assert_eq!(*seen.lock().unwrap(), vec![down]);
    }

    #[test]
    fn hook_start_can_fail() {
        let p = MockPlatform::new();
        p.set_fail_hook(true);
        assert!(p.start_input_hook(Box::new(|_| {})).is_err());
        assert!(!p.hook_running());
    }

    #[test]
    fn keymap_names_keys_and_mouse_buttons() {
        let keymap = MockPlatform::new().keymap();
        assert_eq!(keymap.esc, Trigger::Key(27));
        assert_eq!((keymap.label)(Trigger::Key(70)), "Key 70");
        assert_eq!(
            (keymap.label)(Trigger::Mouse(crate::platform::MouseButton::X1)),
            "Mouse 4"
        );
    }
}
