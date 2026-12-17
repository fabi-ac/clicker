# fabi.ac Clicker, Teil 2: Windows- und macOS-Adapter (Etappe 3) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Die App kann auf Windows 11 und macOS echte Klicks erzeugen, Tastatur und Maus systemweit mitlesen, das Vordergrundfenster bestimmen und Berechtigungen prüfen. Ein `Controller` verbindet das mit Engine und Zustandsautomat aus Teil 1.

**Architecture:** `Platform` bekommt vier neue Methoden (`start_input_hook`, `keymap`, `is_pressed`, `precise_timing`). `platform/windows.rs` und `platform/macos.rs` setzen den Trait um, getrennt per `cfg`. Die Hook-Prozeduren des Systems schicken nur in einen Kanal, ein eigener Thread (`Dispatcher`) reicht die Meldungen weiter. `controller.rs` besitzt Engine, Hook und einen Abfrage-Thread, der alle 250 ms Berechtigungen, Hook, Vordergrundfenster und Tastenstand prüft. Die Oberfläche (Etappe 4) spricht später nur mit dem `Controller`.

**Tech Stack:** Rust stable 1.100, Edition 2021. Windows: `windows-sys` 0.101. macOS: `objc2-core-graphics`, `objc2-core-foundation`, `objc2-app-kit`, `objc2-application-services`, `objc2-foundation` (je 0.3.2). Kein tokio, kein Tauri-Plugin.

**Spec:** `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md` (dazu `CLAUDE.md` im Repo-Wurzelverzeichnis), hier Abschnitte 7, 8 und 9.

Dieser Plan deckt Etappe 3 aus Abschnitt 16 der Spec ab. Der gesamte Rust-Code in diesem Plan wurde vorab in einem Wegwerf-Crate gebaut: 111 Tests grün auf macOS, `cargo clippy --all-targets -- -D warnings` ohne Befund für macOS und für das Target `x86_64-pc-windows-msvc`. Auf Windows ausgeführt wurde davon nichts.

## Global Constraints

- Arbeitsverzeichnis ist das Repo-Wurzelverzeichnis. Vor jedem `cargo`-Befehl: `export PATH="$HOME/.cargo/bin:$PATH"`.
- Arbeit auf dem Branch `feat/adapters`, abgezweigt von `main`.
- Kein Push, kein Anlegen eines GitHub-Repos, kein Tag, kein Aktivieren von GitHub Pages. Dafür braucht es jeweils eine eigene Freigabe des Maintainers.
- Kein `unwrap()` und kein `expect()` in produktivem Code (in Tests erlaubt). Jeder `unsafe`-Block trägt einen `SAFETY`-Kommentar.
- Die Hook-Prozeduren (Windows) und der Tap-Callback (macOS) dürfen nie warten und nie paniken: nur filtern, übersetzen, in den Kanal schicken. Beide Systeme schalten einen Hook ab, der zu langsam antwortet.
- Keine Abhängigkeiten über die in Task 2, 3 und 4 genannten hinaus. Versionen exakt wie dort.
- Nach jedem Einfügen von Rust-Code `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml` ausführen. Der Code in diesem Plan ist bereits so formatiert.
- Auf dem Entwicklungs-Mac nichts ausführen, das wirklich klickt oder Tasten anzeigt (`smoke click`, `smoke listen`), ohne dass der Maintainer dabei ist. `smoke info` ändert nichts und ist frei.
- Keine absoluten lokalen Pfade und keine Secrets in committeten Dateien. Texte in Markdown ohne Em-Dash (U+2014).
- Commits enden mit der Zeile `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

Abweichungen von der Spec, die dieser Plan bewusst festlegt:

- `foreground()` liefert `Option<Target>` (Kennung plus Anzeigename) statt `Option<TargetId>`. Das gilt schon seit Teil 1.
- `InputSink` ist eine Funktion `Box<dyn Fn(HookEvent) + Send>`, `HookHandle` heißt `Box<dyn InputHook>`.
- Neu gegenüber Abschnitt 9: `keymap()` (Code von Esc und Tastennamen), `is_pressed()` (Tastenstand laut System) und `precise_timing()` (Timer-Auflösung unter Windows).
- Timer-Auflösung unter Windows: `timeBeginPeriod(1)` nur während Running. Laut Microsoft gilt der Wert seit Windows 10 2004 nur für den eigenen Prozess, und Windows 11 garantiert ihn nicht, wenn das Fenster verdeckt oder minimiert ist. Ob die Klickrate darunter leidet, zeigt erst die Messung auf dem Rechner des Maintainers (Task 6).
- Schaltet das System den Hook ab, wird der Zustand Blocked und die Engine stoppt (wie Spec 9.2). Die nächste Abfrage (spätestens nach 250 ms) startet den Hook neu, dann ist der Zustand wieder Idle. Die Engine startet nicht von selbst, der Stoppgrund `HookFailed` bleibt sichtbar.
- Windows kann einen entfernten Hook nicht melden (laut Microsoft nicht erkennbar). `HookEvent::Lost` kommt deshalb nur unter macOS.
- Ein blockierter Klick unter Windows lässt sich nicht sicher auf UIPI zurückführen. Die Meldung lautet deshalb „möglicherweise läuft das Ziel als Administrator“.
- Tastennamen folgen der US-Belegung. Namen nach dem aktiven Tastaturlayout sind nicht Teil dieses Plans.
- Neues Hilfs-Crate `tools/core-check`: Es bindet die Tauri-freien Module per `#[path]` ein, damit der Windows-Code auf dem Mac typgeprüft werden kann. Das Tauri-Crate selbst lässt sich auf dem Mac nicht für Windows prüfen (`tauri-build` verlangt dort `llvm-rc`). Die Dateien bleiben an dem Ort, den `CLAUDE.md` vorgibt.

## Review Focus

1. Die Verarbeitung einer Eingabe dauert lange (zum Beispiel weil gerade gespeichert wird). Erwartet: Die Hook-Prozedur kehrt trotzdem sofort zurück, die Reihenfolge der Meldungen bleibt erhalten. Test in Task 1 (`dispatcher_forwards_in_order_and_ends_when_senders_are_gone`).
2. Dem Hook entgeht das Loslassen des Hotkeys im Hold-Modus (Fensterwechsel, Sperrbildschirm). Erwartet: Die Engine stoppt bei der nächsten Abfrage, statt endlos zu klicken. Test in Task 5 (`missed_key_up_is_reconciled_against_the_system_key_state`).
3. Die Berechtigung wird während Running entzogen. Erwartet: Stopp, Blocked, Taste freigegeben, Hook beendet. Test in Task 5 (`losing_permission_while_running_stops_and_removes_the_hook`).
4. macOS schaltet den Tap ab, während geklickt wird. Erwartet: Stopp mit Grund `HookFailed`, danach neuer Hook, kein automatischer Neustart. Test in Task 5 (`hook_loss_stops_the_run_and_the_next_check_restarts_the_hook`).
5. Die App wird beendet, während die Maustaste synthetisch gedrückt ist. Erwartet: Taste freigegeben, Hook und Threads beendet, Timer-Auflösung zurückgesetzt. Test in Task 5 (`dropping_the_controller_releases_the_button_and_ends_the_hook`).

## Dateien

| Datei | Aufgabe |
|---|---|
| `apps/desktop/src-tauri/src/platform/mod.rs` (ändern) | Trait `Platform` erweitern, `HookEvent`, `InputSink`, `InputHook`, `Keymap`, `mouse_label`, `Dispatcher`, `native()` |
| `apps/desktop/src-tauri/src/platform/mock.rs` (ändern) | Mock für Hook, Berechtigungen, Tastenstand, Timer-Aufrufe |
| `apps/desktop/src-tauri/src/engine.rs` (ändern) | `precise_timing` nur während Running |
| `apps/desktop/src-tauri/src/state.rs` (ändern) | `Keymap` zieht nach `platform`, neue Methode `holds` |
| `apps/desktop/src-tauri/src/platform/macos.rs` (neu) | macOS-Adapter |
| `apps/desktop/src-tauri/src/platform/windows.rs` (neu) | Windows-Adapter |
| `apps/desktop/src-tauri/src/controller.rs` (neu) | Verdrahtung von Hook, Automat, Engine und Systemabfragen |
| `apps/desktop/src-tauri/examples/smoke.rs` (neu) | Handprobe für den Adapter des laufenden Systems |
| `tools/core-check/` (neu) | Typprüfung des Kerns für das Windows-Target |

---

### Task 1: Hook-Schnittstelle, Mock und Timer-Umschaltung

**Files:**
- Modify: `apps/desktop/src-tauri/src/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/platform/mock.rs`
- Modify: `apps/desktop/src-tauri/src/engine.rs`
- Modify: `apps/desktop/src-tauri/src/state.rs`

**Interfaces:**
- Consumes: aus Teil 1 `Platform`, `Clock`, `Trigger`, `InputEvent`, `MouseButton`, `EngineHandle::spawn(platform, clock, on_event)`, `Machine`.
- Produces:
  - `pub enum HookEvent { Input(InputEvent), Lost }`
  - `pub type InputSink = Box<dyn Fn(HookEvent) + Send>`
  - `pub trait InputHook: Send {}` (Drop beendet den Hook)
  - `pub struct Keymap { pub esc: Trigger, pub label: fn(Trigger) -> String }` in `platform`, weiter erreichbar als `state::Keymap`
  - `pub fn mouse_label(button: MouseButton) -> &'static str`
  - `Platform::start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError>`
  - `Platform::keymap(&self) -> Keymap`
  - `Platform::is_pressed(&self, trigger: Trigger) -> Option<bool>` (Default `None`)
  - `Platform::precise_timing(&self, on: bool)` (Default ohne Wirkung)
  - `Dispatcher::spawn(sink: InputSink) -> std::io::Result<(Dispatcher, Sender<HookEvent>)>`
  - `Machine::holds(&self, trigger: Trigger) -> bool`
  - Mock: `set_fail_hook`, `hook_running`, `emit`, `timing_calls`, `set_permissions`, `set_pressed`

- [ ] **Step 1: Branch anlegen**

```bash
git switch -c feat/adapters
```

- [ ] **Step 2: Fehlschlagende Tests schreiben**

An das Ende von `apps/desktop/src-tauri/src/platform/mod.rs` anhängen:

```rust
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
```

An das Ende von `apps/desktop/src-tauri/src/platform/mock.rs` anhängen:

```rust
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
```

An das Ende von `apps/desktop/src-tauri/src/engine.rs` anhängen:

```rust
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
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(p.timing_calls(), vec![true]);
        handle.send(Command::Stop);
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(p.timing_calls(), vec![true, false]);
    }

    #[test]
    fn precise_timing_is_switched_off_on_shutdown_and_self_stop() {
        let p = MockPlatform::new();
        let handle = spawn(&p);
        handle.send(Command::Start(slow(), 1));
        std::thread::sleep(Duration::from_millis(60));
        drop(handle);
        assert_eq!(p.timing_calls(), vec![true, false]);

        let failing = MockPlatform::new();
        failing.set_fail_down(true);
        let handle = spawn(&failing);
        handle.send(Command::Start(slow(), 1));
        std::thread::sleep(Duration::from_millis(60));
        let calls = failing.timing_calls();
        assert_eq!(calls.last(), Some(&false));
        drop(handle);
    }
}
```

An das Ende von `apps/desktop/src-tauri/src/state.rs` anhängen:

```rust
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
```

- [ ] **Step 3: Tests laufen lassen und Fehlschlag prüfen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked`
Expected: Kompilierfehler, darunter `cannot find type 'HookEvent'`, `cannot find type 'Dispatcher'`, `no method named 'timing_calls'`, `no method named 'holds'`.

- [ ] **Step 4: `platform/mod.rs` umsetzen**

Die Datei `apps/desktop/src-tauri/src/platform/mod.rs` vollständig durch diesen Inhalt ersetzen. Die Tests aus Step 2 sind darin unverändert enthalten.

```rust
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[cfg(test)]
pub mod mock;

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
    /// Höhere Timer-Auflösung, nur während die Engine klickt. Ohne Wirkung auf
    /// Systemen, die sie nicht brauchen.
    fn precise_timing(&self, _on: bool) {}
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
```

- [ ] **Step 5: `platform/mock.rs` umsetzen**

Die Datei `apps/desktop/src-tauri/src/platform/mock.rs` vollständig durch diesen Inhalt ersetzen. Die Tests aus Step 2 sind darin unverändert enthalten.

```rust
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
```

- [ ] **Step 6: `state.rs` anpassen**

In `apps/desktop/src-tauri/src/state.rs` die Definition von `Keymap` samt ihrem Doc-Kommentar entfernen:

```rust
/// Plattformabhängige Angaben, die der Automat braucht: der Code von Esc und
/// die Anzeigenamen der Tasten.
#[derive(Clone, Copy)]
pub struct Keymap {
    pub esc: Trigger,
    pub label: fn(Trigger) -> String,
}
```

Die Import-Zeile `use crate::platform::{InputEvent, Permissions, Target, Trigger};` ersetzen durch:

```rust
pub use crate::platform::Keymap;
use crate::platform::{InputEvent, Permissions, Target, Trigger};
```

In `impl Machine` direkt nach der Methode `config` einfügen:

```rust
    /// Ob der Automat die Taste für physisch gedrückt hält.
    pub fn holds(&self, trigger: Trigger) -> bool {
        self.held.contains(&trigger)
    }
```

- [ ] **Step 7: `engine.rs` anpassen**

In `EngineHandle::spawn` zwei Zeilen ändern, damit der Worker die Plattform selbst kennt:

```rust
        let core = EngineCore::new(platform.clone(), seed);
        let join = std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || run(core, platform, clock, rx, on_event))?;
```

Die Funktion `run` vollständig ersetzen durch:

```rust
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
```

- [ ] **Step 8: Tests laufen lassen**

Run: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked`
Expected: `test result: ok. 93 passed; 0 failed` für das Lib-Target (85 aus Teil 1, 8 neue).

- [ ] **Step 9: Clippy und Commit**

Run: `pnpm rust:fmt && pnpm rust:clippy`
Expected: beide ohne Befund.

```bash
git add apps/desktop/src-tauri/src
git commit -m "feat(desktop): Hook-Schnittstelle, Dispatcher und Timer-Umschaltung" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: Prüf-Crate für das Windows-Target

**Files:**
- Create: `tools/core-check/Cargo.toml`
- Create: `tools/core-check/src/lib.rs`
- Create: `tools/core-check/Cargo.lock` (von cargo erzeugt)
- Modify: `package.json`

**Interfaces:**
- Consumes: die Module `config`, `engine`, `error`, `platform`, `state` der Desktop-App.
- Produces: Root-Skript `pnpm rust:check:windows`. Spätere Tasks ergänzen in `tools/core-check/Cargo.toml` dieselben Abhängigkeiten wie im Tauri-Crate und in `lib.rs` das Modul `controller`.

- [ ] **Step 1: Windows-Target sicherstellen**

Run: `rustup target add x86_64-pc-windows-msvc`
Expected: `installed` oder `up to date`.

- [ ] **Step 2: Crate anlegen**

`tools/core-check/Cargo.toml`:

```toml
[package]
name = "fabi-clicker-core-check"
version = "0.1.0"
description = "Prüft den Tauri-freien Kern des Clickers für ein anderes Zielsystem"
edition = "2021"
publish = false

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

`tools/core-check/src/lib.rs` (ohne die Zeilen für `controller`, sie kommen in Task 5):

```rust
//! Bindet die Tauri-freien Module der Desktop-App ein, damit sie sich auch für ein
//! anderes Zielsystem prüfen lassen (`cargo clippy --target x86_64-pc-windows-msvc`).
//! Das Tauri-Crate selbst braucht dafür Windows-Werkzeuge, die es auf dem Mac nicht gibt.
//! Hier steht kein eigener Code. Die Abhängigkeiten in `Cargo.toml` müssen denen der
//! eingebundenen Module in `apps/desktop/src-tauri/Cargo.toml` entsprechen.

#[path = "../../../apps/desktop/src-tauri/src/config.rs"]
pub mod config;
#[path = "../../../apps/desktop/src-tauri/src/engine.rs"]
pub mod engine;
#[path = "../../../apps/desktop/src-tauri/src/error.rs"]
pub mod error;
#[path = "../../../apps/desktop/src-tauri/src/platform/mod.rs"]
pub mod platform;
#[path = "../../../apps/desktop/src-tauri/src/state.rs"]
pub mod state;
```

- [ ] **Step 3: Root-Skript ergänzen**

In `package.json` unter `scripts` nach `rust:test` einfügen:

```json
    "rust:check:windows": "cargo clippy --manifest-path tools/core-check/Cargo.toml --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings",
```

Das Skript gehört bewusst nicht zu `pnpm check`: Der Windows-Runner in CI baut und testet den Code ohnehin nativ, und auf dem macOS-Runner fehlt das Target.

- [ ] **Step 4: Lockfile erzeugen und prüfen**

Run: `cargo generate-lockfile --manifest-path tools/core-check/Cargo.toml && pnpm rust:check:windows`
Expected: `Finished`, keine Warnung.

Run: `cargo test --manifest-path tools/core-check/Cargo.toml --locked`
Expected: `test result: ok. 93 passed` (dieselben Tests wie im Tauri-Crate, hier über `#[path]` eingebunden).

- [ ] **Step 5: Commit**

```bash
git add tools/core-check/Cargo.toml tools/core-check/Cargo.lock tools/core-check/src/lib.rs package.json
git commit -m "chore: Prüf-Crate für die Typprüfung des Kerns gegen Windows" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: macOS-Adapter

**Files:**
- Create: `apps/desktop/src-tauri/src/platform/macos.rs`
- Modify: `apps/desktop/src-tauri/src/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/Cargo.lock`
- Modify: `tools/core-check/Cargo.toml`, `tools/core-check/Cargo.lock`

**Interfaces:**
- Consumes: alles aus Task 1.
- Produces: `platform::macos::MacPlatform` (`new()`, `impl Platform`), `platform::native() -> Result<Arc<dyn Platform>, PlatformError>`.

Hintergrund für den Umsetzer:
- Eigene Klicks tragen `SELF_MARK` im Feld `kCGEventSourceUserData`. Ob das Feld bei über `kCGHIDEventTap` geposteten Events erhalten bleibt, ist nicht dokumentiert. Die Handprobe in Task 6 (`smoke click`) prüft genau das.
- `FlagsChanged` sagt nur, welcher Modifier sich geändert hat. Gedrückt oder losgelassen folgt aus dem geräteabhängigen Flag-Bit (links und rechts getrennt), dazu führt der Tap eine Menge gedrückter Modifier.
- `CFRunLoop` ist in den Bindings nicht `Send`. Der Wrapper `RunLoopHandle` wird nur für `stop` und `wake_up` benutzt.
- `permissions()` nutzt `AXIsProcessTrusted` (Bedienungshilfen) und `CGPreflightListenEventAccess` (Eingabeüberwachung). Beide fragen nur ab und lösen keinen Dialog aus. Dialoge entstehen erst in `open_permission_settings`.
- Die Adresse `x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility` (und `?Privacy_ListenEvent`) ist gebräuchlich, von Apple aber nicht dokumentiert.

- [ ] **Step 1: Abhängigkeiten eintragen**

In `apps/desktop/src-tauri/Cargo.toml` und in `tools/core-check/Cargo.toml` jeweils nach dem Abschnitt `[dependencies]` einfügen:

```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2-app-kit = { version = "0.3.2", default-features = false, features = ["std", "NSWorkspace", "NSRunningApplication", "libc"] }
objc2-application-services = { version = "0.3.2", default-features = false, features = ["std", "HIServices", "AXUIElement"] }
objc2-core-foundation = { version = "0.3.2", default-features = false, features = ["std", "CFRunLoop", "CFMachPort", "CFDate"] }
objc2-core-graphics = { version = "0.3.2", default-features = false, features = ["std", "CGEvent", "CGEventSource", "CGEventTypes", "CGRemoteOperation"] }
objc2-foundation = { version = "0.3.2", default-features = false, features = ["std", "NSString", "NSURL"] }
```

- [ ] **Step 2: Fehlschlagende Tests schreiben**

`apps/desktop/src-tauri/src/platform/macos.rs` neu anlegen, zunächst nur mit den Tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_name_known_keys_and_fall_back_to_the_code() {
        assert_eq!(label(Trigger::Key(KEY_ESC)), "Esc");
        assert_eq!(label(Trigger::Key(0x03)), "F");
        assert_eq!(label(Trigger::Key(0x61)), "F6");
        assert_eq!(label(Trigger::Key(0xFE)), "Key 254");
        assert_eq!(label(Trigger::Mouse(MouseButton::X2)), "Mouse 5");
    }

    #[test]
    fn modifier_press_and_release_follow_the_flag_bit() {
        let mut down = HashSet::new();
        let left_shift = Trigger::Key(0x38);
        let right_shift = Trigger::Key(0x3C);
        assert_eq!(
            modifier_event(0x38, NX_LEFT_SHIFT, &mut down),
            Some(InputEvent::Down(left_shift))
        );
        // Zweites Event mit gleichem Zustand: kein zweiter Druck.
        assert_eq!(modifier_event(0x38, NX_LEFT_SHIFT, &mut down), None);
        // Rechte Umschalttaste kommt dazu, die linke bleibt gedrückt.
        assert_eq!(
            modifier_event(0x3C, NX_LEFT_SHIFT | NX_RIGHT_SHIFT, &mut down),
            Some(InputEvent::Down(right_shift))
        );
        assert_eq!(
            modifier_event(0x38, NX_RIGHT_SHIFT, &mut down),
            Some(InputEvent::Up(left_shift))
        );
        assert_eq!(
            modifier_event(0x3C, 0, &mut down),
            Some(InputEvent::Up(right_shift))
        );
        // Loslassen ohne vorherigen Druck wird nicht gemeldet.
        assert_eq!(modifier_event(0x3C, 0, &mut down), None);
    }

    #[test]
    fn non_modifiers_and_caps_lock() {
        let mut down = HashSet::new();
        assert_eq!(modifier_event(0x03, 0, &mut down), None);
        let caps = Trigger::Key(KEY_CAPS_LOCK);
        assert_eq!(
            modifier_event(KEY_CAPS_LOCK, CGEventFlags::MaskAlphaShift.0, &mut down),
            Some(InputEvent::Down(caps))
        );
        assert_eq!(
            modifier_event(KEY_CAPS_LOCK, 0, &mut down),
            Some(InputEvent::Down(caps))
        );
    }

    #[test]
    fn extra_mouse_buttons_map_to_middle_x1_x2() {
        assert_eq!(other_button(2), Some(MouseButton::Middle));
        assert_eq!(other_button(3), Some(MouseButton::X1));
        assert_eq!(other_button(4), Some(MouseButton::X2));
        assert_eq!(other_button(0), None);
        assert_eq!(other_button(7), None);
    }

    #[test]
    fn event_mask_sets_one_bit_per_type() {
        let mask = mask_of(&[CGEventType::KeyDown, CGEventType::LeftMouseDown]);
        assert_eq!(
            mask,
            (1 << CGEventType::KeyDown.0) | (1 << CGEventType::LeftMouseDown.0)
        );
    }
}
```

In `apps/desktop/src-tauri/src/platform/mod.rs` direkt vor der Zeile `#[cfg(test)]` über `pub mod mock;` einfügen:

```rust
#[cfg(target_os = "macos")]
pub mod macos;
```

- [ ] **Step 3: Tests laufen lassen und Fehlschlag prüfen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml macos`
Expected: Kompilierfehler, darunter `cannot find function 'label'`, `cannot find function 'modifier_event'`, `cannot find function 'other_button'`, `cannot find function 'mask_of'`. (Ohne `--locked`, weil dieser Lauf `Cargo.lock` um die neuen Crates ergänzt.)

- [ ] **Step 4: Adapter umsetzen**

In `apps/desktop/src-tauri/src/platform/macos.rs` vor dem Testmodul einfügen:

```rust
//! macOS-Adapter: Klicks über `CGEvent`, Eingaben über einen lesenden
//! `CGEventTap`, Fokus über die vorderste App, Berechtigungen über TCC.

use super::{
    mouse_label, ClickButton, Dispatcher, HookEvent, InputEvent, InputHook, InputSink, Keymap,
    MouseButton, PermissionKind, Permissions, Platform, PlatformError, Target, TargetId, Trigger,
};
use objc2_app_kit::NSWorkspace;
use objc2_application_services::AXIsProcessTrusted;
use objc2_core_foundation::{
    kCFRunLoopCommonModes, kCFRunLoopDefaultMode, CFMachPort, CFRetained, CFRunLoop,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMouseButton,
    CGPreflightListenEventAccess, CGRequestListenEventAccess, CGRequestPostEventAccess,
};
use objc2_foundation::{NSString, NSURL};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Markierung im Feld `kCGEventSourceUserData`. Daran erkennt der Tap die eigenen Klicks.
const SELF_MARK: i64 = 0x4641_4249_434C_4B52;

const KEY_ESC: u32 = 0x35;
const KEY_CAPS_LOCK: u32 = 0x39;

pub struct MacPlatform;

impl MacPlatform {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MacPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for MacPlatform {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError> {
        post_click(true, button)
    }

    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError> {
        post_click(false, button)
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        Ok(frontmost_app())
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            // SAFETY: Abfrage ohne Parameter und ohne Nebenwirkung.
            accessibility: unsafe { AXIsProcessTrusted() },
            input_monitoring: CGPreflightListenEventAccess(),
        }
    }

    fn open_permission_settings(&self, kind: PermissionKind) -> Result<(), PlatformError> {
        // Die Anfrage trägt die App in die jeweilige Liste der Systemeinstellungen ein.
        // Erteilen kann die Berechtigung nur der Nutzer dort.
        let anchor = match kind {
            PermissionKind::Accessibility => {
                CGRequestPostEventAccess();
                "Privacy_Accessibility"
            }
            PermissionKind::InputMonitoring => {
                CGRequestListenEventAccess();
                "Privacy_ListenEvent"
            }
        };
        let address = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
        let url = NSURL::URLWithString(&NSString::from_str(&address))
            .ok_or_else(|| PlatformError("Adresse der Systemeinstellungen ungültig".into()))?;
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(PlatformError(
                "Systemeinstellungen ließen sich nicht öffnen".into(),
            ))
        }
    }

    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
        let (dispatcher, tx) =
            Dispatcher::spawn(sink).map_err(|e| PlatformError(format!("Thread-Start: {e}")))?;
        let tap = EventTap::start(tx)?;
        Ok(Box::new(MacHook {
            _tap: tap,
            _dispatcher: dispatcher,
        }))
    }

    fn keymap(&self) -> Keymap {
        Keymap {
            esc: Trigger::Key(KEY_ESC),
            label,
        }
    }

    fn is_pressed(&self, trigger: Trigger) -> Option<bool> {
        let state = CGEventSourceStateID::CombinedSessionState;
        match trigger {
            // Der Feststell-Zustand ist kein Tastendruck.
            Trigger::Key(KEY_CAPS_LOCK) => None,
            Trigger::Key(code) => Some(CGEventSource::key_state(state, u16::try_from(code).ok()?)),
            // Links und rechts spiegeln auch die eigenen Klicks: keine verlässliche Auskunft.
            Trigger::Mouse(MouseButton::Left | MouseButton::Right) => None,
            Trigger::Mouse(MouseButton::Middle) => {
                Some(CGEventSource::button_state(state, CGMouseButton::Center))
            }
            Trigger::Mouse(MouseButton::X1) => {
                Some(CGEventSource::button_state(state, CGMouseButton(3)))
            }
            Trigger::Mouse(MouseButton::X2) => {
                Some(CGEventSource::button_state(state, CGMouseButton(4)))
            }
        }
    }
}

/// Reihenfolge der Felder ist die Reihenfolge beim Drop: erst der Tap (gibt den
/// Sender frei), dann der Dispatcher (wartet auf das Ende seines Threads).
struct MacHook {
    _tap: EventTap,
    _dispatcher: Dispatcher,
}

impl InputHook for MacHook {}

// ---- Klicks ---------------------------------------------------------------------------------

fn post_click(down: bool, button: ClickButton) -> Result<(), PlatformError> {
    // Ein leeres Event liefert die aktuelle Mausposition.
    let probe =
        CGEvent::new(None).ok_or_else(|| PlatformError("CGEventCreate fehlgeschlagen".into()))?;
    let position = CGEvent::location(Some(&probe));
    let (event_type, mouse_button) = match (button, down) {
        (ClickButton::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
        (ClickButton::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
        (ClickButton::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
        (ClickButton::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
    };
    let event = CGEvent::new_mouse_event(None, event_type, position, mouse_button)
        .ok_or_else(|| PlatformError("CGEventCreateMouseEvent fehlgeschlagen".into()))?;
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, SELF_MARK);
    CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, 1);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    Ok(())
}

// ---- Fokus ----------------------------------------------------------------------------------

fn frontmost_app() -> Option<Target> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    // -1 steht für eine App ohne Prozess-ID.
    let pid = u32::try_from(app.processIdentifier()).ok()?;
    let bundle = app
        .bundleIdentifier()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let name = app
        .localizedName()
        .map(|s| s.to_string())
        .unwrap_or_default();
    Some(Target {
        id: TargetId {
            handle: 0,
            pid,
            app: bundle,
        },
        name,
    })
}

// ---- Event-Tap ------------------------------------------------------------------------------

/// Nutzdaten hinter dem `user_info`-Zeiger des Taps. Sie leben, bis der Tap-Thread
/// den Tap invalidiert hat. Der Callback läuft nur auf diesem Thread.
struct TapState {
    tx: Sender<HookEvent>,
    /// Gedrückte Modifier. `FlagsChanged` meldet nur den neuen Zustand.
    modifiers_down: RefCell<HashSet<u32>>,
}

struct EventTap {
    run_loop: RunLoopHandle,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

/// `CFRunLoop` ist in den Bindings nicht `Send`.
struct RunLoopHandle(CFRetained<CFRunLoop>);
// SAFETY: Das Handle wird vom anderen Thread nur für `CFRunLoopStop` und
// `CFRunLoopWakeUp` benutzt. Beide sind laut Apple von jedem Thread aus erlaubt.
unsafe impl Send for RunLoopHandle {}

fn mask_of(types: &[CGEventType]) -> u64 {
    types.iter().fold(0u64, |mask, t| mask | (1u64 << t.0))
}

// Geräteabhängige Modifier-Bits (IOLLEvent.h). Sie unterscheiden links und rechts.
const NX_LEFT_CONTROL: u64 = 0x0000_0001;
const NX_LEFT_SHIFT: u64 = 0x0000_0002;
const NX_RIGHT_SHIFT: u64 = 0x0000_0004;
const NX_LEFT_COMMAND: u64 = 0x0000_0008;
const NX_RIGHT_COMMAND: u64 = 0x0000_0010;
const NX_LEFT_OPTION: u64 = 0x0000_0020;
const NX_RIGHT_OPTION: u64 = 0x0000_0040;
const NX_RIGHT_CONTROL: u64 = 0x0000_2000;

/// Flag-Bit, das bei diesem Modifier „gedrückt“ bedeutet. `None`: kein Modifier.
fn modifier_mask(keycode: u32) -> Option<u64> {
    Some(match keycode {
        0x38 => NX_LEFT_SHIFT,
        0x3C => NX_RIGHT_SHIFT,
        0x3B => NX_LEFT_CONTROL,
        0x3E => NX_RIGHT_CONTROL,
        0x3A => NX_LEFT_OPTION,
        0x3D => NX_RIGHT_OPTION,
        0x37 => NX_LEFT_COMMAND,
        0x36 => NX_RIGHT_COMMAND,
        KEY_CAPS_LOCK => CGEventFlags::MaskAlphaShift.0,
        0x3F => CGEventFlags::MaskSecondaryFn.0,
        _ => return None,
    })
}

/// Leitet aus einem `FlagsChanged` ab, ob der Modifier gedrückt oder losgelassen wurde.
fn modifier_event(keycode: u32, flags: u64, down: &mut HashSet<u32>) -> Option<InputEvent> {
    let mask = modifier_mask(keycode)?;
    let trigger = Trigger::Key(keycode);
    if keycode == KEY_CAPS_LOCK {
        // Das Flag ist hier der Feststell-Zustand, nicht die Taste. Jede Änderung zählt
        // als Druck und sofortiges Loslassen wird nicht gemeldet.
        return Some(InputEvent::Down(trigger));
    }
    let pressed = flags & mask != 0;
    if pressed && down.insert(keycode) {
        Some(InputEvent::Down(trigger))
    } else if !pressed && down.remove(&keycode) {
        Some(InputEvent::Up(trigger))
    } else {
        None
    }
}

fn other_button(number: i64) -> Option<MouseButton> {
    match number {
        2 => Some(MouseButton::Middle),
        3 => Some(MouseButton::X1),
        4 => Some(MouseButton::X2),
        _ => None,
    }
}

fn translate(event_type: CGEventType, event: &CGEvent, state: &TapState) -> Option<InputEvent> {
    let keycode =
        || CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode) as u32;
    let button = || {
        other_button(CGEvent::integer_value_field(
            Some(event),
            CGEventField::MouseEventButtonNumber,
        ))
    };
    let mouse = |b: MouseButton| Trigger::Mouse(b);
    match event_type {
        CGEventType::KeyDown => {
            let repeat =
                CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventAutorepeat);
            (repeat == 0).then(|| InputEvent::Down(Trigger::Key(keycode())))
        }
        CGEventType::KeyUp => Some(InputEvent::Up(Trigger::Key(keycode()))),
        CGEventType::FlagsChanged => modifier_event(
            keycode(),
            CGEvent::flags(Some(event)).0,
            &mut state.modifiers_down.borrow_mut(),
        ),
        CGEventType::LeftMouseDown => Some(InputEvent::Down(mouse(MouseButton::Left))),
        CGEventType::LeftMouseUp => Some(InputEvent::Up(mouse(MouseButton::Left))),
        CGEventType::RightMouseDown => Some(InputEvent::Down(mouse(MouseButton::Right))),
        CGEventType::RightMouseUp => Some(InputEvent::Up(mouse(MouseButton::Right))),
        CGEventType::OtherMouseDown => button().map(|b| InputEvent::Down(mouse(b))),
        CGEventType::OtherMouseUp => button().map(|b| InputEvent::Up(mouse(b))),
        _ => None,
    }
}

unsafe extern "C-unwind" fn tap_callback(
    _proxy: CGEventTapProxy,
    event_type: CGEventType,
    event: NonNull<CGEvent>,
    user_info: *mut c_void,
) -> *mut CGEvent {
    // Kein Panic über die FFI-Grenze. Der Callback schickt nur in einen Kanal.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `user_info` ist der Zeiger aus `Box::into_raw` und gilt, bis der
        // Tap-Thread den Tap invalidiert hat.
        let state = unsafe { &*(user_info as *const TapState) };
        if event_type == CGEventType::TapDisabledByTimeout
            || event_type == CGEventType::TapDisabledByUserInput
        {
            // Der Tap bleibt aus. Die App stoppt und meldet den Ausfall (Spec 9.2).
            let _ = state.tx.send(HookEvent::Lost);
            return;
        }
        // SAFETY: Das Event ist für die Dauer des Callbacks gültig.
        let event = unsafe { event.as_ref() };
        let mark = CGEvent::integer_value_field(Some(event), CGEventField::EventSourceUserData);
        if mark == SELF_MARK {
            return;
        }
        if let Some(input) = translate(event_type, event, state) {
            let _ = state.tx.send(HookEvent::Input(input));
        }
    }));
    // Der Tap liest nur mit: Das Event geht unverändert weiter.
    event.as_ptr()
}

impl EventTap {
    fn start(tx: Sender<HookEvent>) -> Result<EventTap, PlatformError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = stop.clone();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<RunLoopHandle, PlatformError>>();
        let join = std::thread::Builder::new()
            .name("input-tap".into())
            .spawn(move || tap_thread(tx, stop_in_thread, ready_tx))
            .map_err(|e| PlatformError(format!("Thread-Start: {e}")))?;
        match ready_rx.recv() {
            Ok(Ok(run_loop)) => Ok(EventTap {
                run_loop,
                stop,
                join: Some(join),
            }),
            Ok(Err(error)) => {
                let _ = join.join();
                Err(error)
            }
            Err(_) => {
                let _ = join.join();
                Err(PlatformError("Tap-Thread vorzeitig beendet".into()))
            }
        }
    }
}

impl Drop for EventTap {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.run_loop.0.stop();
        self.run_loop.0.wake_up();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn tap_thread(
    tx: Sender<HookEvent>,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<RunLoopHandle, PlatformError>>,
) {
    let state = Box::into_raw(Box::new(TapState {
        tx,
        modifiers_down: RefCell::new(HashSet::new()),
    }));
    // Gibt die Nutzdaten frei. Erst aufrufen, wenn kein Callback mehr laufen kann.
    let free_state = || {
        // SAFETY: `state` stammt aus `Box::into_raw` und wird genau einmal zurückgeholt.
        drop(unsafe { Box::from_raw(state) });
    };
    let mask = mask_of(&[
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
        CGEventType::RightMouseDown,
        CGEventType::RightMouseUp,
        CGEventType::OtherMouseDown,
        CGEventType::OtherMouseUp,
    ]);
    // SAFETY: Der Callback hat die geforderte Signatur, `state` lebt länger als der Tap.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::HIDEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(tap_callback),
            state.cast(),
        )
    };
    let Some(tap) = tap else {
        free_state();
        let _ = ready.send(Err(PlatformError(
            "Event-Tap ließ sich nicht anlegen. Fehlt die Berechtigung Eingabeüberwachung?".into(),
        )));
        return;
    };
    let Some(source) = CFMachPort::new_run_loop_source(None, Some(&tap), 0) else {
        tap.invalidate();
        free_state();
        let _ = ready.send(Err(PlatformError(
            "Run-Loop-Quelle ließ sich nicht anlegen".into(),
        )));
        return;
    };
    let Some(run_loop) = CFRunLoop::current() else {
        tap.invalidate();
        free_state();
        let _ = ready.send(Err(PlatformError("Kein Run Loop".into())));
        return;
    };
    // SAFETY: statische Konstanten aus CoreFoundation.
    let (common, default) = unsafe { (kCFRunLoopCommonModes, kCFRunLoopDefaultMode) };
    run_loop.add_source(Some(&source), common);
    CGEvent::tap_enable(&tap, true);
    let _ = ready.send(Ok(RunLoopHandle(run_loop.clone())));

    // `CFRunLoopStop` vor dem ersten Lauf hätte keine Wirkung. Deshalb kurze Läufe und ein Flag.
    while !stop.load(Ordering::Acquire) {
        CFRunLoop::run_in_mode(default, 0.5, false);
    }

    CGEvent::tap_enable(&tap, false);
    run_loop.remove_source(Some(&source), common);
    tap.invalidate();
    drop(source);
    drop(tap);
    free_state();
}

// ---- Tastennamen ----------------------------------------------------------------------------

fn label(trigger: Trigger) -> String {
    match trigger {
        Trigger::Key(code) => match key_name(code) {
            Some(name) => name.to_string(),
            None => format!("Key {code}"),
        },
        Trigger::Mouse(button) => mouse_label(button).to_string(),
    }
}

/// Name nach der US-Belegung (virtuelle Tastencodes aus HIToolbox/Events.h).
fn key_name(code: u32) -> Option<&'static str> {
    Some(match code {
        0x00 => "A",
        0x01 => "S",
        0x02 => "D",
        0x03 => "F",
        0x04 => "H",
        0x05 => "G",
        0x06 => "Z",
        0x07 => "X",
        0x08 => "C",
        0x09 => "V",
        0x0B => "B",
        0x0C => "Q",
        0x0D => "W",
        0x0E => "E",
        0x0F => "R",
        0x10 => "Y",
        0x11 => "T",
        0x1F => "O",
        0x20 => "U",
        0x22 => "I",
        0x23 => "P",
        0x25 => "L",
        0x26 => "J",
        0x28 => "K",
        0x2D => "N",
        0x2E => "M",
        0x12 => "1",
        0x13 => "2",
        0x14 => "3",
        0x15 => "4",
        0x17 => "5",
        0x16 => "6",
        0x1A => "7",
        0x1C => "8",
        0x19 => "9",
        0x1D => "0",
        0x7A => "F1",
        0x78 => "F2",
        0x63 => "F3",
        0x76 => "F4",
        0x60 => "F5",
        0x61 => "F6",
        0x62 => "F7",
        0x64 => "F8",
        0x65 => "F9",
        0x6D => "F10",
        0x67 => "F11",
        0x6F => "F12",
        0x69 => "F13",
        0x6B => "F14",
        0x71 => "F15",
        0x6A => "F16",
        0x40 => "F17",
        0x4F => "F18",
        0x50 => "F19",
        0x5A => "F20",
        0x31 => "Space",
        0x30 => "Tab",
        KEY_ESC => "Esc",
        0x24 => "Return",
        0x33 => "Delete",
        0x75 => "Forward Delete",
        0x73 => "Home",
        0x77 => "End",
        0x74 => "Page Up",
        0x79 => "Page Down",
        0x7B => "Left",
        0x7C => "Right",
        0x7D => "Down",
        0x7E => "Up",
        0x37 => "Left Command",
        0x36 => "Right Command",
        0x38 => "Left Shift",
        0x3C => "Right Shift",
        0x3A => "Left Option",
        0x3D => "Right Option",
        0x3B => "Left Control",
        0x3E => "Right Control",
        KEY_CAPS_LOCK => "Caps Lock",
        0x3F => "Fn",
        0x18 => "=",
        0x1B => "-",
        0x1E => "]",
        0x21 => "[",
        0x27 => "'",
        0x29 => ";",
        0x2A => "\\",
        0x2B => ",",
        0x2C => "/",
        0x2F => ".",
        0x32 => "`",
        0x52 => "Num 0",
        0x53 => "Num 1",
        0x54 => "Num 2",
        0x55 => "Num 3",
        0x56 => "Num 4",
        0x57 => "Num 5",
        0x58 => "Num 6",
        0x59 => "Num 7",
        0x5B => "Num 8",
        0x5C => "Num 9",
        _ => return None,
    })
}
```

In `apps/desktop/src-tauri/src/platform/mod.rs` bei den Importen `use std::sync::Arc;` ergänzen (alphabetisch nach der `mpsc`-Zeile) und direkt vor dem Doc-Kommentar von `Dispatcher` (`/// Reicht Hook-Meldungen ...`) einfügen:

```rust
/// Der Adapter des laufenden Systems.
pub fn native() -> Result<Arc<dyn Platform>, PlatformError> {
    #[cfg(target_os = "macos")]
    {
        Ok(Arc::new(macos::MacPlatform::new()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(PlatformError("Dieses System wird nicht unterstützt".into()))
    }
}
```

- [ ] **Step 5: Tests laufen lassen**

Run: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked`
Expected: `test result: ok. 98 passed; 0 failed`.

- [ ] **Step 6: Clippy für beide Systeme, Commit**

Run: `pnpm rust:fmt && pnpm rust:clippy`
Expected: ohne Befund.

Run: `cargo generate-lockfile --manifest-path tools/core-check/Cargo.toml && pnpm rust:check:windows`
Expected: `Finished`, keine Warnung (der macOS-Code ist für Windows per `cfg` ausgeblendet).

```bash
git add apps/desktop/src-tauri/src/platform apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/Cargo.lock tools/core-check/Cargo.toml tools/core-check/Cargo.lock
git commit -m "feat(desktop): macOS-Adapter mit CGEvent, Event-Tap und Berechtigungen" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 4: Windows-Adapter

**Files:**
- Create: `apps/desktop/src-tauri/src/platform/windows.rs`
- Modify: `apps/desktop/src-tauri/src/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/Cargo.lock`
- Modify: `tools/core-check/Cargo.toml`, `tools/core-check/Cargo.lock`

**Interfaces:**
- Consumes: alles aus Task 1, `native()` aus Task 3.
- Produces: `platform::windows::WindowsPlatform` (`new()`, `impl Platform`), `native()` liefert unter Windows diesen Adapter.

Hintergrund für den Umsetzer:
- Dieser Code läuft auf dem Entwicklungs-Mac nicht. Beleg hier ist nur die Typprüfung über `pnpm rust:check:windows`. Die Tests im Modul laufen erst auf einem Windows-System (CI-Runner oder der Rechner des Maintainers). Ein roter Test dort ist ein echter Befund, kein Planfehler, der sich wegdiskutieren lässt.
- Das TDD-Rot lässt sich deshalb nur als Kompilierfehler der Typprüfung beobachten.
- Die Hook-Prozeduren bekommen keinen eigenen Zeiger mit. Der Empfänger liegt in einem `static SINK`. Der Zugriff in der Prozedur läuft über `try_lock`, damit sie nie wartet.
- Low-Level-Hooks brauchen eine Message Loop auf dem Thread, der sie gesetzt hat. Beendet wird sie mit `PostThreadMessageW(WM_QUIT)`.
- `HWND` ist in `windows-sys` 0.101 ein `*mut c_void`.

- [ ] **Step 1: Abhängigkeit eintragen**

In `apps/desktop/src-tauri/Cargo.toml` und in `tools/core-check/Cargo.toml` jeweils direkt vor dem macOS-Abschnitt einfügen:

```toml
[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.101", features = [
  "Win32_Foundation",
  "Win32_Media",
  "Win32_System_Threading",
  "Win32_UI_Input_KeyboardAndMouse",
  "Win32_UI_WindowsAndMessaging",
] }
```

- [ ] **Step 2: Modul einhängen und Fehlschlag prüfen**

In `apps/desktop/src-tauri/src/platform/mod.rs` direkt nach der Zeile `#[cfg(test)]` über `pub mod mock;` einfügen:

```rust
#[cfg(windows)]
pub mod windows;
```

Die Funktion `native()` ersetzen durch:

```rust
/// Der Adapter des laufenden Systems.
pub fn native() -> Result<Arc<dyn Platform>, PlatformError> {
    #[cfg(target_os = "macos")]
    {
        Ok(Arc::new(macos::MacPlatform::new()))
    }
    #[cfg(windows)]
    {
        Ok(Arc::new(windows::WindowsPlatform::new()))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Err(PlatformError("Dieses System wird nicht unterstützt".into()))
    }
}
```

Run: `cargo generate-lockfile --manifest-path tools/core-check/Cargo.toml && pnpm rust:check:windows`
Expected: Fehler `file not found for module 'windows'`.

- [ ] **Step 3: Adapter umsetzen**

`apps/desktop/src-tauri/src/platform/windows.rs` neu anlegen:

```rust
//! Windows-Adapter: Klicks über `SendInput`, Eingaben über Low-Level-Hooks mit
//! eigener Message Loop, Fokus über das Vordergrundfenster.

use super::{
    mouse_label, ClickButton, Dispatcher, HookEvent, InputEvent, InputHook, InputSink, Keymap,
    MouseButton, PermissionKind, Permissions, Platform, PlatformError, Target, TargetId, Trigger,
};
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    VK_BACK, VK_CAPITAL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MBUTTON, VK_NEXT, VK_NUMPAD0,
    VK_NUMPAD9, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE,
    VK_TAB, VK_UP, VK_XBUTTON1, VK_XBUTTON2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1, XBUTTON2,
};

/// Festwert in `dwExtraInfo` ("FABI"). Daran erkennen die Hooks die eigenen Klicks.
const EXTRA_INFO_MARK: usize = 0x4641_4249;

pub struct WindowsPlatform {
    /// Ob `timeBeginPeriod(1)` gerade aktiv ist. Jeder Aufruf braucht genau ein Gegenstück.
    precise: AtomicBool,
}

impl WindowsPlatform {
    pub fn new() -> Self {
        Self {
            precise: AtomicBool::new(false),
        }
    }
}

impl Default for WindowsPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WindowsPlatform {
    fn drop(&mut self) {
        self.precise_timing(false);
    }
}

impl Platform for WindowsPlatform {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError> {
        send_mouse(match button {
            ClickButton::Left => MOUSEEVENTF_LEFTDOWN,
            ClickButton::Right => MOUSEEVENTF_RIGHTDOWN,
        })
    }

    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError> {
        send_mouse(match button {
            ClickButton::Left => MOUSEEVENTF_LEFTUP,
            ClickButton::Right => MOUSEEVENTF_RIGHTUP,
        })
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        Ok(foreground_window())
    }

    fn permissions(&self) -> Permissions {
        Permissions::GRANTED
    }

    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Err(PlatformError(
            "Unter Windows gibt es keine Berechtigung freizugeben".into(),
        ))
    }

    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
        let (dispatcher, tx) =
            Dispatcher::spawn(sink).map_err(|e| PlatformError(format!("Thread-Start: {e}")))?;
        let hooks = HookThread::start(tx)?;
        Ok(Box::new(WindowsHook {
            _hooks: hooks,
            _dispatcher: dispatcher,
        }))
    }

    fn keymap(&self) -> Keymap {
        Keymap {
            esc: Trigger::Key(VK_ESCAPE as u32),
            label,
        }
    }

    fn is_pressed(&self, trigger: Trigger) -> Option<bool> {
        let vk = match trigger {
            Trigger::Key(code) => i32::try_from(code).ok()?,
            // Links und rechts spiegeln auch die eigenen Klicks: keine verlässliche Auskunft.
            Trigger::Mouse(MouseButton::Left | MouseButton::Right) => return None,
            Trigger::Mouse(MouseButton::Middle) => i32::from(VK_MBUTTON),
            Trigger::Mouse(MouseButton::X1) => i32::from(VK_XBUTTON1),
            Trigger::Mouse(MouseButton::X2) => i32::from(VK_XBUTTON2),
        };
        // SAFETY: Abfrage ohne Zeiger. Das höchste Bit steht für „gerade gedrückt“.
        Some(unsafe { GetAsyncKeyState(vk) } < 0)
    }

    fn precise_timing(&self, on: bool) {
        if self.precise.swap(on, Ordering::SeqCst) == on {
            return;
        }
        // SAFETY: Aufrufe ohne Zeiger, jeder Beginn hat genau ein Ende.
        unsafe {
            if on {
                timeBeginPeriod(1);
            } else {
                timeEndPeriod(1);
            }
        }
    }
}

/// Reihenfolge der Felder ist die Reihenfolge beim Drop: erst die Hooks (geben den
/// Sender frei), dann der Dispatcher (wartet auf das Ende seines Threads).
struct WindowsHook {
    _hooks: HookThread,
    _dispatcher: Dispatcher,
}

impl InputHook for WindowsHook {}

// ---- Klicks ---------------------------------------------------------------------------------

fn send_mouse(flags: MOUSE_EVENT_FLAGS) -> Result<(), PlatformError> {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: EXTRA_INFO_MARK,
            },
        },
    };
    // SAFETY: `input` ist ein gültiger INPUT, die Größe stimmt.
    let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
    if sent == 1 {
        return Ok(());
    }
    // Windows sagt nicht, ob ein Fenster mit höheren Rechten den Klick abgelehnt hat (UIPI).
    // SAFETY: keine Vorbedingungen.
    let code = unsafe { GetLastError() };
    Err(PlatformError(format!(
        "SendInput wurde blockiert (Fehler {code}). Möglicherweise läuft das Ziel als Administrator."
    )))
}

// ---- Hooks ----------------------------------------------------------------------------------

/// Empfänger für die Hook-Prozeduren. Sie bekommen keinen eigenen Zeiger mit, deshalb
/// ein Static. Belegt heißt: Es läuft schon ein Hook.
static SINK: Mutex<Option<Sender<HookEvent>>> = Mutex::new(None);

fn set_sink(value: Option<Sender<HookEvent>>) {
    *SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = value;
}

fn emit(event: InputEvent) {
    // `try_lock`: Die Hook-Prozedur darf nie warten. Windows entfernt einen Hook, der zu
    // langsam antwortet, ohne Meldung. Ein verlorenes Event ist das kleinere Übel.
    if let Ok(guard) = SINK.try_lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(HookEvent::Input(event));
        }
    }
}

fn key_event(message: u32, vk: u32) -> Option<InputEvent> {
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => Some(InputEvent::Down(Trigger::Key(vk))),
        WM_KEYUP | WM_SYSKEYUP => Some(InputEvent::Up(Trigger::Key(vk))),
        _ => None,
    }
}

fn mouse_event(message: u32, mouse_data: u32) -> Option<InputEvent> {
    let xbutton = || match ((mouse_data >> 16) & 0xFFFF) as u16 {
        XBUTTON1 => Some(MouseButton::X1),
        XBUTTON2 => Some(MouseButton::X2),
        _ => None,
    };
    let down = |b: MouseButton| InputEvent::Down(Trigger::Mouse(b));
    let up = |b: MouseButton| InputEvent::Up(Trigger::Mouse(b));
    match message {
        WM_LBUTTONDOWN => Some(down(MouseButton::Left)),
        WM_LBUTTONUP => Some(up(MouseButton::Left)),
        WM_RBUTTONDOWN => Some(down(MouseButton::Right)),
        WM_RBUTTONUP => Some(up(MouseButton::Right)),
        WM_MBUTTONDOWN => Some(down(MouseButton::Middle)),
        WM_MBUTTONUP => Some(up(MouseButton::Middle)),
        WM_XBUTTONDOWN => xbutton().map(down),
        WM_XBUTTONUP => xbutton().map(up),
        _ => None,
    }
}

fn handle_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) {
    if code != HC_ACTION as i32 || lparam == 0 {
        return;
    }
    // SAFETY: Bei HC_ACTION zeigt `lparam` auf eine KBDLLHOOKSTRUCT.
    let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
    if info.flags & LLKHF_INJECTED != 0 || info.dwExtraInfo == EXTRA_INFO_MARK {
        return;
    }
    if let Some(event) = key_event(wparam as u32, info.vkCode) {
        emit(event);
    }
}

fn handle_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) {
    if code != HC_ACTION as i32 || lparam == 0 {
        return;
    }
    // SAFETY: Bei HC_ACTION zeigt `lparam` auf eine MSLLHOOKSTRUCT.
    let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
    if info.flags & LLMHF_INJECTED != 0 || info.dwExtraInfo == EXTRA_INFO_MARK {
        return;
    }
    if let Some(event) = mouse_event(wparam as u32, info.mouseData) {
        emit(event);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Kein Panic über die FFI-Grenze.
    let _ = catch_unwind(AssertUnwindSafe(|| handle_keyboard(code, wparam, lparam)));
    // SAFETY: Die Argumente gehen unverändert weiter. Das erste wird ignoriert.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let _ = catch_unwind(AssertUnwindSafe(|| handle_mouse(code, wparam, lparam)));
    // SAFETY: Die Argumente gehen unverändert weiter. Das erste wird ignoriert.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

struct HookThread {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl HookThread {
    fn start(tx: Sender<HookEvent>) -> Result<HookThread, PlatformError> {
        {
            let mut sink = SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if sink.is_some() {
                return Err(PlatformError("Es läuft bereits ein Eingabe-Hook".into()));
            }
            *sink = Some(tx);
        }
        let (ready_tx, ready_rx) = channel::<Result<u32, PlatformError>>();
        let spawned = std::thread::Builder::new()
            .name("input-hooks".into())
            .spawn(move || hook_thread(ready_tx));
        let join = match spawned {
            Ok(join) => join,
            Err(e) => {
                set_sink(None);
                return Err(PlatformError(format!("Thread-Start: {e}")));
            }
        };
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(HookThread {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(error)) => {
                let _ = join.join();
                set_sink(None);
                Err(error)
            }
            Err(_) => {
                let _ = join.join();
                set_sink(None);
                Err(PlatformError("Hook-Thread vorzeitig beendet".into()))
            }
        }
    }
}

impl Drop for HookThread {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            // SAFETY: Aufruf ohne Zeiger.
            let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
            // Ohne zugestellte Nachricht würde das Warten nie enden.
            if posted != 0 {
                let _ = join.join();
            }
        }
        set_sink(None);
    }
}

fn hook_thread(ready: Sender<Result<u32, PlatformError>>) {
    // SAFETY: MSG besteht nur aus Zahlen und Zeigern, alles null ist ein gültiger Wert.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // Legt die Message Queue an, bevor jemand die Thread-ID für WM_QUIT benutzt.
    // SAFETY: `msg` ist gültig, PM_NOREMOVE entnimmt nichts.
    unsafe { PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE) };

    // Low-Level-Hooks gelten systemweit (Thread-ID 0) und laufen im eigenen Prozess.
    // SAFETY: Die Prozedur hat die geforderte Signatur und lebt so lange wie das Programm.
    let keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), null_mut(), 0) };
    if keyboard.is_null() {
        // SAFETY: keine Vorbedingungen.
        let code = unsafe { GetLastError() };
        let _ = ready.send(Err(PlatformError(format!(
            "Tastatur-Hook ließ sich nicht setzen (Fehler {code})"
        ))));
        return;
    }
    // SAFETY: wie oben.
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), null_mut(), 0) };
    if mouse.is_null() {
        // SAFETY: `keyboard` ist ein gültiger Hook dieses Threads.
        let code = unsafe {
            let code = GetLastError();
            UnhookWindowsHookEx(keyboard);
            code
        };
        let _ = ready.send(Err(PlatformError(format!(
            "Maus-Hook ließ sich nicht setzen (Fehler {code})"
        ))));
        return;
    }
    // SAFETY: keine Vorbedingungen.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    // Ohne diese Schleife ruft Windows die Hooks nie auf. 0 heißt WM_QUIT, -1 Fehler.
    loop {
        // SAFETY: `msg` ist gültig.
        let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
    }
    // SAFETY: Beide Hooks gehören diesem Thread.
    unsafe {
        UnhookWindowsHookEx(keyboard);
        UnhookWindowsHookEx(mouse);
    }
}

// ---- Fokus ----------------------------------------------------------------------------------

fn window_title(hwnd: HWND) -> String {
    // SAFETY: Ein ungültiges Fenster ergibt 0.
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; length as usize + 1];
    // SAFETY: Der Puffer fasst `length` Zeichen und das Endezeichen.
    let copied = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..copied as usize])
}

fn foreground_window() -> Option<Target> {
    // SAFETY: keine Vorbedingungen. Null heißt: kein Vordergrundfenster.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    // SAFETY: `pid` ist ein gültiger Zeiger.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if thread == 0 {
        return None;
    }
    Some(Target {
        id: TargetId {
            handle: hwnd as usize as u64,
            pid,
            app: String::new(),
        },
        name: window_title(hwnd),
    })
}

// ---- Tastennamen ----------------------------------------------------------------------------

fn label(trigger: Trigger) -> String {
    match trigger {
        Trigger::Key(code) => key_name(code),
        Trigger::Mouse(button) => mouse_label(button).to_string(),
    }
}

fn key_name(vk: u32) -> String {
    let fixed = match u16::try_from(vk).unwrap_or(0) {
        VK_SPACE => "Space",
        VK_TAB => "Tab",
        VK_ESCAPE => "Esc",
        VK_RETURN => "Enter",
        VK_BACK => "Backspace",
        VK_DELETE => "Delete",
        VK_INSERT => "Insert",
        VK_HOME => "Home",
        VK_END => "End",
        VK_PRIOR => "Page Up",
        VK_NEXT => "Page Down",
        VK_CAPITAL => "Caps Lock",
        VK_LSHIFT => "Left Shift",
        VK_RSHIFT => "Right Shift",
        VK_LCONTROL => "Left Ctrl",
        VK_RCONTROL => "Right Ctrl",
        VK_LMENU => "Left Alt",
        VK_RMENU => "Right Alt",
        VK_LWIN => "Left Win",
        VK_RWIN => "Right Win",
        VK_LEFT => "Left",
        VK_UP => "Up",
        VK_RIGHT => "Right",
        VK_DOWN => "Down",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    let (f1, f24) = (u32::from(VK_F1), u32::from(VK_F24));
    let (num0, num9) = (u32::from(VK_NUMPAD0), u32::from(VK_NUMPAD9));
    match vk {
        // Ziffern und Buchstaben haben als Tastencode ihr ASCII-Zeichen.
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        v if (f1..=f24).contains(&v) => format!("F{}", v - f1 + 1),
        v if (num0..=num9).contains(&v) => format!("Num {}", v - num0),
        v => format!("Key {v}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_cover_letters_function_keys_and_fallback() {
        assert_eq!(key_name(0x46), "F");
        assert_eq!(key_name(0x37), "7");
        assert_eq!(key_name(u32::from(VK_ESCAPE)), "Esc");
        assert_eq!(key_name(u32::from(VK_F1) + 5), "F6");
        assert_eq!(key_name(u32::from(VK_NUMPAD0) + 3), "Num 3");
        assert_eq!(key_name(0xE8), "Key 232");
        assert_eq!(label(Trigger::Mouse(MouseButton::X1)), "Mouse 4");
    }

    #[test]
    fn keyboard_messages_map_to_down_and_up() {
        let f = Trigger::Key(0x46);
        assert_eq!(key_event(WM_KEYDOWN, 0x46), Some(InputEvent::Down(f)));
        assert_eq!(key_event(WM_SYSKEYDOWN, 0x46), Some(InputEvent::Down(f)));
        assert_eq!(key_event(WM_KEYUP, 0x46), Some(InputEvent::Up(f)));
        assert_eq!(key_event(WM_SYSKEYUP, 0x46), Some(InputEvent::Up(f)));
        assert_eq!(key_event(WM_USER, 0x46), None);
    }

    #[test]
    fn mouse_messages_map_including_extra_buttons() {
        let x1 = u32::from(XBUTTON1) << 16;
        let x2 = u32::from(XBUTTON2) << 16;
        assert_eq!(
            mouse_event(WM_LBUTTONDOWN, 0),
            Some(InputEvent::Down(Trigger::Mouse(MouseButton::Left)))
        );
        assert_eq!(
            mouse_event(WM_RBUTTONUP, 0),
            Some(InputEvent::Up(Trigger::Mouse(MouseButton::Right)))
        );
        assert_eq!(
            mouse_event(WM_XBUTTONDOWN, x1),
            Some(InputEvent::Down(Trigger::Mouse(MouseButton::X1)))
        );
        assert_eq!(
            mouse_event(WM_XBUTTONUP, x2),
            Some(InputEvent::Up(Trigger::Mouse(MouseButton::X2)))
        );
        assert_eq!(mouse_event(WM_XBUTTONDOWN, 0), None);
        assert_eq!(mouse_event(WM_USER, 0), None);
    }

    #[test]
    fn hook_starts_once_and_stops_cleanly() {
        let platform = WindowsPlatform::new();
        let hook = platform.start_input_hook(Box::new(|_| {})).unwrap();
        assert!(platform.start_input_hook(Box::new(|_| {})).is_err());
        drop(hook);
        let again = platform.start_input_hook(Box::new(|_| {})).unwrap();
        drop(again);
    }

    #[test]
    fn foreground_and_timing_do_not_fail() {
        let platform = WindowsPlatform::new();
        assert!(platform.foreground().is_ok());
        assert_eq!(platform.permissions(), Permissions::GRANTED);
        platform.precise_timing(true);
        platform.precise_timing(true);
        platform.precise_timing(false);
    }
}
```

- [ ] **Step 4: Typprüfung und macOS-Tests**

Run: `pnpm rust:check:windows`
Expected: `Finished`, keine Warnung.

Run: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml && pnpm rust:fmt && pnpm rust:clippy`
Expected: `test result: ok. 98 passed; 0 failed` (unverändert, die Windows-Tests sind auf dem Mac ausgeblendet), Clippy ohne Befund. Der Lauf ohne `--locked` ergänzt `Cargo.lock` um `windows-sys` für das Tauri-Crate, falls nötig.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/platform apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/Cargo.lock tools/core-check/Cargo.toml tools/core-check/Cargo.lock
git commit -m "feat(desktop): Windows-Adapter mit SendInput und Low-Level-Hooks" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 5: Controller

**Files:**
- Create: `apps/desktop/src-tauri/src/controller.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Modify: `tools/core-check/src/lib.rs`

**Interfaces:**
- Consumes: `Platform` mit allen Methoden aus Task 1, `EngineHandle::spawn`, `Command`, `EngineEvent::Stopped`, `Machine::{new, apply, update_config, snapshot, config, holds}`, `Input`, `Effect`, `config::{load, save}`.
- Produces (Grundlage für die IPC-Kommandos in Etappe 4):
  - `pub const TICK_INTERVAL: Duration` (250 ms)
  - `pub enum Notice { State(Snapshot), Capture(CaptureResult), Error(ErrorCode) }`
  - `pub type Listener = Box<dyn Fn(Notice) + Send + Sync>`
  - `Controller::start(platform: Arc<dyn Platform>, clock: Arc<dyn Clock>, config_path: PathBuf, listener: Listener, interval: Duration) -> std::io::Result<Controller>`
  - `Controller::snapshot(&self) -> Snapshot`
  - `Controller::input(&self, input: Input)`
  - `Controller::update_config(&self, patch: &ConfigPatch) -> Result<Snapshot, ErrorCode>`
  - `Controller::check_now(&self)`
  - `Controller::open_permission_settings(&self, kind: PermissionKind) -> Result<(), ErrorCode>`

Regeln, die der Code einhält und die ein Reviewer prüfen soll:
- Reihenfolge der Sperren: erst `watch`, dann `machine`, dann `engine`. Kein Thread nimmt sie in anderer Reihenfolge.
- Ein Hook endet nie, während die Sperre des Automaten gehalten wird. Sein Dispatcher-Thread kann genau auf diese Sperre warten.
- Der `Listener` läuft unter der Sperre des Automaten, damit Meldungen in der Reihenfolge der Zustandsänderungen ankommen. Er darf den `Controller` nicht aufrufen.
- Der Abgleich des Tastenstands greift nur, wenn der Automat den Hotkey für gedrückt hält. Ein über die Oberfläche gestarteter Lauf bleibt davon unberührt.

- [ ] **Step 1: Fehlschlagende Tests schreiben**

`apps/desktop/src-tauri/src/controller.rs` neu anlegen, zunächst nur mit den Tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Hotkey};
    use crate::platform::mock::MockPlatform;
    use crate::platform::{SystemClock, Target, TargetId, Trigger};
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

    #[test]
    fn missed_key_up_is_reconciled_against_the_system_key_state() {
        let f = fixture();
        f.platform.emit(down(F));
        // Keine Auskunft und „gedrückt“ ändern nichts.
        f.controller.check_now();
        f.platform.set_pressed(Some(true));
        f.controller.check_now();
        assert_eq!(f.controller.snapshot().phase, Phase::Running);

        f.platform.set_pressed(Some(false));
        f.controller.check_now();
        let snapshot = f.controller.snapshot();
        assert_eq!(snapshot.phase, Phase::Idle);
        assert_eq!(snapshot.last_stop, Some(StopReason::Hotkey));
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
```

In `apps/desktop/src-tauri/src/lib.rs` nach `pub mod config;` die Zeile `pub mod controller;` einfügen. In `tools/core-check/src/lib.rs` nach dem Eintrag für `config` einfügen:

```rust
#[path = "../../../apps/desktop/src-tauri/src/controller.rs"]
pub mod controller;
```

- [ ] **Step 2: Tests laufen lassen und Fehlschlag prüfen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked controller`
Expected: Kompilierfehler, darunter `cannot find type 'Controller'`, `cannot find type 'Notice'`.

- [ ] **Step 3: Controller umsetzen**

In `apps/desktop/src-tauri/src/controller.rs` vor dem Testmodul einfügen:

```rust
//! Verdrahtung der Teile: Eingabe-Hook, Zustandsautomat, Engine und die
//! regelmäßigen Systemabfragen (Berechtigungen, Vordergrundfenster, Tastenstand).

use crate::config::{self, ConfigPatch, Mode};
use crate::engine::{Command, EngineEvent, EngineHandle, StopReason};
use crate::error::ErrorCode;
use crate::platform::{
    Clock, HookEvent, InputEvent, InputHook, InputSink, PermissionKind, Permissions, Platform,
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
}

struct Shared {
    me: Weak<Shared>,
    platform: Arc<dyn Platform>,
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
                HookEvent::Input(input) => shared.dispatch(Input::Physical(input)),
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
            if let Ok(Some(target)) = self.platform.foreground() {
                let is_self = target.id.pid == self.own_pid;
                self.dispatch(Input::Foreground { target, is_self });
            }
        }

        // Abgleich für ein Loslassen, das dem Hook entgangen ist: Der Automat hält den
        // Hotkey für gedrückt, das System nicht.
        if snapshot.phase == Phase::Running && snapshot.config.mode == Mode::Hold && hotkey_held {
            if let Some(hotkey) = snapshot.config.hotkey {
                if self.platform.is_pressed(hotkey.trigger) == Some(false) {
                    self.dispatch(Input::Physical(InputEvent::Up(hotkey.trigger)));
                }
            }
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
            machine: Mutex::new(machine),
            engine: Mutex::new(None),
            watch: Mutex::new(Watch {
                hook: None,
                permissions: None,
                hook_down: false,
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
```

- [ ] **Step 4: Tests laufen lassen, fünfmal**

Run: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml && for i in 1 2 3 4 5; do cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked || break; done`
Expected: fünfmal `test result: ok. 111 passed; 0 failed`. Einige Tests laufen in Echtzeit. Ein einzelner Fehlschlag ist ein Befund zur Stabilität und wird untersucht, nicht wiederholt, bis er verschwindet.

- [ ] **Step 5: Clippy für beide Systeme, Gesamtprüfung, Commit**

Run: `pnpm rust:check:windows && pnpm check`
Expected: beide grün.

```bash
git add apps/desktop/src-tauri/src/controller.rs apps/desktop/src-tauri/src/lib.rs tools/core-check/src/lib.rs
git commit -m "feat(desktop): Controller verbindet Hook, Automat, Engine und Systemabfragen" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 6: Handprobe, Tests auf echten Systemen, Doku

**Files:**
- Create: `apps/desktop/src-tauri/examples/smoke.rs`
- Modify: `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md`
- Modify: `CLAUDE.md`
- Modify: `README.md`

**Interfaces:**
- Consumes: `platform::native()`, `Platform`, `HookEvent`.
- Produces: `cargo run --manifest-path apps/desktop/src-tauri/Cargo.toml --example smoke -- info | listen [Sekunden] | click [Anzahl]`.

- [ ] **Step 1: Handprobe anlegen**

`apps/desktop/src-tauri/examples/smoke.rs`:

```rust
//! Handprobe für den Plattformadapter des laufenden Systems.
//!
//!   cargo run --example smoke -- info          Berechtigungen und Vordergrundfenster, ändert nichts
//!   cargo run --example smoke -- listen 10     zeigt 10 Sekunden lang Tasten und Maustasten
//!   cargo run --example smoke -- click 20      nach 3 Sekunden 20 Linksklicks mit 10 CPS
//!
//! `listen` und `click` brauchen unter macOS die Berechtigungen des Terminals und können
//! die Systemabfrage dazu auslösen. `click` klickt wirklich, an der Stelle des Mauszeigers.

use fabi_clicker_lib::platform::{self, ClickButton, HookEvent, InputEvent, Platform};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |default: u64| args.get(1).and_then(|v| v.parse().ok()).unwrap_or(default);
    let platform = match platform::native() {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("Kein Adapter: {}", error.0);
            std::process::exit(1);
        }
    };
    match args.first().map(String::as_str) {
        Some("info") => info(platform.as_ref()),
        Some("listen") => listen(platform.as_ref(), number(10)),
        Some("click") => click(platform.as_ref(), number(20)),
        _ => eprintln!("Aufruf: smoke info | listen [Sekunden] | click [Anzahl]"),
    }
}

fn info(platform: &dyn Platform) {
    println!("Berechtigungen: {:?}", platform.permissions());
    match platform.foreground() {
        Ok(Some(target)) => println!(
            "Vordergrund: {:?} (pid {}, app {:?}, handle {})",
            target.name, target.id.pid, target.id.app, target.id.handle
        ),
        Ok(None) => println!("Vordergrund: keiner"),
        Err(error) => println!("Vordergrund: Fehler {}", error.0),
    }
    let keymap = platform.keymap();
    println!("Esc: {:?} = {}", keymap.esc, (keymap.label)(keymap.esc));
    println!("Eigene pid: {}", std::process::id());
}

fn listen(platform: &dyn Platform, seconds: u64) {
    let keymap = platform.keymap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let hook = platform.start_input_hook(Box::new(move |event| {
        seen.fetch_add(1, Ordering::SeqCst);
        match event {
            HookEvent::Input(InputEvent::Down(t)) => println!("down {:?} {}", t, (keymap.label)(t)),
            HookEvent::Input(InputEvent::Up(t)) => println!("up   {:?} {}", t, (keymap.label)(t)),
            HookEvent::Lost => println!("Hook vom System abgeschaltet"),
        }
    }));
    let hook = match hook {
        Ok(hook) => hook,
        Err(error) => {
            eprintln!("Hook-Start fehlgeschlagen: {}", error.0);
            std::process::exit(1);
        }
    };
    println!("Hook läuft, {seconds} Sekunden.");
    std::thread::sleep(Duration::from_secs(seconds));
    drop(hook);
    println!("Hook beendet, {} Meldungen.", count.load(Ordering::SeqCst));
}

fn click(platform: &dyn Platform, clicks: u64) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    // Der Hook läuft mit, um zu zeigen, dass die eigenen Klicks dort nicht ankommen.
    let hook = platform.start_input_hook(Box::new(move |event| {
        if matches!(event, HookEvent::Input(_)) {
            seen.fetch_add(1, Ordering::SeqCst);
        }
    }));
    if let Err(error) = &hook {
        println!("Ohne Hook-Gegenprobe: {}", error.0);
    }
    println!("In 3 Sekunden {clicks} Linksklicks mit 10 CPS. Maus und Tastatur nicht anfassen.");
    std::thread::sleep(Duration::from_secs(3));
    count.store(0, Ordering::SeqCst);
    platform.precise_timing(true);
    let start = Instant::now();
    let mut failed = 0;
    for k in 0..clicks {
        let due = start + Duration::from_millis(100 * k);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        if platform.mouse_down(ClickButton::Left).is_err() {
            failed += 1;
        }
        std::thread::sleep(Duration::from_millis(25));
        if platform.mouse_up(ClickButton::Left).is_err() {
            failed += 1;
        }
    }
    let elapsed = start.elapsed();
    platform.precise_timing(false);
    std::thread::sleep(Duration::from_millis(300));
    println!("{clicks} Klicks in {elapsed:?}, fehlgeschlagene Aufrufe: {failed}");
    println!(
        "Eigene Klicks im Hook angekommen: {} (erwartet 0)",
        count.load(Ordering::SeqCst)
    );
    drop(hook);
}
```

- [ ] **Step 2: Bauen und die lesende Probe ausführen**

Run: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml && pnpm rust:clippy && cargo run --manifest-path apps/desktop/src-tauri/Cargo.toml --example smoke -- info`
Expected: Clippy ohne Befund. Ausgabe mit vier Zeilen: `Berechtigungen: ...`, `Vordergrund: "<App>" (pid ..., app "<Bundle-ID>", handle 0)`, `Esc: Key(53) = Esc`, `Eigene pid: ...`.

- [ ] **Step 3: macOS-Probe mit dem Maintainer**

Diese Schritte klicken wirklich oder zeigen Tastendrücke an. Nur ausführen, wenn der Maintainer dabei ist. Ergebnis je Zeile mit PASS oder FAIL notieren.

| Nr. | Schritt | Erwartet |
|---|---|---|
| M1 | `smoke listen 10`, dabei F, linke Umschalttaste, rechte Umschalttaste, mittlere Maustaste, Seitentasten der Maus drücken | je Taste genau ein `down` und ein `up`, Namen `F`, `Left Shift`, `Right Shift`, `Mouse Middle`, `Mouse 4`, `Mouse 5` |
| M2 | `smoke listen 5`, eine Taste 2 Sekunden halten | genau ein `down`, kein Wiederholen |
| M3 | `smoke click 20` über einem Klickzähler (zum Beispiel dem CPS-Tester einer Website) | 20 Klicks gezählt, Dauer etwa 1,9 s, `Eigene Klicks im Hook angekommen: 0` |
| M4 | Dem Terminal die Eingabeüberwachung entziehen, `smoke info` und `smoke listen 3` | `input_monitoring: false`, Hook-Start schlägt mit verständlicher Meldung fehl, kein Absturz |
| M5 | Berechtigung wieder erteilen, Terminal neu starten, `smoke info` | beide Berechtigungen `true` |

Zeigt M3 einen Wert größer 0, bleibt die Markierung der eigenen Klicks nicht erhalten. Dann ist das ein Blocker für diesen Plan: stoppen und dem Maintainer den Befund vorlegen, statt einen Zeitfenster-Filter ohne Absprache einzubauen.

- [ ] **Step 4: Windows-Probe durch den Maintainer**

Voraussetzung: Rust und die MSVC-Build-Tools auf dem Windows-11-Rechner, oder ein Build aus CI. Ohne eines von beiden bleibt dieser Schritt offen und wird im README als ungeprüft geführt.

| Nr. | Schritt | Erwartet |
|---|---|---|
| W1 | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml` | alle Tests grün, auch die fünf im Modul `platform::windows` |
| W2 | `smoke info` | Titel des Vordergrundfensters, `Esc: Key(27) = Esc` |
| W3 | `smoke listen 10`, dabei F, linke Strg-Taste, mittlere Maustaste, XButton1, XButton2 | je ein `down` und `up`, Namen `F`, `Left Ctrl`, `Mouse Middle`, `Mouse 4`, `Mouse 5`. Gehaltene Taste wiederholt `down` (das filtert der Automat) |
| W4 | `smoke click 20` über einem Klickzähler | 20 Klicks, Dauer etwa 1,9 s, `Eigene Klicks im Hook angekommen: 0` |
| W5 | `smoke click 20` mit einem als Administrator gestarteten Fenster im Vordergrund | Klicks kommen nicht an. Notieren, ob `fehlgeschlagene Aufrufe` größer 0 ist |
| W6 | `smoke click 200`, Terminal dabei von einem anderen Fenster verdeckt | Dauer notieren (Soll etwa 19,9 s). Abweichung über 2 % ist ein Befund zur Timer-Auflösung |
| W7 | `smoke listen 60`, währenddessen normal weiterarbeiten | Hook meldet bis zum Ende Eingaben (kein stiller Ausfall) |

- [ ] **Step 5: Spec, CLAUDE.md und README nachziehen**

In der Spec, Abschnitt 9, den Codeblock des Traits `Platform` durch den Stand aus Task 1 ersetzen und den Absatz darunter so fassen:

```text
`InputSink` ist eine Funktion, die `HookEvent::Input` (physische Eingaben, schon ohne injizierte Events) und `HookEvent::Lost` bekommt. `start_input_hook` liefert ein `Box<dyn InputHook>`, das Hook und Threads beim Drop beendet. `keymap` liefert den Code von Esc und die Tastennamen, `is_pressed` den Tastenstand laut System (für den Abgleich nach einem verpassten Loslassen), `precise_timing` schaltet unter Windows die höhere Timer-Auflösung. Hinter dem Trait verbindet `controller.rs` Hook, Automat und Engine und fragt alle 250 ms Berechtigungen, Hook, Vordergrundfenster und Tastenstand ab.
```

In 9.1 den Satz zur Timer-Auflösung ersetzen durch: „Höhere Timer-Auflösung über `timeBeginPeriod(1)`, nur während Running. Unter Windows 11 nicht garantiert, wenn das Fenster verdeckt ist. Ein entfernter Hook lässt sich unter Windows nicht erkennen.“ In 9.2 den Satz zur Prüffunktion ersetzen durch: „Eingabeüberwachung prüft `CGPreflightListenEventAccess`.“ und beim abgeschalteten Tap ergänzen: „Die nächste Abfrage startet den Tap neu, die Engine bleibt gestoppt.“

In `CLAUDE.md` im Verzeichnisbaum unter `src/` die Zeile `controller.rs           # Verdrahtung Hook, Automat, Engine` ergänzen und auf oberster Ebene `tools/core-check/         # Typprüfung des Kerns für Windows`. Im Abschnitt „Offene Punkte“ die Ergebnisse aus Step 3 und Step 4 eintragen, nicht gelaufene Zeilen ausdrücklich als ungeprüft.

In `README.md` einen Abschnitt „Plattformcode prüfen“ ergänzen: die drei `smoke`-Aufrufe, `pnpm rust:check:windows` samt `rustup target add x86_64-pc-windows-msvc`, und den Hinweis, dass der Windows-Adapter bis zum Test auf Windows 11 nur typgeprüft ist.

- [ ] **Step 6: Gesamtprüfung und Commit**

Run: `pnpm check && pnpm rust:check:windows`
Expected: beide grün, 111 Rust-Tests.

```bash
git add apps/desktop/src-tauri/examples/smoke.rs docs/superpowers/specs/2026-12-16-fabi-clicker-design.md CLAUDE.md README.md
git commit -m "docs: Handprobe für die Adapter, Spec und README nachgezogen" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```
