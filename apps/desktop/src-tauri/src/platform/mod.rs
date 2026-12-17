use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[cfg(test)]
pub mod mock;
#[cfg(windows)]
pub mod windows;

/// Maustaste, die die Engine klickt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClickButton {
    Left,
    Right,
}

/// Physische Maustaste, die als Hotkey dienen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

/// Eine physische Taste oder Maustaste. `Key` trägt den nativen Tastencode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    Key(u32),
    Mouse(MouseButton),
}

/// Physische Eingabe aus dem Hook, injizierte Events sind schon entfernt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Down(Trigger),
    Up(Trigger),
}

/// Windows: `handle` ist das HWND, `app` leer. macOS: `handle` 0, `app` die Bundle-ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetId {
    pub handle: u64,
    pub pid: u32,
    pub app: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub id: TargetId,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Permissions {
    pub accessibility: bool,
    pub input_monitoring: bool,
}

impl Permissions {
    pub const GRANTED: Permissions = Permissions {
        accessibility: true,
        input_monitoring: true,
    };

    pub fn all(&self) -> bool {
        self.accessibility && self.input_monitoring
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionKind {
    Accessibility,
    InputMonitoring,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformError(pub String);

/// Monotone Zeit seit einem beliebigen, festen Startpunkt.
pub trait Clock: Send + Sync {
    fn now(&self) -> Duration;
}

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Meldung aus dem Eingabe-Hook. Injizierte Events sind schon entfernt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    Input(InputEvent),
    /// Das System hat den Hook abgeschaltet. Es kommen keine Eingaben mehr.
    Lost,
}

pub type InputSink = Box<dyn Fn(HookEvent) + Send>;

/// Laufender Eingabe-Hook. Drop beendet den Hook und seine Threads.
pub trait InputHook: Send {}

/// Plattformabhängige Angaben für den Zustandsautomaten: der Code von Esc und
/// die Anzeigenamen der Tasten.
#[derive(Clone, Copy)]
pub struct Keymap {
    pub esc: Trigger,
    pub label: fn(Trigger) -> String,
}

pub fn mouse_label(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "Mouse Left",
        MouseButton::Right => "Mouse Right",
        MouseButton::Middle => "Mouse Middle",
        MouseButton::X1 => "Mouse 4",
        MouseButton::X2 => "Mouse 5",
    }
}

pub trait Platform: Send + Sync {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn foreground(&self) -> Result<Option<Target>, PlatformError>;
    fn permissions(&self) -> Permissions;
    fn open_permission_settings(&self, kind: PermissionKind) -> Result<(), PlatformError>;
    /// Startet den globalen Hook für Tastatur und Maus. Es läuft höchstens einer.
    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError>;
    fn keymap(&self) -> Keymap;
    /// Ob die Taste laut System gerade gedrückt ist. `None`: keine verlässliche Auskunft.
    /// Dient dem Abgleich, falls dem Hook ein Loslassen entgangen ist.
    fn is_pressed(&self, _trigger: Trigger) -> Option<bool> {
        None
    }
    /// Ob der Mauszeiger über einem Fenster des Clickers steht. Dort klickt die Engine
    /// nicht, und ein Mausklick dort zählt nicht als aufgenommener Hotkey.
    fn pointer_over_own_window(&self) -> bool {
        false
    }

    /// Höhere Timer-Auflösung, nur während die Engine klickt. Ohne Wirkung auf
    /// Systemen, die sie nicht brauchen.
    fn precise_timing(&self, _on: bool) {}
}

/// Platzhalter für Systeme ohne Adapter. Die App startet damit, bleibt aber blockiert,
/// weil sich kein Eingabe-Hook starten lässt.
pub struct UnsupportedPlatform;

impl Platform for UnsupportedPlatform {
    fn mouse_down(&self, _button: ClickButton) -> Result<(), PlatformError> {
        Err(PlatformError(
            "Dieses System wird noch nicht unterstützt".into(),
        ))
    }

    fn mouse_up(&self, _button: ClickButton) -> Result<(), PlatformError> {
        Err(PlatformError(
            "Dieses System wird noch nicht unterstützt".into(),
        ))
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        Ok(None)
    }

    fn permissions(&self) -> Permissions {
        Permissions::GRANTED
    }

    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Err(PlatformError(
            "Dieses System wird noch nicht unterstützt".into(),
        ))
    }

    fn start_input_hook(&self, _sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
        Err(PlatformError(
            "Dieses System wird noch nicht unterstützt".into(),
        ))
    }

    fn keymap(&self) -> Keymap {
        Keymap {
            esc: Trigger::Key(0),
            label: unsupported_label,
        }
    }
}

fn unsupported_label(trigger: Trigger) -> String {
    match trigger {
        Trigger::Key(code) => format!("Key {code}"),
        Trigger::Mouse(button) => mouse_label(button).to_string(),
    }
}

/// Der Adapter des laufenden Systems. macOS folgt in einem späteren Schritt.
pub fn native() -> Result<Arc<dyn Platform>, PlatformError> {
    #[cfg(windows)]
    {
        Ok(Arc::new(windows::WindowsPlatform::new()))
    }
    #[cfg(not(windows))]
    {
        Err(PlatformError(
            "Dieses System wird noch nicht unterstützt".into(),
        ))
    }
}

/// Reicht Hook-Meldungen auf einem eigenen Thread an die Senke weiter. Der
/// Hook-Callback selbst schickt nur in den Kanal und kehrt sofort zurück. Das ist
/// nötig, weil beide Systeme einen Hook abschalten, der zu langsam antwortet.
/// Der Thread endet, sobald alle Sender weg sind. Drop wartet darauf: Der Hook
/// muss seinen Sender also vorher freigeben.
pub struct Dispatcher {
    join: Option<JoinHandle<()>>,
}

impl Dispatcher {
    pub fn spawn(sink: InputSink) -> std::io::Result<(Dispatcher, Sender<HookEvent>)> {
        let (tx, rx) = mpsc::channel::<HookEvent>();
        let join = std::thread::Builder::new()
            .name("input-dispatch".into())
            .spawn(move || {
                while let Ok(event) = rx.recv() {
                    sink(event);
                }
            })?;
        Ok((Dispatcher { join: Some(join) }, tx))
    }
}

impl Drop for Dispatcher {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn mouse_labels_are_distinct() {
        let all = [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::X1,
            MouseButton::X2,
        ];
        let labels: Vec<&str> = all.iter().map(|b| mouse_label(*b)).collect();
        assert_eq!(
            labels,
            [
                "Mouse Left",
                "Mouse Right",
                "Mouse Middle",
                "Mouse 4",
                "Mouse 5"
            ]
        );
    }

    #[test]
    fn a_slow_sink_does_not_block_the_sender() {
        let (dispatcher, tx) = Dispatcher::spawn(Box::new(|_| {
            std::thread::sleep(Duration::from_millis(100));
        }))
        .unwrap();
        let start = Instant::now();
        for _ in 0..3 {
            tx.send(HookEvent::Lost).unwrap();
        }
        let sending = start.elapsed();
        drop(tx);
        drop(dispatcher);
        assert!(
            sending < Duration::from_millis(50),
            "Senden dauerte {sending:?}"
        );
        assert!(start.elapsed() >= Duration::from_millis(300));
    }

    #[test]
    fn dispatcher_forwards_in_order_and_ends_when_senders_are_gone() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink_seen = seen.clone();
        let (dispatcher, tx) =
            Dispatcher::spawn(Box::new(move |event| sink_seen.lock().unwrap().push(event)))
                .unwrap();
        let f = Trigger::Key(70);
        tx.send(HookEvent::Input(InputEvent::Down(f))).unwrap();
        tx.send(HookEvent::Input(InputEvent::Up(f))).unwrap();
        tx.send(HookEvent::Lost).unwrap();
        drop(tx);
        drop(dispatcher);
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                HookEvent::Input(InputEvent::Down(f)),
                HookEvent::Input(InputEvent::Up(f)),
                HookEvent::Lost
            ]
        );
    }
}
