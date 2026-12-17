# fabi.ac Clicker, Teil 3: Oberfläche, IPC, Keybind-Aufnahme und Einstellungen (Etappe 4) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Die Desktop-App ist bedienbar: Das Fenster zeigt den Zustand aus Rust, ändert Einstellungen über geprüfte IPC-Kommandos, nimmt den Hotkey auf, wählt das Zielfenster und startet und stoppt die Engine. Einstellungen überleben den Neustart.

**Architecture:** `commands.rs` stellt neun Tauri-Kommandos bereit, die nur an den `Controller` aus Teil 2 weiterreichen, und übersetzt dessen Meldungen in die Events `state`, `capture` und `error`. `lib.rs` startet den Controller im `setup` und gibt ihn bei `RunEvent::Exit` frei. Das Frontend rendert ausschließlich den Zustand aus Rust: `bridge.ts` kapselt Tauri (mit einer Mock-Bridge für die Vorschau im Browser), `view.ts` leitet als reine Funktionen ab, was angezeigt wird, `useClicker.ts` hält Zustand und Entwürfe der Slider, die Komponenten sind dünn.

**Tech Stack:** Tauri 2.13, Rust stable, React 19, TypeScript 6.0 strict, Vite 8, Tailwind 4, Vitest 5. Keine neuen Abhängigkeiten.

**Spec:** `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md` (dazu `CLAUDE.md`), hier Abschnitte 4, 7, 8, 10, 11 und 11.1.

Dieser Plan deckt Etappe 4 aus Abschnitt 16 der Spec ab. Der gesamte Code wurde vorab in einem Wegwerf-Worktree gebaut: `pnpm check` grün mit 112 Rust-Tests und 48 Frontend-Tests im Desktop-Paket, `pnpm rust:check:windows` ohne Befund, `tauri build --no-bundle` grün. Die App lief real auf macOS (zeigt dort „Nicht unterstützt“, Schriften und IPC funktionieren). Unter Windows lief nichts. Die Oberfläche hat ein Sonnet-Subagent gebaut, die Screenshots aller Zustände wurden angesehen.

## Global Constraints

- Arbeitsverzeichnis ist das Repo-Wurzelverzeichnis. Vor jedem `cargo`-Befehl: `export PATH="$HOME/.cargo/bin:$PATH"`.
- Arbeit auf dem Branch `feat/ui`, abgezweigt von `main`.
- Kein Push, kein Anlegen eines GitHub-Repos, kein Tag, kein Aktivieren von GitHub Pages. Dafür braucht es jeweils eine eigene Freigabe des Maintainers.
- Rust ist die einzige Autorität. Die Oberfläche prüft keine Grenzen selbst, alle Grenzwerte kommen aus `state.limits`.
- Genau neun Kommandos: `get_state`, `update_config`, `start_capture`, `cancel_capture`, `start`, `stop`, `select_target`, `check_permissions`, `open_permission_settings`. Jedes steht in `build.rs` und in `capabilities/default.json`. Keine Tauri-Plugins.
- CSP bleibt `default-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost`. Schriften werden deshalb nie als `data:` eingebettet (`?no-inline` in `style.css`).
- Kein `any` in TypeScript, kein `unwrap()` und kein `expect()` in produktivem Rust.
- Pflichttexte: Slider-Marke „safe to use auf fabi.ac“ und „safe to use on fabi.ac“. Hinweis über 14 CPS: „Autoclicker sind bis 14 CPS ausdrücklich erlaubt.“ und „Autoclickers are explicitly allowed up to 14 CPS.“
- Die Tauri-App im Dev- oder Release-Modus nur kurz zum Ansehen starten und danach beenden. Sie legt beim ersten Ändern eines Werts `settings.json` im App-Config-Ordner des Nutzers an.
- Keine absoluten lokalen Pfade und keine Secrets in committeten Dateien. Texte ohne Em-Dash (U+2014).
- Commits enden mit der Zeile `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

Abweichungen von der Spec, die dieser Plan bewusst festlegt:

- Der Zustand trägt zusätzlich das Feld `platform` (`windows`, `macos`, `other`). Auf Systemen ohne Adapter startet die App mit `UnsupportedPlatform` und zeigt „Dieses System wird noch nicht unterstützt.“
- Fehler aus `start` und aus der Aufnahme kommen als Event `error` beziehungsweise `capture`, nicht als Fehler des Kommandos. Die Kommandos liefern immer den Zustand nach der Eingabe.
- Die Tastendauer (`hold_ms`) hat kein Bedienelement. Abschnitt 11 der Spec führt sie nicht auf, der Wert bleibt beim Default 25 ms und ist über `settings.json` änderbar.
- Tests der Oberfläche prüfen reine Funktionen (`view.ts`, Guards, Texte). DOM-Tests gibt es nicht, weil sie neue Abhängigkeiten bräuchten. Das Verhalten der Slider gegen eintreffende Events wird von Hand geprüft (Task 6).
- Bekannt und offen: Auf dem Entwicklungs-Mac (macOS 27) ist die Innenfläche des Fensters 392 statt 420 px hoch, weil die Titelleiste mitzählt und Tauri innen und außen dieselbe Größe meldet. Der dichteste Zustand (fehlende Berechtigung bei über 14 CPS) tritt nur unter macOS auf und wird dort abgeschnitten. Das gehört zur zurückgestellten macOS-Etappe. Unter Windows ist die Innenfläche in Task 6 zu messen.

## Review Focus

1. Die Typen in `bridge.ts` weichen von dem ab, was Rust sendet (Feld umbenannt, neue Variante). Erwartet: Ein Test wird rot. Tests in Task 2 (`bridge_sample_file_matches_the_rust_types`) und Task 3 (`bridge.test.ts`, exakte Schlüsselmenge).
2. Die Zielauswahl bleibt offen, weil nie ein fremdes Fenster nach vorn kommt. Erwartet: Ende ohne Ergebnis nach 30 Sekunden. Test in Task 1 (`target_selection_ends_without_result_after_thirty_seconds`).
3. Die App startet auf einem System ohne Adapter. Erwartet: Fenster öffnet sich, Zustand blockiert, Start wirkungslos, kein Absturz. Test in Task 1 (`a_system_without_adapter_starts_blocked`).
4. Ein `state`-Event trifft ein, während der Nutzer den CPS-Slider zieht. Erwartet: Der Slider springt nicht, der Fokus bleibt. Kein automatischer Test, Handprobe H3 in Task 6.
5. Ein Text ist in einer Sprache länger als der Platz (340 px). Erwartet: nichts wird abgeschnitten, kein Scrollbalken. Kein automatischer Test, Screenshots in Task 5 Step 6.

---

### Task 1: Platzhalter-Adapter und Ende der Zielauswahl

**Files:**
- Modify: `apps/desktop/src-tauri/src/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/controller.rs`

**Interfaces:**
- Consumes: `Platform`, `Controller`, `Clock` aus Teil 1 und 2.
- Produces: `platform::UnsupportedPlatform` (Einheitsstruct, `impl Platform`), `controller::SELECT_TIMEOUT: Duration` (30 s).

- [ ] **Step 1: Branch anlegen, fehlschlagende Tests schreiben**

```bash
git switch -c feat/ui
```

Diesen Patch speichern und mit `git apply` anwenden (fügt in `controller.rs` eine stellbare Uhr und zwei Tests ein):

```diff
--- a/apps/desktop/src-tauri/src/controller.rs
+++ b/apps/desktop/src-tauri/src/controller.rs
@@ -523,6 +523,67 @@
         assert_eq!(snapshot.target_name.as_deref(), Some("Game"));
     }
 
+    struct ManualClock(Mutex<Duration>);
+
+    impl Clock for ManualClock {
+        fn now(&self) -> Duration {
+            *self.0.lock().unwrap()
+        }
+    }
+
+    #[test]
+    fn target_selection_ends_without_result_after_thirty_seconds() {
+        let clock = Arc::new(ManualClock(Mutex::new(Duration::from_secs(100))));
+        let path = temp_path();
+        let controller = Controller::start(
+            MockPlatform::new(),
+            clock.clone(),
+            path.clone(),
+            Box::new(|_| {}),
+            NEVER,
+        )
+        .unwrap();
+        controller.input(Input::SelectTarget);
+        controller.check_now();
+        *clock.0.lock().unwrap() = Duration::from_secs(129);
+        controller.check_now();
+        assert!(controller.snapshot().selecting_target);
+        *clock.0.lock().unwrap() = Duration::from_secs(130);
+        controller.check_now();
+        let snapshot = controller.snapshot();
+        assert!(!snapshot.selecting_target);
+        assert_eq!(snapshot.target_name, None);
+
+        // Eine neue Auswahl bekommt wieder die volle Zeit.
+        controller.input(Input::SelectTarget);
+        controller.check_now();
+        *clock.0.lock().unwrap() = Duration::from_secs(150);
+        controller.check_now();
+        assert!(controller.snapshot().selecting_target);
+        drop(controller);
+        let _ = std::fs::remove_file(path);
+    }
+
+    #[test]
+    fn a_system_without_adapter_starts_blocked() {
+        let path = temp_path();
+        let controller = Controller::start(
+            Arc::new(crate::platform::UnsupportedPlatform),
+            Arc::new(SystemClock::new()),
+            path.clone(),
+            Box::new(|_| {}),
+            NEVER,
+        )
+        .unwrap();
+        let snapshot = controller.snapshot();
+        assert_eq!(snapshot.phase, Phase::Blocked);
+        assert_eq!(snapshot.block, Some(BlockReason::Hook));
+        controller.input(Input::Start);
+        assert_eq!(controller.snapshot().phase, Phase::Blocked);
+        drop(controller);
+        let _ = std::fs::remove_file(path);
+    }
+
     #[test]
     fn missed_key_up_is_reconciled_against_the_system_key_state() {
         let f = fixture();
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked controller`
Expected: Kompilierfehler `cannot find struct, variant or union type 'UnsupportedPlatform'` (oder gleichbedeutend).

- [ ] **Step 3: Umsetzen**

Diese beiden Patches anwenden:

```diff
--- a/apps/desktop/src-tauri/src/platform/mod.rs
+++ b/apps/desktop/src-tauri/src/platform/mod.rs
@@ -157,6 +157,58 @@
     /// Höhere Timer-Auflösung, nur während die Engine klickt. Ohne Wirkung auf
     /// Systemen, die sie nicht brauchen.
     fn precise_timing(&self, _on: bool) {}
+}
+
+/// Platzhalter für Systeme ohne Adapter. Die App startet damit, bleibt aber blockiert,
+/// weil sich kein Eingabe-Hook starten lässt.
+pub struct UnsupportedPlatform;
+
+impl Platform for UnsupportedPlatform {
+    fn mouse_down(&self, _button: ClickButton) -> Result<(), PlatformError> {
+        Err(PlatformError(
+            "Dieses System wird noch nicht unterstützt".into(),
+        ))
+    }
+
+    fn mouse_up(&self, _button: ClickButton) -> Result<(), PlatformError> {
+        Err(PlatformError(
+            "Dieses System wird noch nicht unterstützt".into(),
+        ))
+    }
+
+    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
+        Ok(None)
+    }
+
+    fn permissions(&self) -> Permissions {
+        Permissions::GRANTED
+    }
+
+    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
+        Err(PlatformError(
+            "Dieses System wird noch nicht unterstützt".into(),
+        ))
+    }
+
+    fn start_input_hook(&self, _sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError> {
+        Err(PlatformError(
+            "Dieses System wird noch nicht unterstützt".into(),
+        ))
+    }
+
+    fn keymap(&self) -> Keymap {
+        Keymap {
+            esc: Trigger::Key(0),
+            label: unsupported_label,
+        }
+    }
+}
+
+fn unsupported_label(trigger: Trigger) -> String {
+    match trigger {
+        Trigger::Key(code) => format!("Key {code}"),
+        Trigger::Mouse(button) => mouse_label(button).to_string(),
+    }
 }
 
 /// Der Adapter des laufenden Systems. macOS folgt in einem späteren Schritt.
```

```diff
--- a/apps/desktop/src-tauri/src/controller.rs
+++ b/apps/desktop/src-tauri/src/controller.rs
@@ -18,6 +18,9 @@
 /// Abstand der Systemabfragen im Betrieb.
 pub const TICK_INTERVAL: Duration = Duration::from_millis(250);
 
+/// Nach dieser Zeit endet die Auswahl des Zielfensters ohne Ergebnis.
+pub const SELECT_TIMEOUT: Duration = Duration::from_secs(30);
+
 /// Meldung an die Oberfläche.
 #[derive(Debug, Clone, PartialEq)]
 pub enum Notice {
@@ -46,11 +49,14 @@
     hook_down: bool,
     /// Die letzte Abfrage sah den gehaltenen Hotkey als nicht gedrückt.
     release_seen: bool,
+    /// Zeitpunkt, an dem eine Abfrage die Zielauswahl zum ersten Mal sah.
+    selecting_since: Option<Duration>,
 }
 
 struct Shared {
     me: Weak<Shared>,
     platform: Arc<dyn Platform>,
+    clock: Arc<dyn Clock>,
     machine: Mutex<Machine>,
     engine: Mutex<Option<EngineHandle>>,
     watch: Mutex<Watch>,
@@ -173,10 +179,17 @@
         };
 
         if snapshot.selecting_target {
-            if let Ok(Some(target)) = self.platform.foreground() {
+            let now = self.clock.now();
+            let since = *watch.selecting_since.get_or_insert(now);
+            if now.saturating_sub(since) >= SELECT_TIMEOUT {
+                watch.selecting_since = None;
+                self.dispatch(Input::CancelSelect);
+            } else if let Ok(Some(target)) = self.platform.foreground() {
                 let is_self = target.id.pid == self.own_pid;
                 self.dispatch(Input::Foreground { target, is_self });
             }
+        } else {
+            watch.selecting_since = None;
         }
 
         // Abgleich für ein Loslassen, das dem Hook entgangen ist: Der Automat hält den
@@ -229,6 +242,7 @@
         let shared = Arc::new_cyclic(|me| Shared {
             me: me.clone(),
             platform: platform.clone(),
+            clock: clock.clone(),
             machine: Mutex::new(machine),
             engine: Mutex::new(None),
             watch: Mutex::new(Watch {
@@ -236,6 +250,7 @@
                 permissions: None,
                 hook_down: false,
                 release_seen: false,
+                selecting_since: None,
             }),
             hook_lost: AtomicBool::new(false),
             config_path,
```

- [ ] **Step 4: Tests, Clippy, Commit**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked && pnpm rust:fmt && pnpm rust:clippy && pnpm rust:check:windows`
Expected: `test result: ok. 110 passed; 0 failed`, alles ohne Befund.

```bash
git add apps/desktop/src-tauri/src/controller.rs apps/desktop/src-tauri/src/platform/mod.rs
git commit -m "feat(desktop): Platzhalter-Adapter und Ende der Zielauswahl nach 30 Sekunden" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: IPC-Kommandos und Tauri-Einstieg

**Files:**
- Create: `apps/desktop/src-tauri/src/commands.rs`
- Create: `apps/desktop/src/bridge.sample.json` (vom Test geschrieben)
- Modify: `apps/desktop/src-tauri/src/lib.rs`, `apps/desktop/src-tauri/build.rs`, `apps/desktop/src-tauri/capabilities/default.json`, `.gitignore`

**Interfaces:**
- Consumes: `Controller::{start, snapshot, input, update_config, check_now, open_permission_settings}`, `Notice`, `TICK_INTERVAL`, `UnsupportedPlatform`, `platform::native()`.
- Produces:
  - Kommandos (Namen wie oben). Alle außer `open_permission_settings` liefern `AppState`, Fehler ist `IpcError { code, context }`. `update_config` nimmt `{ patch }`, `open_permission_settings` nimmt `{ kind }`.
  - Events `state` (`AppState`), `capture` (`CaptureResult`), `error` (`IpcError`).
  - `AppState` = alle Felder von `Snapshot` plus `platform`.
  - `apps/desktop/src/bridge.sample.json`: verbindliches Beispiel für das JSON-Format, Grundlage der Frontend-Typen.

- [ ] **Step 1: Fehlschlagenden Test schreiben**

`apps/desktop/src-tauri/src/commands.rs` anlegen, zunächst nur mit dem Testmodul:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Hotkey};
    use crate::platform::{mouse_label, Keymap, Permissions, Trigger};
    use crate::state::{CaptureResult, Machine};
    use std::path::PathBuf;

    fn label(trigger: Trigger) -> String {
        match trigger {
            Trigger::Key(code) => format!("Key {code}"),
            Trigger::Mouse(button) => mouse_label(button).to_string(),
        }
    }

    /// Beispiel für alles, was über die Bridge geht. Das Frontend prüft seine Typen
    /// gegen genau diese Datei.
    fn sample() -> serde_json::Value {
        let hotkey = Hotkey {
            trigger: Trigger::Key(70),
            label: "F".into(),
        };
        let config = Config {
            hotkey: Some(hotkey.clone()),
            ..Config::default()
        };
        let keymap = Keymap {
            esc: Trigger::Key(27),
            label,
        };
        let mut machine = Machine::new(config, keymap, Permissions::GRANTED, false);
        machine.apply(Input::Start);
        machine.apply(Input::Stop);
        let mut state = serde_json::to_value(AppState::new(machine.snapshot())).unwrap();
        // Das System hängt vom Rechner ab, auf dem der Test läuft.
        state["platform"] = "windows".into();
        serde_json::json!({
            "state": state,
            "captures": [
                CaptureResult::Captured(Hotkey {
                    trigger: Trigger::Mouse(crate::platform::MouseButton::X1),
                    label: "Mouse 4".into(),
                }),
                CaptureResult::Cancelled,
                CaptureResult::Rejected(ErrorCode::HotkeyNotAllowed),
            ],
            "error": IpcError::from(ErrorCode::NoTarget),
        })
    }

    #[test]
    fn bridge_sample_file_matches_the_rust_types() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/bridge.sample.json");
        let expected = serde_json::to_string_pretty(&sample()).unwrap() + "\n";
        if std::env::var_os("UPDATE_BRIDGE_SAMPLE").is_some() {
            std::fs::write(&path, &expected).unwrap();
        }
        let actual = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            actual.replace("\r\n", "\n"),
            expected,
            "bridge.sample.json ist veraltet. Neu schreiben mit UPDATE_BRIDGE_SAMPLE=1 cargo test bridge_sample"
        );
    }

    #[test]
    fn commands_fail_cleanly_without_a_controller() {
        let ipc = Ipc::default();
        let error = ipc.controller().err().unwrap();
        assert_eq!(error.code, ErrorCode::PlatformError);
        ipc.shutdown();
    }
}
```

In `apps/desktop/src-tauri/src/lib.rs` als erste Zeile `pub mod commands;` einfügen.

- [ ] **Step 2: Fehlschlag prüfen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked commands`
Expected: Kompilierfehler, darunter `cannot find type 'Ipc'`, `cannot find struct 'AppState'`.

- [ ] **Step 3: Kommandos, Einstieg, Build-Skript und Capabilities umsetzen**

In `apps/desktop/src-tauri/src/commands.rs` vor dem Testmodul einfügen:

```rust
//! IPC zwischen Fenster und Rust. Die Kommandos prüfen nichts selbst: Sie reichen an
//! den `Controller` weiter und liefern den Zustand zurück. Rust bleibt die einzige
//! Autorität, die Oberfläche rendert nur.

use crate::config::ConfigPatch;
use crate::controller::{Controller, Notice};
use crate::error::ErrorCode;
use crate::platform::PermissionKind;
use crate::state::{Input, Snapshot};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

pub const EVENT_STATE: &str = "state";
pub const EVENT_CAPTURE: &str = "capture";
pub const EVENT_ERROR: &str = "error";

/// Zustand für die Oberfläche: der Schnappschuss des Automaten plus das System.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppState {
    #[serde(flatten)]
    pub snapshot: Snapshot,
    pub platform: &'static str,
}

impl AppState {
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            platform: platform_name(),
        }
    }
}

pub fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IpcError {
    pub code: ErrorCode,
    pub context: Option<String>,
}

impl From<ErrorCode> for IpcError {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            context: None,
        }
    }
}

/// Hält den `Controller` bis zum Beenden der App. `shutdown` gibt ihn frei: Das stoppt
/// die Engine, löst eine gedrückte Maustaste und beendet Hook und Threads.
#[derive(Default)]
pub struct Ipc {
    controller: Mutex<Option<Arc<Controller>>>,
}

impl Ipc {
    pub fn set(&self, controller: Controller) {
        *self.lock() = Some(Arc::new(controller));
    }

    pub fn shutdown(&self) {
        let controller = self.lock().take();
        drop(controller);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Arc<Controller>>> {
        self.controller
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Der laufende Controller. Fehlt er, ist die App beim Start gescheitert oder
    /// schon am Beenden.
    pub fn controller(&self) -> Result<Arc<Controller>, IpcError> {
        self.lock().clone().ok_or(IpcError {
            code: ErrorCode::PlatformError,
            context: Some("Die App ist nicht bereit".into()),
        })
    }
}

/// Übersetzt Meldungen des Controllers in Events für das Fenster.
pub fn forward(app: &AppHandle, notice: Notice) {
    let _ = match notice {
        Notice::State(snapshot) => app.emit(EVENT_STATE, AppState::new(snapshot)),
        Notice::Capture(result) => app.emit(EVENT_CAPTURE, result),
        Notice::Error(code) => app.emit(EVENT_ERROR, IpcError::from(code)),
    };
}

fn after(ipc: &Ipc, input: Input) -> Result<AppState, IpcError> {
    let controller = ipc.controller()?;
    controller.input(input);
    Ok(AppState::new(controller.snapshot()))
}

#[tauri::command]
pub fn get_state(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    Ok(AppState::new(ipc.controller()?.snapshot()))
}

#[tauri::command]
pub fn update_config(ipc: State<'_, Ipc>, patch: ConfigPatch) -> Result<AppState, IpcError> {
    let snapshot = ipc.controller()?.update_config(&patch)?;
    Ok(AppState::new(snapshot))
}

#[tauri::command]
pub fn start_capture(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    after(&ipc, Input::StartCapture)
}

#[tauri::command]
pub fn cancel_capture(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    after(&ipc, Input::CancelCapture)
}

#[tauri::command]
pub fn start(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    after(&ipc, Input::Start)
}

#[tauri::command]
pub fn stop(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    after(&ipc, Input::Stop)
}

/// Startet die Auswahl des Zielfensters. Ein zweiter Aufruf bricht sie ab.
#[tauri::command]
pub fn select_target(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    after(&ipc, Input::SelectTarget)
}

#[tauri::command]
pub fn check_permissions(ipc: State<'_, Ipc>) -> Result<AppState, IpcError> {
    let controller = ipc.controller()?;
    controller.check_now();
    Ok(AppState::new(controller.snapshot()))
}

#[tauri::command]
pub fn open_permission_settings(ipc: State<'_, Ipc>, kind: PermissionKind) -> Result<(), IpcError> {
    if cfg!(windows) {
        return Err(ErrorCode::NotSupported.into());
    }
    Ok(ipc.controller()?.open_permission_settings(kind)?)
}
```

Diese Dateien vollständig ersetzen:

`apps/desktop/src-tauri/src/lib.rs`:

```rust
pub mod commands;
pub mod config;
pub mod controller;
pub mod engine;
pub mod error;
pub mod platform;
pub mod state;

use commands::Ipc;
use controller::{Controller, TICK_INTERVAL};
use platform::{Platform, SystemClock, UnsupportedPlatform};
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

const SETTINGS_FILE: &str = "settings.json";

fn start_controller(app: &tauri::App) -> Result<Controller, Box<dyn std::error::Error>> {
    let path = app.path().app_config_dir()?.join(SETTINGS_FILE);
    let platform: Arc<dyn Platform> =
        platform::native().unwrap_or_else(|_| Arc::new(UnsupportedPlatform));
    let handle = app.handle().clone();
    let controller = Controller::start(
        platform,
        Arc::new(SystemClock::new()),
        path,
        Box::new(move |notice| commands::forward(&handle, notice)),
        TICK_INTERVAL,
    )?;
    Ok(controller)
}

pub fn run() {
    let app = tauri::Builder::default()
        .manage(Ipc::default())
        .setup(|app| {
            let controller = start_controller(app)?;
            app.state::<Ipc>().set(controller);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Kehrt das Fenster in den Vordergrund zurück, gelten Berechtigungen sofort neu.
            if let WindowEvent::Focused(true) = event {
                if let Ok(controller) = window.state::<Ipc>().controller() {
                    controller.check_now();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::update_config,
            commands::start_capture,
            commands::cancel_capture,
            commands::start,
            commands::stop,
            commands::select_target,
            commands::check_permissions,
            commands::open_permission_settings,
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|handle, event| {
            // Vor dem Ende: Engine stoppen, Maustaste lösen, Hook und Threads beenden.
            if let RunEvent::Exit = event {
                handle.state::<Ipc>().shutdown();
            }
        }),
        Err(error) => {
            eprintln!("fabi.ac Clicker konnte nicht starten: {error}");
            std::process::exit(1);
        }
    }
}
```

`apps/desktop/src-tauri/build.rs`:

```rust
fn main() {
    // Nur diese Kommandos darf das Fenster aufrufen. Jedes braucht zusätzlich einen
    // Eintrag in `capabilities/default.json`.
    let commands = tauri_build::AppManifest::new().commands(&[
        "get_state",
        "update_config",
        "start_capture",
        "cancel_capture",
        "start",
        "stop",
        "select_target",
        "check_permissions",
        "open_permission_settings",
    ]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri-build: {error:#}");
    }
}
```

`apps/desktop/src-tauri/capabilities/default.json`:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Minimal permissions for the main window",
  "windows": ["main"],
  "permissions": [
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "allow-get-state",
    "allow-update-config",
    "allow-start-capture",
    "allow-cancel-capture",
    "allow-start",
    "allow-stop",
    "allow-select-target",
    "allow-check-permissions",
    "allow-open-permission-settings"
  ]
}
```

`tauri-build` erzeugt daraus bei jedem Bau `apps/desktop/src-tauri/permissions/autogenerated/`. In `.gitignore` ergänzen:

```text
apps/desktop/src-tauri/permissions/autogenerated/
```

- [ ] **Step 4: Beispieldatei erzeugen und Tests laufen lassen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked bridge_sample`
Expected: FAIL mit `bridge.sample.json ist veraltet` (die Datei fehlt noch).

Run: `UPDATE_BRIDGE_SAMPLE=1 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked bridge_sample && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked`
Expected: `test result: ok. 112 passed; 0 failed`. Die erzeugte Datei muss diesem Inhalt entsprechen:

```json
{
  "captures": [
    {
      "Captured": {
        "label": "Mouse 4",
        "trigger": {
          "Mouse": "X1"
        }
      }
    },
    "Cancelled",
    {
      "Rejected": "HotkeyNotAllowed"
    }
  ],
  "error": {
    "code": "NoTarget",
    "context": null
  },
  "state": {
    "block": null,
    "config": {
      "click_button": "Left",
      "cps": 14.0,
      "focus_check_enabled": false,
      "hold_ms": 25,
      "hotkey": {
        "label": "F",
        "trigger": {
          "Key": 70
        }
      },
      "language": "System",
      "mode": "Hold",
      "randomizer_enabled": false,
      "randomizer_strength": 0.1
    },
    "last_stop": "User",
    "limits": {
      "cps_max": 22.0,
      "cps_min": 1.0,
      "cps_step": 0.1,
      "hold_ms_max": 100,
      "hold_ms_min": 1,
      "randomizer_max": 0.25,
      "rule_cps_limit": 14.0
    },
    "over_rule_limit": false,
    "permissions": {
      "accessibility": true,
      "input_monitoring": true
    },
    "phase": "Idle",
    "platform": "windows",
    "selecting_target": false,
    "settings_error": false,
    "target_name": null
  }
}
```

- [ ] **Step 5: Clippy, Commit**

Run: `pnpm rust:fmt && pnpm rust:clippy && pnpm rust:check:windows`
Expected: ohne Befund.

```bash
git add apps/desktop/src-tauri/src/commands.rs apps/desktop/src-tauri/src/lib.rs apps/desktop/src-tauri/build.rs apps/desktop/src-tauri/capabilities/default.json apps/desktop/src/bridge.sample.json .gitignore
git commit -m "feat(desktop): IPC-Kommandos, Events und Tauri-Einstieg" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: Bridge mit Typen, Guards und Mock

**Files:**
- Create: `apps/desktop/src/bridge.ts`, `apps/desktop/src/mock.ts`, `apps/desktop/src/bridge.test.ts`

**Interfaces:**
- Consumes: `bridge.sample.json` aus Task 2, `@tauri-apps/api`.
- Produces: Typen `AppState`, `Config`, `ConfigPatch`, `Limits`, `Permissions`, `Trigger`, `Hotkey`, `CaptureResult`, `IpcError`, `ErrorCode`, `Phase`, `BlockReason`, `StopReason`, `PermissionKind`, `Platform`. Guards `isAppState`, `isCaptureResult`, `isIpcError`. Funktionen für die neun Kommandos, `subscribe(handlers)`, `toIpcError(raw)`. Ohne Tauri (`window.__TAURI_INTERNALS__` fehlt) übernimmt die Mock-Bridge: `?mock=idle|running|blocked-permission|blocked-hook|capturing|over-limit|stopped-focus|selecting|settings-error`, dazu `&lang=de|en`, `&cps=`, `&platform=`.

- [ ] **Step 1: Fehlschlagenden Test schreiben**

`apps/desktop/src/bridge.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import sample from "./bridge.sample.json";
import { isAppState, isCaptureResult, isIpcError, toIpcError, IpcFailure } from "./bridge";
import { MOCK_NAMES, mockState } from "./mock";

/** Tiefe Kopie, damit ein Test das Beispiel verändern kann. */
function copy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function omit(value: object, key: string): Record<string, unknown> {
  return Object.fromEntries(Object.entries(value).filter(([name]) => name !== key));
}

describe("bridge.sample.json", () => {
  it("der Zustand erfüllt isAppState", () => {
    expect(isAppState(sample.state)).toBe(true);
  });

  it("alle Aufnahme-Ergebnisse erfüllen isCaptureResult", () => {
    expect(sample.captures.length).toBeGreaterThan(0);
    for (const capture of sample.captures) {
      expect(isCaptureResult(capture)).toBe(true);
    }
  });

  it("der Fehler erfüllt isIpcError", () => {
    expect(isIpcError(sample.error)).toBe(true);
  });
});

describe("exakte Schlüsselmenge", () => {
  const nested = ["config", "limits", "permissions"] as const;

  it("ein zusätzlicher Schlüssel auf oberster Ebene ist rot", () => {
    const state: Record<string, unknown> = copy(sample.state);
    state["extra"] = 1;
    expect(isAppState(state)).toBe(false);
  });

  it("ein fehlender Schlüssel auf oberster Ebene ist rot", () => {
    for (const key of Object.keys(sample.state)) {
      expect(isAppState(omit(sample.state, key)), `ohne ${key}`).toBe(false);
    }
  });

  it("zusätzliche und fehlende Schlüssel in config, limits, permissions sind rot", () => {
    for (const name of nested) {
      const withExtra = copy(sample.state);
      Object.assign(withExtra[name], { extra: 1 });
      expect(isAppState(withExtra), `extra in ${name}`).toBe(false);

      for (const key of Object.keys(sample.state[name])) {
        const without = { ...copy(sample.state), [name]: omit(sample.state[name], key) };
        expect(isAppState(without), `${name} ohne ${key}`).toBe(false);
      }
    }
  });

  it("Hotkey: zusätzlicher oder fehlender Schlüssel ist rot", () => {
    const extra = copy(sample.state);
    Object.assign(extra.config.hotkey, { extra: 1 });
    expect(isAppState(extra)).toBe(false);
    const state = copy(sample.state);
    const missing = { ...state, config: { ...state.config, hotkey: omit(state.config.hotkey, "label") } };
    expect(isAppState(missing)).toBe(false);
  });

  it("ein Hotkey ohne Belegung (null) ist gültig", () => {
    const state = copy(sample.state);
    expect(isAppState({ ...state, config: { ...state.config, hotkey: null } })).toBe(true);
  });

  it("unbekannte Enum-Werte sind rot", () => {
    expect(isAppState({ ...copy(sample.state), phase: "Paused" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), platform: "linux" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), last_stop: "Crash" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), block: "Other" })).toBe(false);
  });

  it("Capture: zusätzliche Schlüssel und unbekannte Werte sind rot", () => {
    expect(isCaptureResult("Captured")).toBe(false);
    expect(isCaptureResult({ Rejected: "Nope" })).toBe(false);
    expect(isCaptureResult({ Rejected: "NoTarget", extra: 1 })).toBe(false);
    expect(isCaptureResult({ Captured: { label: "F", trigger: { Key: 70 }, extra: 1 } })).toBe(false);
    expect(isCaptureResult({ Captured: { label: "F", trigger: { Mouse: "X3" } } })).toBe(false);
  });

  it("IpcError: Schlüsselmenge und Code werden geprüft", () => {
    expect(isIpcError({ code: "NoTarget" })).toBe(false);
    expect(isIpcError({ code: "NoTarget", context: null, extra: 1 })).toBe(false);
    expect(isIpcError({ code: "Other", context: null })).toBe(false);
    expect(isIpcError({ code: "PlatformError", context: "Text" })).toBe(true);
  });
});

describe("toIpcError", () => {
  it("übernimmt gültige Fehler und macht aus allem anderen PlatformError", () => {
    expect(toIpcError({ code: "NoTarget", context: null })).toEqual({ code: "NoTarget", context: null });
    expect(toIpcError(new IpcFailure({ code: "InvalidValue", context: null }))).toEqual({
      code: "InvalidValue",
      context: null,
    });
    expect(toIpcError("kaputt").code).toBe("PlatformError");
    expect(toIpcError(new Error("x"))).toEqual({ code: "PlatformError", context: "x" });
  });
});

describe("Mock-Zustände", () => {
  it("erfüllen alle isAppState", () => {
    for (const name of MOCK_NAMES) {
      expect(isAppState(mockState(name)), name).toBe(true);
    }
  });

  it("over_rule_limit folgt dem CPS-Wert", () => {
    expect(mockState("idle").over_rule_limit).toBe(false);
    expect(mockState("over-limit").over_rule_limit).toBe(true);
    expect(mockState("idle", { cps: 14.1 }).over_rule_limit).toBe(true);
  });
});
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/desktop test`
Expected: FAIL, `./bridge` lässt sich nicht auflösen.

- [ ] **Step 3: Umsetzen**

`apps/desktop/src/bridge.ts`:

```ts
// Typisierte Brücke zu Rust. Die Typen sind von Hand gepflegt und werden in
// bridge.test.ts gegen bridge.sample.json geprüft, das der Rust-Test schreibt.

import type { LanguageSetting } from "./language";

export type Phase = "Idle" | "Capturing" | "Running" | "Blocked";
export type BlockReason = "Permission" | "Hook";
export type StopReason = "User" | "Hotkey" | "FocusLost" | "PermissionLost" | "HookFailed" | "PlatformError";
export type ErrorCode =
  | "InvalidValue"
  | "HotkeyNotAllowed"
  | "PermissionMissing"
  | "NoTarget"
  | "NotSupported"
  | "PlatformError"
  | "SettingsUnreadable";
export type Platform = "windows" | "macos" | "other";
export type Mode = "Hold" | "Toggle";
export type ClickButton = "Left" | "Right";
export type MouseButton = "Left" | "Right" | "Middle" | "X1" | "X2";
export type PermissionKind = "Accessibility" | "InputMonitoring";
export type Trigger = { Key: number } | { Mouse: MouseButton };

export interface Hotkey {
  label: string;
  trigger: Trigger;
}

export interface Config {
  click_button: ClickButton;
  cps: number;
  focus_check_enabled: boolean;
  hold_ms: number;
  hotkey: Hotkey | null;
  language: LanguageSetting;
  mode: Mode;
  randomizer_enabled: boolean;
  randomizer_strength: number;
}

export interface Limits {
  cps_max: number;
  cps_min: number;
  cps_step: number;
  hold_ms_max: number;
  hold_ms_min: number;
  randomizer_max: number;
  rule_cps_limit: number;
}

export interface Permissions {
  accessibility: boolean;
  input_monitoring: boolean;
}

export interface AppState {
  block: BlockReason | null;
  config: Config;
  last_stop: StopReason | null;
  limits: Limits;
  over_rule_limit: boolean;
  permissions: Permissions;
  phase: Phase;
  platform: Platform;
  selecting_target: boolean;
  settings_error: boolean;
  target_name: string | null;
}

export type CaptureResult = "Cancelled" | { Captured: Hotkey } | { Rejected: ErrorCode };

export interface IpcError {
  code: ErrorCode;
  context: string | null;
}

/** Teil-Update für `update_config`. Unbekannte Felder lehnt Rust ab. */
export interface ConfigPatch {
  cps?: number;
  mode?: Mode;
  click_button?: ClickButton;
  hold_ms?: number;
  randomizer_enabled?: boolean;
  randomizer_strength?: number;
  clear_hotkey?: boolean;
  focus_check_enabled?: boolean;
  language?: LanguageSetting;
}

// ---- Laufzeit-Guards: exakte Schlüsselmenge, damit Abweichungen auffallen ----

type Rec = Record<string, unknown>;

function isRec(value: unknown): value is Rec {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hasExactKeys(value: Rec, keys: readonly string[]): boolean {
  const actual = Object.keys(value);
  return actual.length === keys.length && keys.every((key) => key in value);
}

function oneOf<T extends string>(value: unknown, allowed: readonly T[]): value is T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value);
}

const num = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const bool = (value: unknown): value is boolean => typeof value === "boolean";
const nullOr = <T>(value: unknown, check: (v: unknown) => v is T): boolean => value === null || check(value);
const str = (value: unknown): value is string => typeof value === "string";

export const PHASES = ["Idle", "Capturing", "Running", "Blocked"] as const;
export const BLOCKS = ["Permission", "Hook"] as const;
export const STOP_REASONS = ["User", "Hotkey", "FocusLost", "PermissionLost", "HookFailed", "PlatformError"] as const;
export const ERROR_CODES = [
  "InvalidValue",
  "HotkeyNotAllowed",
  "PermissionMissing",
  "NoTarget",
  "NotSupported",
  "PlatformError",
  "SettingsUnreadable",
] as const;
const PLATFORMS = ["windows", "macos", "other"] as const;
const MODES = ["Hold", "Toggle"] as const;
const CLICK_BUTTONS = ["Left", "Right"] as const;
const MOUSE_BUTTONS = ["Left", "Right", "Middle", "X1", "X2"] as const;
const LANGUAGES = ["System", "De", "En"] as const;

export function isErrorCode(value: unknown): value is ErrorCode {
  return oneOf(value, ERROR_CODES);
}

function isTrigger(value: unknown): value is Trigger {
  if (!isRec(value)) return false;
  if (hasExactKeys(value, ["Key"])) return num(value["Key"]);
  if (hasExactKeys(value, ["Mouse"])) return oneOf(value["Mouse"], MOUSE_BUTTONS);
  return false;
}

export function isHotkey(value: unknown): value is Hotkey {
  return isRec(value) && hasExactKeys(value, ["label", "trigger"]) && str(value["label"]) && isTrigger(value["trigger"]);
}

function isConfig(value: unknown): value is Config {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "click_button",
      "cps",
      "focus_check_enabled",
      "hold_ms",
      "hotkey",
      "language",
      "mode",
      "randomizer_enabled",
      "randomizer_strength",
    ]) &&
    oneOf(value["click_button"], CLICK_BUTTONS) &&
    num(value["cps"]) &&
    bool(value["focus_check_enabled"]) &&
    num(value["hold_ms"]) &&
    nullOr(value["hotkey"], isHotkey) &&
    oneOf(value["language"], LANGUAGES) &&
    oneOf(value["mode"], MODES) &&
    bool(value["randomizer_enabled"]) &&
    num(value["randomizer_strength"])
  );
}

function isLimits(value: unknown): value is Limits {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "cps_max",
      "cps_min",
      "cps_step",
      "hold_ms_max",
      "hold_ms_min",
      "randomizer_max",
      "rule_cps_limit",
    ]) &&
    Object.values(value).every(num)
  );
}

function isPermissions(value: unknown): value is Permissions {
  return (
    isRec(value) &&
    hasExactKeys(value, ["accessibility", "input_monitoring"]) &&
    bool(value["accessibility"]) &&
    bool(value["input_monitoring"])
  );
}

export function isAppState(value: unknown): value is AppState {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "block",
      "config",
      "last_stop",
      "limits",
      "over_rule_limit",
      "permissions",
      "phase",
      "platform",
      "selecting_target",
      "settings_error",
      "target_name",
    ]) &&
    (value["block"] === null || oneOf(value["block"], BLOCKS)) &&
    isConfig(value["config"]) &&
    (value["last_stop"] === null || oneOf(value["last_stop"], STOP_REASONS)) &&
    isLimits(value["limits"]) &&
    bool(value["over_rule_limit"]) &&
    isPermissions(value["permissions"]) &&
    oneOf(value["phase"], PHASES) &&
    oneOf(value["platform"], PLATFORMS) &&
    bool(value["selecting_target"]) &&
    bool(value["settings_error"]) &&
    nullOr(value["target_name"], str)
  );
}

export function isCaptureResult(value: unknown): value is CaptureResult {
  if (value === "Cancelled") return true;
  if (!isRec(value)) return false;
  if (hasExactKeys(value, ["Captured"])) return isHotkey(value["Captured"]);
  if (hasExactKeys(value, ["Rejected"])) return isErrorCode(value["Rejected"]);
  return false;
}

export function isIpcError(value: unknown): value is IpcError {
  return isRec(value) && hasExactKeys(value, ["code", "context"]) && isErrorCode(value["code"]) && nullOr(value["context"], str);
}

/** Fehler eines Kommandos. Trägt den Code, aus dem die UI den Text wählt. */
export class IpcFailure extends Error {
  readonly code: ErrorCode;
  readonly context: string | null;

  constructor(error: IpcError) {
    super(error.context ?? error.code);
    this.name = "IpcFailure";
    this.code = error.code;
    this.context = error.context;
  }
}

export function toIpcError(raw: unknown): IpcError {
  if (raw instanceof IpcFailure) return { code: raw.code, context: raw.context };
  if (isIpcError(raw)) return raw;
  return { code: "PlatformError", context: raw instanceof Error ? raw.message : null };
}

// ---- Backend: Tauri oder Mock für die Browser-Vorschau ----

export interface Handlers {
  onState: (state: AppState) => void;
  onCapture: (result: CaptureResult) => void;
  onError: (error: IpcError) => void;
}

export type Unsubscribe = () => void;

export interface Backend {
  getState(): Promise<AppState>;
  updateConfig(patch: ConfigPatch): Promise<AppState>;
  startCapture(): Promise<AppState>;
  cancelCapture(): Promise<AppState>;
  start(): Promise<AppState>;
  stop(): Promise<AppState>;
  selectTarget(): Promise<AppState>;
  checkPermissions(): Promise<AppState>;
  openPermissionSettings(kind: PermissionKind): Promise<void>;
  subscribe(handlers: Handlers): Promise<Unsubscribe>;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function invokeRaw(command: string, args?: Record<string, unknown>): Promise<unknown> {
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    return await invoke<unknown>(command, args);
  } catch (raw) {
    throw new IpcFailure(toIpcError(raw));
  }
}

async function invokeState(command: string, args?: Record<string, unknown>): Promise<AppState> {
  const raw = await invokeRaw(command, args);
  if (!isAppState(raw)) {
    throw new IpcFailure({ code: "PlatformError", context: "Unerwartete Antwort von Rust" });
  }
  return raw;
}

const tauriBackend: Backend = {
  getState: () => invokeState("get_state"),
  updateConfig: (patch) => invokeState("update_config", { patch }),
  startCapture: () => invokeState("start_capture"),
  cancelCapture: () => invokeState("cancel_capture"),
  start: () => invokeState("start"),
  stop: () => invokeState("stop"),
  selectTarget: () => invokeState("select_target"),
  checkPermissions: () => invokeState("check_permissions"),
  openPermissionSettings: async (kind) => {
    await invokeRaw("open_permission_settings", { kind });
  },
  async subscribe(handlers) {
    const { listen } = await import("@tauri-apps/api/event");
    const stops = await Promise.all([
      listen<unknown>("state", (event) => {
        if (isAppState(event.payload)) handlers.onState(event.payload);
      }),
      listen<unknown>("capture", (event) => {
        if (isCaptureResult(event.payload)) handlers.onCapture(event.payload);
      }),
      listen<unknown>("error", (event) => {
        if (isIpcError(event.payload)) handlers.onError(event.payload);
      }),
    ]);
    return () => {
      for (const stop of stops) stop();
    };
  },
};

let backendPromise: Promise<Backend> | null = null;

function backend(): Promise<Backend> {
  backendPromise ??= isTauri()
    ? Promise.resolve(tauriBackend)
    : import("./mock").then((mock) => mock.createMockBackend(window.location.search));
  return backendPromise;
}

export const getState = async () => (await backend()).getState();
export const updateConfig = async (patch: ConfigPatch) => (await backend()).updateConfig(patch);
export const startCapture = async () => (await backend()).startCapture();
export const cancelCapture = async () => (await backend()).cancelCapture();
export const start = async () => (await backend()).start();
export const stop = async () => (await backend()).stop();
export const selectTarget = async () => (await backend()).selectTarget();
export const checkPermissions = async () => (await backend()).checkPermissions();
export const openPermissionSettings = async (kind: PermissionKind) => (await backend()).openPermissionSettings(kind);
export const subscribe = async (handlers: Handlers) => (await backend()).subscribe(handlers);
```

`apps/desktop/src/mock.ts`:

```ts
// Mock-Bridge für die Browser-Vorschau (kein Tauri). Zustand per URL:
// ?mock=idle|running|blocked-permission|blocked-hook|capturing|over-limit|stopped-focus|selecting|settings-error
// dazu &lang=de|en, optional &cps=<zahl> und &platform=windows|macos|other.

import {
  IpcFailure,
  type AppState,
  type Backend,
  type CaptureResult,
  type ConfigPatch,
  type ErrorCode,
  type Handlers,
  type Platform,
} from "./bridge";
import type { LanguageSetting } from "./language";

export const MOCK_NAMES = [
  "idle",
  "running",
  "blocked-permission",
  "blocked-hook",
  "capturing",
  "over-limit",
  "stopped-focus",
  "selecting",
  "settings-error",
] as const;
export type MockName = (typeof MOCK_NAMES)[number];

export function isMockName(value: string | null): value is MockName {
  return (MOCK_NAMES as readonly string[]).includes(value ?? "");
}

const LIMITS: AppState["limits"] = {
  cps_max: 22,
  cps_min: 1,
  cps_step: 0.1,
  hold_ms_max: 100,
  hold_ms_min: 1,
  randomizer_max: 0.25,
  rule_cps_limit: 14,
};

function baseState(): AppState {
  return {
    block: null,
    config: {
      click_button: "Left",
      cps: 14,
      focus_check_enabled: false,
      hold_ms: 25,
      hotkey: { label: "F", trigger: { Key: 70 } },
      language: "System",
      mode: "Hold",
      randomizer_enabled: false,
      randomizer_strength: 0.1,
    },
    last_stop: null,
    limits: LIMITS,
    over_rule_limit: false,
    permissions: { accessibility: true, input_monitoring: true },
    phase: "Idle",
    platform: "windows",
    selecting_target: false,
    settings_error: false,
    target_name: null,
  };
}

export interface MockOptions {
  language?: LanguageSetting;
  cps?: number;
  platform?: Platform;
}

/** Ausgangszustand je Vorschau-Name. Reine Funktion, damit sie testbar bleibt. */
export function mockState(name: MockName, options: MockOptions = {}): AppState {
  const state = baseState();
  switch (name) {
    case "idle":
      break;
    case "running":
      state.phase = "Running";
      state.config.randomizer_enabled = true;
      break;
    case "blocked-permission":
      state.phase = "Blocked";
      state.block = "Permission";
      state.platform = "macos";
      state.permissions = { accessibility: false, input_monitoring: false };
      break;
    case "blocked-hook":
      state.phase = "Blocked";
      state.block = "Hook";
      break;
    case "capturing":
      state.phase = "Capturing";
      break;
    case "over-limit":
      state.config.cps = 18.5;
      state.over_rule_limit = true;
      break;
    case "stopped-focus":
      state.last_stop = "FocusLost";
      state.config.focus_check_enabled = true;
      state.target_name = "Minecraft 1.8.9 - Multiplayer (3rd-party Server)";
      break;
    case "selecting":
      state.config.focus_check_enabled = true;
      state.selecting_target = true;
      break;
    case "settings-error":
      state.settings_error = true;
      break;
  }
  if (options.language) state.config.language = options.language;
  if (options.platform) state.platform = options.platform;
  if (options.cps !== undefined) state.config.cps = options.cps;
  state.over_rule_limit = state.config.cps > state.limits.rule_cps_limit;
  return state;
}

export function parseMockQuery(search: string): { name: MockName; options: MockOptions } {
  const params = new URLSearchParams(search);
  const mock = params.get("mock");
  const lang = params.get("lang");
  const platform = params.get("platform");
  const cps = Number(params.get("cps"));
  const options: MockOptions = {};
  if (lang === "de") options.language = "De";
  if (lang === "en") options.language = "En";
  if (platform === "windows" || platform === "macos" || platform === "other") options.platform = platform;
  if (params.get("cps") !== null && Number.isFinite(cps)) options.cps = cps;
  return { name: isMockName(mock) ? mock : "idle", options };
}

function fail(code: ErrorCode): never {
  throw new IpcFailure({ code, context: null });
}

function roundTo(value: number, step: number): number {
  return Number((Math.round(value / step) * step).toFixed(3));
}

class MockBackend implements Backend {
  private state: AppState;
  private readonly listeners = new Set<Handlers>();
  private targetTimer: number | undefined;
  private keyListener: ((event: KeyboardEvent) => void) | null = null;

  constructor(initial: AppState) {
    this.state = initial;
    if (initial.phase === "Capturing") this.listenForKey();
  }

  private set(next: AppState): AppState {
    this.state = { ...next, over_rule_limit: next.config.cps > next.limits.rule_cps_limit };
    for (const handlers of this.listeners) handlers.onState(this.state);
    return this.state;
  }

  private emitCapture(result: CaptureResult) {
    for (const handlers of this.listeners) handlers.onCapture(result);
  }

  private listenForKey() {
    this.stopListening();
    this.keyListener = (event) => {
      if (event.key === "Escape") {
        this.finishCapture("Cancelled");
      } else if (event.key === "Tab") {
        return;
      } else {
        const label = event.key.length === 1 ? event.key.toUpperCase() : event.key;
        this.finishCapture({ Captured: { label, trigger: { Key: event.keyCode } } });
      }
      event.preventDefault();
    };
    window.addEventListener("keydown", this.keyListener);
  }

  private stopListening() {
    if (this.keyListener) window.removeEventListener("keydown", this.keyListener);
    this.keyListener = null;
  }

  private finishCapture(result: CaptureResult) {
    this.stopListening();
    if (typeof result === "object" && "Captured" in result) {
      this.set({ ...this.state, phase: "Idle", config: { ...this.state.config, hotkey: result.Captured } });
    } else {
      this.set({ ...this.state, phase: "Idle" });
    }
    this.emitCapture(result);
  }

  async getState() {
    return this.state;
  }

  async updateConfig(patch: ConfigPatch) {
    const { limits } = this.state;
    const config = { ...this.state.config };
    if (patch.cps !== undefined) {
      const cps = roundTo(patch.cps, limits.cps_step);
      if (!Number.isFinite(cps) || cps < limits.cps_min || cps > limits.cps_max) fail("InvalidValue");
      config.cps = cps;
    }
    if (patch.randomizer_strength !== undefined) {
      const strength = patch.randomizer_strength;
      if (!Number.isFinite(strength) || strength < 0 || strength > limits.randomizer_max) fail("InvalidValue");
      config.randomizer_strength = strength;
    }
    if (patch.hold_ms !== undefined) {
      if (patch.hold_ms < limits.hold_ms_min || patch.hold_ms > limits.hold_ms_max) fail("InvalidValue");
      config.hold_ms = patch.hold_ms;
    }
    if (patch.mode !== undefined) config.mode = patch.mode;
    if (patch.click_button !== undefined) config.click_button = patch.click_button;
    if (patch.randomizer_enabled !== undefined) config.randomizer_enabled = patch.randomizer_enabled;
    if (patch.focus_check_enabled !== undefined) config.focus_check_enabled = patch.focus_check_enabled;
    if (patch.language !== undefined) config.language = patch.language;
    if (patch.clear_hotkey) config.hotkey = null;
    return this.set({ ...this.state, config });
  }

  async startCapture() {
    if (this.state.phase === "Blocked") fail("PermissionMissing");
    this.listenForKey();
    return this.set({ ...this.state, phase: "Capturing" });
  }

  async cancelCapture() {
    this.stopListening();
    const phase = this.state.phase === "Capturing" ? "Idle" : this.state.phase;
    return this.set({ ...this.state, phase });
  }

  async start() {
    const { phase, config, target_name } = this.state;
    if (phase === "Running") return this.state;
    if (phase === "Blocked") fail("PermissionMissing");
    if (phase === "Capturing") return this.state;
    if (config.focus_check_enabled && target_name === null) fail("NoTarget");
    return this.set({ ...this.state, phase: "Running", last_stop: null });
  }

  async stop() {
    if (this.state.phase !== "Running") return this.state;
    return this.set({ ...this.state, phase: "Idle", last_stop: "User" });
  }

  async selectTarget() {
    window.clearTimeout(this.targetTimer);
    if (this.state.selecting_target) {
      return this.set({ ...this.state, selecting_target: false });
    }
    this.targetTimer = window.setTimeout(() => {
      this.set({ ...this.state, selecting_target: false, target_name: "Minecraft 1.8.9" });
    }, 1800);
    return this.set({ ...this.state, selecting_target: true });
  }

  async checkPermissions() {
    const { block, platform } = this.state;
    if (block === "Permission") {
      return this.set({
        ...this.state,
        phase: "Idle",
        block: null,
        permissions: { accessibility: true, input_monitoring: true },
      });
    }
    if (block === "Hook" && platform === "windows") {
      return this.set({ ...this.state, phase: "Idle", block: null });
    }
    return this.state;
  }

  async openPermissionSettings() {
    // Im Browser gibt es keine Systemeinstellungen.
  }

  async subscribe(handlers: Handlers) {
    this.listeners.add(handlers);
    return () => {
      this.listeners.delete(handlers);
    };
  }
}

export function createMockBackend(search: string): Backend {
  const { name, options } = parseMockQuery(search);
  return new MockBackend(mockState(name, options));
}
```

- [ ] **Step 4: Tests, Typecheck, Lint, Commit**

Run: `pnpm --filter @fabi-clicker/desktop test && pnpm --filter @fabi-clicker/desktop typecheck && pnpm lint`
Expected: alle Tests in `bridge.test.ts` grün, keine Fehler.

```bash
git add apps/desktop/src/bridge.ts apps/desktop/src/mock.ts apps/desktop/src/bridge.test.ts
git commit -m "feat(desktop): typisierte Bridge mit Guards und Mock für die Vorschau" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 4: Texte und Ableitung der Anzeige

**Files:**
- Create: `apps/desktop/src/i18n/de.ts`, `en.ts`, `index.ts`, `i18n.test.ts`
- Create: `apps/desktop/src/view.ts`, `apps/desktop/src/view.test.ts`

**Interfaces:**
- Consumes: Typen aus `bridge.ts`, `pickLanguage` aus `language.ts`.
- Produces: `i18n/index.ts` liefert die Texte der gewählten Sprache. `view.ts` liefert reine Funktionen vom Zustand zur Anzeige (Status mit Farbton, Start/Stop-Zustand, Markerposition, Rundung und Klemmen der CPS, sichtbare Hinweise). Die genauen Namen stehen im Code unten, die Komponenten in Task 5 nutzen sie.

- [ ] **Step 1: Fehlschlagende Tests schreiben**

`apps/desktop/src/i18n/i18n.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { ERROR_CODES, STOP_REASONS } from "../bridge";
import { de } from "./de";
import { en } from "./en";
import { errorText, format, stopDetail, texts } from "./index";

describe("Sprachdateien", () => {
  it("haben dieselben Schlüssel", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(de).sort());
  });

  it("enthalten keinen leeren Text", () => {
    for (const [name, table] of [
      ["de", de],
      ["en", en],
    ] as const) {
      for (const [key, value] of Object.entries(table)) {
        expect(value.trim(), `${name}.${key}`).not.toBe("");
      }
    }
  });

  it("enthalten keinen Gedankenstrich und keine Ersatzumlaute", () => {
    for (const value of [...Object.values(de), ...Object.values(en)]) {
      expect(value).not.toContain("\u2014");
    }
    for (const value of Object.values(de)) {
      expect(value).not.toMatch(/fuer|ueber|koenn|waehl|zurueck|pruef|loesch|unterstuetz/i);
    }
  });

  it("haben dieselben Platzhalter", () => {
    for (const key of Object.keys(de) as (keyof typeof de)[]) {
      const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
      expect(names(en[key]), key).toEqual(names(de[key]));
    }
  });
});

describe("Pflichttexte", () => {
  it("Slider-Marke", () => {
    expect(de.safeMarker).toBe("safe to use auf fabi.ac");
    expect(en.safeMarker).toBe("safe to use on fabi.ac");
  });

  it("Regelhinweis", () => {
    expect(format(de.ruleHint, { limit: "14" })).toBe("Autoclicker sind bis 14 CPS ausdrücklich erlaubt.");
    expect(format(en.ruleHint, { limit: "14" })).toBe("Autoclickers are explicitly allowed up to 14 CPS.");
  });

  it("nicht unterstütztes System", () => {
    expect(de.blockUnsupported).toBe("Dieses System wird noch nicht unterstützt.");
  });
});

describe("Zuordnung", () => {
  it("jeder Fehlercode hat in beiden Sprachen einen Text", () => {
    for (const language of ["De", "En"] as const) {
      for (const code of ERROR_CODES) {
        expect(errorText(texts(language), code).length).toBeGreaterThan(0);
      }
    }
  });

  it("jeder Stoppgrund außer User hat einen Zusatz", () => {
    const t = texts("De");
    expect(stopDetail(t, "User")).toBeNull();
    for (const reason of STOP_REASONS.filter((r) => r !== "User")) {
      expect(stopDetail(t, reason)).toBeTruthy();
    }
  });

  it("format lässt unbekannte Platzhalter stehen", () => {
    expect(format("a {x} {y}", { x: "1" })).toBe("a 1 {y}");
  });
});
```

`apps/desktop/src/view.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { AppState } from "./bridge";
import { de } from "./i18n/de";
import { en } from "./i18n/en";
import { mockState } from "./mock";
import {
  actionView,
  formatCps,
  formatLimit,
  hints,
  isOverRuleLimit,
  markerPercent,
  missingPermissions,
  ruleHintText,
  sliderPercent,
  snapCps,
  statusView,
  stepCps,
  strengthFromPercent,
  strengthPercent,
  targetView,
} from "./view";

const limits = mockState("idle").limits;

function state(change: (s: AppState) => void): AppState {
  const s = mockState("idle");
  change(s);
  return s;
}

describe("snapCps", () => {
  it("rundet auf 0,1 und vermeidet Float-Reste", () => {
    expect(snapCps(14.04, limits)).toBe(14);
    expect(snapCps(14.06, limits)).toBe(14.1);
    expect(snapCps(0.1 + 0.2 + 10, limits)).toBe(10.3);
  });

  it("klemmt auf die Grenzen aus limits", () => {
    expect(snapCps(0, limits)).toBe(1);
    expect(snapCps(99, limits)).toBe(22);
    expect(snapCps(Number.NaN, limits)).toBe(1);
    expect(snapCps(5, { ...limits, cps_max: 8 })).toBe(5);
    expect(snapCps(9, { ...limits, cps_max: 8 })).toBe(8);
  });

  it("stepCps geht in 0,1-Schritten und bleibt in den Grenzen", () => {
    expect(stepCps(14, 1, limits)).toBe(14.1);
    expect(stepCps(14, -1, limits)).toBe(13.9);
    expect(stepCps(22, 1, limits)).toBe(22);
    expect(stepCps(1, -1, limits)).toBe(1);
  });
});

describe("formatCps und formatLimit", () => {
  it("nutzt Komma in Deutsch und Punkt in Englisch", () => {
    expect(formatCps(14, limits, "De")).toBe("14,0");
    expect(formatCps(14, limits, "En")).toBe("14.0");
    expect(formatCps(13.96, limits, "En")).toBe("14.0");
  });

  it("Grenzwert ohne überflüssige Nachkommastelle", () => {
    expect(formatLimit(14, "De")).toBe("14");
    expect(formatLimit(12.5, "De")).toBe("12,5");
    expect(formatLimit(12.5, "En")).toBe("12.5");
  });
});

describe("Slider und Markierung", () => {
  it("Markierung kommt aus rule_cps_limit", () => {
    expect(markerPercent(limits)).toBeCloseTo((13 / 21) * 100, 6);
    expect(markerPercent({ ...limits, rule_cps_limit: 11.5 })).toBeCloseTo(50, 6);
  });

  it("sliderPercent klemmt auf 0 bis 100", () => {
    expect(sliderPercent(1, limits)).toBe(0);
    expect(sliderPercent(22, limits)).toBe(100);
    expect(sliderPercent(50, limits)).toBe(100);
    expect(sliderPercent(-3, limits)).toBe(0);
  });

  it("Hinweis erst oberhalb der Regel-Grenze", () => {
    expect(isOverRuleLimit(14, limits)).toBe(false);
    expect(isOverRuleLimit(14.1, limits)).toBe(true);
    expect(hints(mockState("idle"), 14).ruleHint).toBe(false);
    expect(hints(mockState("idle"), 14.1).ruleHint).toBe(true);
  });

  it("Hinweistext enthält die Grenze aus limits", () => {
    expect(ruleHintText(de, limits, "De")).toBe("Autoclicker sind bis 14 CPS ausdrücklich erlaubt.");
    expect(ruleHintText(en, limits, "En")).toBe("Autoclickers are explicitly allowed up to 14 CPS.");
    expect(ruleHintText(en, { ...limits, rule_cps_limit: 12 }, "En")).toContain("12 CPS");
  });
});

describe("Randomizer-Stärke", () => {
  it("wandelt zwischen Anteil und Prozent und klemmt auf randomizer_max", () => {
    expect(strengthPercent(0.1, limits)).toBe(10);
    expect(strengthPercent(0.3, limits)).toBe(25);
    expect(strengthFromPercent(10, limits)).toBe(0.1);
    expect(strengthFromPercent(7, limits)).toBe(0.07);
    expect(strengthFromPercent(40, limits)).toBe(0.25);
    expect(strengthFromPercent(-5, limits)).toBe(0);
  });
});

describe("statusView", () => {
  it("bereit", () => {
    const v = statusView(mockState("idle"), de);
    expect(v).toMatchObject({ label: "Bereit", tone: "ready", detail: null });
  });

  it("aktiv", () => {
    expect(statusView(mockState("running"), de)).toMatchObject({ label: "Aktiv", tone: "active" });
  });

  it("gestoppt: Nutzer ohne Grund, Fokusverlust mit Grund", () => {
    const user = statusView(state((s) => (s.last_stop = "User")), de);
    expect(user).toMatchObject({ label: "Gestoppt", detail: null, tone: "stopped" });
    const focus = statusView(mockState("stopped-focus"), de);
    expect(focus).toMatchObject({ label: "Gestoppt", detail: "Fokus verloren", tone: "warning" });
    const hook = statusView(state((s) => (s.last_stop = "HookFailed")), en);
    expect(hook).toMatchObject({ label: "Stopped", detail: "input hook failed", tone: "error" });
  });

  it("Berechtigung fehlt und Hook-Ausfall", () => {
    expect(statusView(mockState("blocked-permission"), de)).toMatchObject({
      label: "Berechtigung fehlt",
      tone: "error",
    });
    expect(statusView(mockState("blocked-hook"), de).label).toBe("Eingabe blockiert");
    expect(statusView(mockState("blocked-hook", { platform: "other" }), de).label).toBe("Nicht unterstützt");
  });

  it("Aufnahme, Zielwahl, Einstellungsfehler", () => {
    expect(statusView(mockState("capturing"), de).tone).toBe("busy");
    expect(statusView(mockState("selecting"), de).label).toBe("Ziel wählen");
    expect(statusView(mockState("settings-error"), de).detail).toBe("Einstellungen zurückgesetzt");
  });

  it("der Schlüssel ändert sich nur mit dem Status", () => {
    const a = statusView(mockState("idle"), de).key;
    const b = statusView(mockState("idle"), en).key;
    expect(a).toBe(b);
    expect(a).not.toBe(statusView(mockState("running"), de).key);
  });
});

describe("actionView", () => {
  it("Start im Leerlauf, Stop beim Laufen", () => {
    expect(actionView(mockState("idle"))).toEqual({ kind: "toggle", running: false, disabled: false });
    expect(actionView(mockState("running"))).toEqual({ kind: "toggle", running: true, disabled: false });
  });

  it("Start gesperrt bei Aufnahme, Zielwahl und fehlendem Ziel", () => {
    expect(actionView(mockState("capturing"))).toMatchObject({ kind: "toggle", disabled: true });
    expect(actionView(mockState("selecting"))).toMatchObject({ kind: "toggle", disabled: true });
    const noTarget = state((s) => (s.config.focus_check_enabled = true));
    expect(actionView(noTarget)).toMatchObject({ kind: "toggle", disabled: true });
    const withTarget = state((s) => {
      s.config.focus_check_enabled = true;
      s.target_name = "Spiel";
    });
    expect(actionView(withTarget)).toMatchObject({ kind: "toggle", disabled: false });
  });

  it("Berechtigung: ein Button je fehlender Berechtigung", () => {
    const both = mockState("blocked-permission");
    expect(actionView(both)).toEqual({ kind: "permission", missing: ["Accessibility", "InputMonitoring"] });
    const one = state((s) => {
      s.phase = "Blocked";
      s.block = "Permission";
      s.permissions.input_monitoring = false;
    });
    expect(missingPermissions(one)).toEqual(["InputMonitoring"]);
  });

  it("Hook: unter Windows mit Wiederholen, sonst nicht unterstützt", () => {
    expect(actionView(mockState("blocked-hook"))).toEqual({ kind: "hook", unsupported: false });
    expect(actionView(mockState("blocked-hook", { platform: "macos" }))).toEqual({ kind: "hook", unsupported: true });
  });
});

describe("targetView", () => {
  it("zeigt Namen, sonst Platzhalter, und warnt nur ohne Ziel bei aktivem Check", () => {
    expect(targetView(mockState("idle"), de)).toEqual({ name: "kein Ziel gewählt", hasTarget: false, warning: null });
    const noTarget = state((s) => (s.config.focus_check_enabled = true));
    expect(targetView(noTarget, de).warning).toBe(de.targetRequired);
    expect(targetView(mockState("stopped-focus"), de).hasTarget).toBe(true);
    expect(targetView(mockState("selecting"), de).warning).toBeNull();
  });
});
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/desktop test`
Expected: FAIL, `./de`, `./en`, `./index` und `./view` lassen sich nicht auflösen.

- [ ] **Step 3: Umsetzen**

`apps/desktop/src/i18n/de.ts`:

```ts
export const de = {
  appName: "fabi.ac Clicker",

  // Status
  statusReady: "Bereit",
  statusActive: "Aktiv",
  statusStopped: "Gestoppt",
  statusCapturing: "Aufnahme läuft",
  statusPermission: "Berechtigung fehlt",
  statusHook: "Eingabe blockiert",
  statusUnsupported: "Nicht unterstützt",
  statusSelecting: "Ziel wählen",
  statusSelectingDetail: "Fenster in den Vordergrund holen",
  statusSettingsReset: "Einstellungen zurückgesetzt",

  // Stoppgründe (Zusatz zu "Gestoppt")
  stopHotkey: "per Hotkey",
  stopFocusLost: "Fokus verloren",
  stopPermissionLost: "Berechtigung entzogen",
  stopHookFailed: "Eingabe-Hook ausgefallen",
  stopPlatformError: "Systemfehler beim Klicken",

  // Blockgründe und Aktionen
  blockPermissionHint: "Der Clicker braucht Zugriff auf Eingaben.",
  blockHookHint: "Die Eingabe-Hooks sind ausgefallen.",
  blockUnsupported: "Dieses System wird noch nicht unterstützt.",
  permAccessibility: "Bedienungshilfen",
  permInputMonitoring: "Eingabeüberwachung",
  recheck: "Erneut prüfen",

  // Fehlermeldungen
  errorInvalidValue: "Dieser Wert ist nicht zulässig.",
  errorHotkeyNotAllowed: "Diese Taste ist als Hotkey nicht erlaubt.",
  errorPermissionMissing: "Die Berechtigung fehlt.",
  errorNoTarget: "Es ist kein Zielfenster gewählt.",
  errorNotSupported: "Das geht auf diesem System nicht.",
  errorPlatformError: "Systemfehler. Bitte erneut versuchen.",
  errorSettingsUnreadable: "Einstellungen unlesbar, Standardwerte aktiv.",

  // CPS
  cpsUnit: "CPS",
  cpsSlider: "Klicks pro Sekunde",
  cpsMinus: "Langsamer",
  cpsPlus: "Schneller",
  safeMarker: "safe to use auf fabi.ac",
  ruleHint: "Autoclicker sind bis {limit} CPS ausdrücklich erlaubt.",

  // Modus und Klickziel
  mode: "Modus",
  modeHold: "Halten",
  modeToggle: "Umschalten",
  clickButton: "Klickziel",
  clickLeft: "Links",
  clickRight: "Rechts",

  // Hotkey
  hotkey: "Hotkey",
  hotkeyNone: "nicht gesetzt",
  hotkeyRecord: "Aufnehmen",
  hotkeyCapturing: "Taste drücken, Esc bricht ab",
  hotkeyCancel: "Abbrechen",
  hotkeyClear: "Hotkey entfernen",

  // Randomizer
  randomizer: "Randomizer",
  randomizerStrength: "Stärke des Randomizers",

  // Fokus-Check
  focusCheck: "Fokus-Check",
  selectTarget: "Ziel wählen",
  selectTargetCancel: "Abbrechen",
  targetLabel: "Ziel",
  targetNone: "kein Ziel gewählt",
  targetRequired: "Ohne Ziel startet der Clicker nicht.",

  // Sprache und Start
  language: "Sprache",
  langSystem: "System",
  langDe: "DE",
  langEn: "EN",
  start: "Start",
  stop: "Stop",
} as const;

export type Texts = { readonly [K in keyof typeof de]: string };
```

`apps/desktop/src/i18n/en.ts`:

```ts
import type { Texts } from "./de";

export const en: Texts = {
  appName: "fabi.ac Clicker",

  // Status
  statusReady: "Ready",
  statusActive: "Active",
  statusStopped: "Stopped",
  statusCapturing: "Recording",
  statusPermission: "Permission missing",
  statusHook: "Input blocked",
  statusUnsupported: "Not supported",
  statusSelecting: "Pick target",
  statusSelectingDetail: "Bring a window to the front",
  statusSettingsReset: "Settings were reset",

  // Stop reasons (added to "Stopped")
  stopHotkey: "by hotkey",
  stopFocusLost: "focus lost",
  stopPermissionLost: "permission revoked",
  stopHookFailed: "input hook failed",
  stopPlatformError: "system error while clicking",

  // Block reasons and actions
  blockPermissionHint: "The clicker needs access to input.",
  blockHookHint: "The input hooks have failed.",
  blockUnsupported: "This system is not supported yet.",
  permAccessibility: "Accessibility",
  permInputMonitoring: "Input monitoring",
  recheck: "Check again",

  // Error messages
  errorInvalidValue: "This value is not allowed.",
  errorHotkeyNotAllowed: "This key is not allowed as a hotkey.",
  errorPermissionMissing: "The permission is missing.",
  errorNoTarget: "No target window is selected.",
  errorNotSupported: "Not possible on this system.",
  errorPlatformError: "System error. Please try again.",
  errorSettingsUnreadable: "Settings unreadable, defaults active.",

  // CPS
  cpsUnit: "CPS",
  cpsSlider: "Clicks per second",
  cpsMinus: "Slower",
  cpsPlus: "Faster",
  safeMarker: "safe to use on fabi.ac",
  ruleHint: "Autoclickers are explicitly allowed up to {limit} CPS.",

  // Mode and click target
  mode: "Mode",
  modeHold: "Hold",
  modeToggle: "Toggle",
  clickButton: "Click button",
  clickLeft: "Left",
  clickRight: "Right",

  // Hotkey
  hotkey: "Hotkey",
  hotkeyNone: "not set",
  hotkeyRecord: "Record",
  hotkeyCapturing: "Press a key, Esc cancels",
  hotkeyCancel: "Cancel",
  hotkeyClear: "Clear hotkey",

  // Randomizer
  randomizer: "Randomizer",
  randomizerStrength: "Randomizer strength",

  // Focus check
  focusCheck: "Focus check",
  selectTarget: "Pick target",
  selectTargetCancel: "Cancel",
  targetLabel: "Target",
  targetNone: "no target selected",
  targetRequired: "The clicker will not start without a target.",

  // Language and start
  language: "Language",
  langSystem: "System",
  langDe: "DE",
  langEn: "EN",
  start: "Start",
  stop: "Stop",
};
```

`apps/desktop/src/i18n/index.ts`:

```ts
import type { ErrorCode, StopReason } from "../bridge";
import type { Language } from "../language";
import { de, type Texts } from "./de";
import { en } from "./en";

export type { Texts };

export function texts(language: Language): Texts {
  return language === "De" ? de : en;
}

/** Ersetzt `{name}` durch den Wert. Unbekannte Platzhalter bleiben stehen. */
export function format(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{(\w+)\}/g, (match, name: string) => values[name] ?? match);
}

export function errorText(t: Texts, code: ErrorCode): string {
  return t[`error${code}`];
}

/** Zusatz zu "Gestoppt". Ein Stopp durch den Nutzer braucht keinen. */
export function stopDetail(t: Texts, reason: StopReason): string | null {
  return reason === "User" ? null : t[`stop${reason}`];
}
```

`apps/desktop/src/view.ts`:

```ts
// Reine Funktionen: Zustand von Rust -> Anzeige. Alle Grenzen kommen aus state.limits.

import type { AppState, Limits, PermissionKind } from "./bridge";
import { format, stopDetail, type Texts } from "./i18n";
import type { Language } from "./language";

export type Tone = "ready" | "active" | "stopped" | "warning" | "error" | "busy";

export interface StatusView {
  /** Ändert sich mit jedem Statuswechsel und löst die Animation aus. */
  key: string;
  label: string;
  detail: string | null;
  tone: Tone;
}

export function statusView(state: AppState, t: Texts): StatusView {
  const { phase, block, last_stop, platform } = state;
  if (phase === "Running") return { key: "running", label: t.statusActive, detail: null, tone: "active" };
  if (phase === "Capturing") return { key: "capturing", label: t.statusCapturing, detail: null, tone: "busy" };
  if (phase === "Blocked") {
    if (block === "Permission") {
      return { key: "blocked-permission", label: t.statusPermission, detail: null, tone: "error" };
    }
    if (platform !== "windows") {
      return { key: "unsupported", label: t.statusUnsupported, detail: null, tone: "error" };
    }
    return { key: "blocked-hook", label: t.statusHook, detail: null, tone: "error" };
  }
  if (state.selecting_target) {
    return { key: "selecting", label: t.statusSelecting, detail: t.statusSelectingDetail, tone: "busy" };
  }
  if (last_stop !== null) {
    const detail = stopDetail(t, last_stop);
    const tone: Tone =
      last_stop === "User" || last_stop === "Hotkey"
        ? "stopped"
        : last_stop === "FocusLost"
          ? "warning"
          : "error";
    return { key: `stopped-${last_stop}`, label: t.statusStopped, detail, tone };
  }
  if (state.settings_error) {
    return { key: "ready-settings", label: t.statusReady, detail: t.statusSettingsReset, tone: "warning" };
  }
  return { key: "ready", label: t.statusReady, detail: null, tone: "ready" };
}

// ---- CPS ----

function decimalsOf(step: number): number {
  for (let digits = 0; digits < 4; digits += 1) {
    if (Math.abs(step * 10 ** digits - Math.round(step * 10 ** digits)) < 1e-9) return digits;
  }
  return 3;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** Rundet auf den Schritt (0,1) und klemmt auf die Grenzen. Nicht endliche Werte werden zum Minimum. */
export function snapCps(value: number, limits: Limits): number {
  if (!Number.isFinite(value)) return limits.cps_min;
  const snapped = Number((Math.round(value / limits.cps_step) * limits.cps_step).toFixed(decimalsOf(limits.cps_step)));
  return clamp(snapped, limits.cps_min, limits.cps_max);
}

export function stepCps(value: number, direction: 1 | -1, limits: Limits): number {
  return snapCps(snapCps(value, limits) + direction * limits.cps_step, limits);
}

/** Anzeigetext mit Dezimalkomma (De) oder Punkt (En). */
export function formatCps(value: number, limits: Limits, language: Language): string {
  const text = snapCps(value, limits).toFixed(decimalsOf(limits.cps_step));
  return language === "De" ? text.replace(".", ",") : text;
}

/** Grenzwert für Texte: "14" statt "14,0". */
export function formatLimit(value: number, language: Language): string {
  const text = String(Number(value.toFixed(1)));
  return language === "De" ? text.replace(".", ",") : text;
}

/** Position von `value` auf dem Slider in Prozent (0 bis 100). */
export function sliderPercent(value: number, limits: Limits): number {
  const span = limits.cps_max - limits.cps_min;
  if (span <= 0) return 0;
  return clamp(((value - limits.cps_min) / span) * 100, 0, 100);
}

/** Position der Regel-Markierung auf dem Slider in Prozent. */
export function markerPercent(limits: Limits): number {
  return sliderPercent(limits.rule_cps_limit, limits);
}

export function isOverRuleLimit(cps: number, limits: Limits): boolean {
  return cps > limits.rule_cps_limit;
}

export function ruleHintText(t: Texts, limits: Limits, language: Language): string {
  return format(t.ruleHint, { limit: formatLimit(limits.rule_cps_limit, language) });
}

// ---- Randomizer ----

export function strengthPercent(strength: number, limits: Limits): number {
  return clamp(Math.round(strength * 100), 0, Math.round(limits.randomizer_max * 100));
}

export function strengthFromPercent(percent: number, limits: Limits): number {
  const max = Math.round(limits.randomizer_max * 100);
  return Number((clamp(Math.round(percent), 0, max) / 100).toFixed(2));
}

// ---- Aktionsbereich unten ----

export type ActionView =
  | { kind: "toggle"; running: boolean; disabled: boolean }
  | { kind: "permission"; missing: PermissionKind[] }
  | { kind: "hook"; unsupported: boolean };

export function missingPermissions(state: AppState): PermissionKind[] {
  const missing: PermissionKind[] = [];
  if (!state.permissions.accessibility) missing.push("Accessibility");
  if (!state.permissions.input_monitoring) missing.push("InputMonitoring");
  return missing;
}

/** Ohne gewähltes Ziel startet die Engine bei aktivem Fokus-Check nicht. */
export function needsTarget(state: AppState): boolean {
  return state.config.focus_check_enabled && state.target_name === null;
}

export function actionView(state: AppState): ActionView {
  if (state.phase === "Blocked") {
    if (state.block === "Permission") return { kind: "permission", missing: missingPermissions(state) };
    return { kind: "hook", unsupported: state.platform !== "windows" };
  }
  if (state.phase === "Running") return { kind: "toggle", running: true, disabled: false };
  const busy = state.phase === "Capturing" || state.selecting_target;
  return { kind: "toggle", running: false, disabled: busy || needsTarget(state) };
}

// ---- Ziel und Hinweise ----

export interface TargetView {
  /** Text hinter "Ziel:". */
  name: string;
  hasTarget: boolean;
  /** Hinweis, warum ohne Ziel nicht gestartet werden kann. */
  warning: string | null;
}

export function targetView(state: AppState, t: Texts): TargetView {
  const hasTarget = state.target_name !== null;
  return {
    name: state.target_name ?? t.targetNone,
    hasTarget,
    warning: needsTarget(state) && !state.selecting_target ? t.targetRequired : null,
  };
}

export interface Hints {
  ruleHint: boolean;
  /** Hotkey-Zeile im Aufnahme-Modus. */
  capturing: boolean;
}

/** `cps` ist der angezeigte Wert, auch während des Ziehens, bevor Rust antwortet. */
export function hints(state: AppState, cps: number): Hints {
  return {
    ruleHint: isOverRuleLimit(cps, state.limits),
    capturing: state.phase === "Capturing",
  };
}
```

- [ ] **Step 4: Tests, Typecheck, Lint, Commit**

Run: `pnpm --filter @fabi-clicker/desktop test && pnpm --filter @fabi-clicker/desktop typecheck && pnpm lint`
Expected: `Tests  48 passed (48)`, keine Fehler.

```bash
git add apps/desktop/src/i18n apps/desktop/src/view.ts apps/desktop/src/view.test.ts
git commit -m "feat(desktop): Texte in Deutsch und Englisch, Ableitung der Anzeige" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 5: Schriften, Stil und Komponenten

**Files:**
- Create: `apps/desktop/src/fonts/body.woff2`, `mono.woff2`, `pixel.woff2`, `brand.woff2`
- Create: `apps/desktop/src/assets/mark.png`
- Create: `apps/desktop/public/licenses/OFL-commissioner.txt`, `OFL-source-code-pro.txt`, `OFL-silkscreen.txt`, `OFL-monocraft.txt`
- Create: `apps/desktop/src/useClicker.ts`, `apps/desktop/src/components/` (`ActionBar.tsx`, `CpsControl.tsx`, `FocusRow.tsx`, `Header.tsx`, `HotkeyRow.tsx`, `LanguageRow.tsx`, `RandomizerRow.tsx`, `Segmented.tsx`, `Switch.tsx`, `Toast.tsx`)
- Modify: `apps/desktop/src/App.tsx`, `apps/desktop/src/style.css`

**Interfaces:**
- Consumes: `bridge.ts`, `view.ts`, `i18n`.
- Produces: die fertige Oberfläche. `useClicker()` liefert Zustand, Meldung, Entwürfe der Slider und die Aktionen.

- [ ] **Step 1: Schriften, Logo und Lizenztexte übernehmen**

Quelle ist das Website-Repo von fabi.ac, das neben diesem Repo liegt (Ordner `fabi.ac`). Zuordnung laut dessen `public/site.css`: `body.woff2` ist Commissioner, `mono.woff2` Source Code Pro, `pixel.woff2` Silkscreen, `brand.woff2` Monocraft (Subset für `f a b i . c`). Alle stehen unter der OFL.

```bash
SRC=../fabi.ac/public
mkdir -p apps/desktop/src/fonts apps/desktop/src/assets apps/desktop/public/licenses
cp $SRC/assets/body.woff2 $SRC/assets/mono.woff2 $SRC/assets/pixel.woff2 $SRC/assets/brand.woff2 apps/desktop/src/fonts/
cp $SRC/assets/mark.png apps/desktop/src/assets/
for name in commissioner source-code-pro silkscreen monocraft; do cp $SRC/licenses/$name.txt apps/desktop/public/licenses/OFL-$name.txt; done
```

Expected: vier `woff2`, ein `png` (64 × 64), vier Lizenztexte. Fehlt eine Quelle, stoppen und nachfragen, nichts ersetzen oder erfinden.

- [ ] **Step 2: Stil**

`apps/desktop/src/style.css`:

```css
@import "tailwindcss";

/* Schriften der Website fabi.ac (alle OFL, Lizenztexte in src/fonts). ?no-inline hält auch
   die kleine Monocraft-Datei als eigene Datei, weil die CSP data: für Schriften verbietet. */
@font-face {
  font-family: Commissioner;
  src: url("./fonts/body.woff2?no-inline") format("woff2");
  font-weight: 400 700;
  font-display: block;
}
@font-face {
  font-family: "Source Code Pro";
  src: url("./fonts/mono.woff2?no-inline") format("woff2");
  font-weight: 200 900;
  font-display: block;
}
@font-face {
  font-family: Silkscreen;
  src: url("./fonts/pixel.woff2?no-inline") format("woff2");
  font-weight: 700;
  font-display: block;
}
@font-face {
  font-family: Monocraft;
  src: url("./fonts/brand.woff2?no-inline") format("woff2");
  font-weight: 400;
  font-display: block;
  unicode-range: U+2E, U+61-63, U+66, U+69;
}

@theme {
  --color-base: #101013;
  --color-panel: #1b1b20;
  --color-line: #35353d;
  --color-text: #fafafd;
  --color-light: #bcbcc7;
  --color-red: #ff4557;
  --color-red-button: #d62940;
  --color-red-edge: #ed3a4e;
  --color-button: #28282f;
  --color-button-edge: #43434c;
  --color-active: #55dfaa;
  --color-error: #ff7180;
  --color-hint: #e6c286;
  --color-focus: #ffc454;
  --radius-none: 0;

  --font-sans: Commissioner, system-ui, sans-serif;
  --font-mono: "Source Code Pro", ui-monospace, monospace;
  --font-pixel: Silkscreen, ui-monospace, monospace;
  --font-brand: Monocraft, "Source Code Pro", ui-monospace, monospace;
}

:root {
  color-scheme: dark;
}

html,
body,
#root {
  height: 100%;
}

body {
  margin: 0;
  overflow: hidden;
  background: var(--color-base);
  color: var(--color-text);
  font: 13px/1.3 var(--font-sans);
  user-select: none;
  -webkit-font-smoothing: antialiased;
}

*,
*::before,
*::after {
  border-radius: 0;
}

:focus-visible {
  outline: 3px solid var(--color-focus);
  outline-offset: 2px;
}

@layer components {
  /* Knöpfe wie auf der Website: harte Kanten, gedrückt 2 px nach unten. */
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 28px;
    padding: 3px 10px;
    background: var(--color-button);
    border: 2px solid var(--color-button-edge);
    box-shadow:
      inset 0 2px #ffffff10,
      inset 0 -4px #19191e,
      0 3px #09090c;
    color: var(--color-text);
    font: 700 11px/1.3 var(--font-pixel);
    text-transform: uppercase;
    text-shadow: 1px 2px #0005;
    white-space: nowrap;
    letter-spacing: -0.025em;
    cursor: pointer;
  }
  .btn:hover:not(:disabled) {
    background: #393940;
    border-color: #62626a;
  }
  .btn:active:not(:disabled) {
    transform: translateY(2px);
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .btn-red {
    background: var(--color-red-button);
    border-color: var(--color-red-edge);
    box-shadow:
      inset 0 2px #ff5b6b,
      inset 0 -4px #99172a,
      0 3px #470d16;
  }
  .btn-red:hover:not(:disabled) {
    background: #e23449;
    border-color: #ff6574;
  }
  .btn-big {
    min-height: 46px;
    font-size: 16px;
    width: 100%;
  }
  .btn-square {
    min-width: 28px;
    padding: 0;
    font-size: 16px;
  }

  /* Umschalter (Ein/Aus) */
  .switch {
    position: relative;
    flex: none;
    width: 38px;
    height: 20px;
    background: var(--color-button);
    border: 2px solid var(--color-button-edge);
    cursor: pointer;
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    background: var(--color-light);
  }
  .switch[aria-checked="true"] {
    background: var(--color-red-button);
    border-color: var(--color-red-edge);
  }
  .switch[aria-checked="true"]::after {
    left: 20px;
    background: var(--color-text);
  }

  /* Auswahl mit zwei oder drei Optionen (native Radios, Pfeiltasten gehen von selbst) */
  .seg {
    display: flex;
  }
  .seg-item {
    position: relative;
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 26px;
    padding: 2px 8px;
    background: var(--color-button);
    border: 2px solid var(--color-button-edge);
    font-weight: 600;
    font-size: 12px;
    color: var(--color-light);
    cursor: pointer;
    white-space: nowrap;
  }
  .seg-item + .seg-item {
    margin-left: -2px;
  }
  .seg-item:hover {
    background: #393940;
  }
  .seg-item:has(input:checked) {
    z-index: 1;
    background: var(--color-red-button);
    border-color: var(--color-red-edge);
    box-shadow: inset 0 2px #ff5b6b;
    color: var(--color-text);
  }
  .seg-item:has(input:focus-visible) {
    z-index: 2;
    outline: 3px solid var(--color-focus);
    outline-offset: 1px;
  }
  .seg-item input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
  }
  .seg-sm .seg-item {
    min-height: 20px;
    padding: 0 6px;
    font-size: 11px;
  }

  .caption {
    font: 500 11px/1.2 var(--font-mono);
    color: var(--color-light);
  }

  /* Slider mit eckigem Griff. --p (0 bis 1) steuert die Füllung. */
  .slider {
    -webkit-appearance: none;
    appearance: none;
    display: block;
    width: 100%;
    height: 24px;
    margin: 0;
    background: transparent;
    cursor: pointer;
    --thumb: 14px;
    --fill: calc(var(--thumb) / 2 + (100% - var(--thumb)) * var(--p, 0));
  }
  .slider:disabled {
    cursor: not-allowed;
    opacity: 0.45;
  }
  .slider::-webkit-slider-runnable-track {
    box-sizing: border-box;
    height: 12px;
    border: 2px solid var(--color-button-edge);
    background: linear-gradient(
      to right,
      var(--fill-color, var(--color-red-button)) var(--fill),
      var(--color-button) var(--fill)
    );
  }
  .slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    box-sizing: border-box;
    width: var(--thumb);
    height: 22px;
    margin-top: -5px;
    background: var(--color-text);
    border: 2px solid #09090c;
    box-shadow:
      inset 0 2px #ffffff,
      inset 0 -3px #bcbcc7,
      0 2px #09090c;
  }
  .slider:active::-webkit-slider-thumb {
    transform: translateY(2px);
  }
  .slider::-moz-range-track {
    box-sizing: border-box;
    height: 12px;
    border: 2px solid var(--color-button-edge);
    background: var(--color-button);
  }
  .slider::-moz-range-progress {
    height: 8px;
    background: var(--fill-color, var(--color-red-button));
  }
  .slider::-moz-range-thumb {
    box-sizing: border-box;
    width: var(--thumb);
    height: 22px;
    background: var(--color-text);
    border: 2px solid #09090c;
    border-radius: 0;
  }

  /* Statuswechsel: kurze Einblendung, nur ohne "Bewegung reduzieren" */
  .status-in {
    animation: status-in 220ms ease-out;
  }
  .toast-in {
    animation: status-in 160ms ease-out;
  }
}

@keyframes status-in {
  from {
    opacity: 0;
    transform: translateY(-3px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .status-in,
  .toast-in {
    animation: none;
  }
}

/* Wortmarke: Monocraft zeichnet f und i eine halbe Pixelbreite neben dem Raster und den Punkt
   in einer ganzen Zelle. Wie auf der Website auf ganze Pixel ziehen (18 px = 2 px je Pixel). */
.brand-half {
  position: relative;
  left: calc(-1em / 18);
}
.brand-dot {
  margin-inline: calc(-1em / 9);
}
```

- [ ] **Step 3: Zustand und Komponenten**

`apps/desktop/src/useClicker.ts`:

```ts
import { useCallback, useEffect, useRef, useState } from "react";
import * as bridge from "./bridge";
import type { AppState, ConfigPatch, ErrorCode, PermissionKind } from "./bridge";

/** Wie lange eine Meldung stehen bleibt. */
export const NOTICE_MS = 4500;
/** Wartezeit, bevor ein Slider-Wert an Rust geht. */
export const SEND_DELAY_MS = 120;

export interface Notice {
  id: number;
  code: ErrorCode;
  context: string | null;
}

/** Werte, die der Nutzer gerade zieht. Sie überdecken den Rust-Stand, bis Rust geantwortet hat. */
export interface Drafts {
  cps?: number;
  randomizer_strength?: number;
}

type DraftKey = keyof Drafts;

export interface Clicker {
  state: AppState | null;
  notice: Notice | null;
  drafts: Drafts;
  setDraft: (key: DraftKey, value: number) => void;
  patch: (patch: ConfigPatch) => void;
  startCapture: () => void;
  cancelCapture: () => void;
  start: () => void;
  stop: () => void;
  selectTarget: () => void;
  checkPermissions: () => void;
  openPermissionSettings: (kind: PermissionKind) => void;
}

export function useClicker(): Clicker {
  const [state, setState] = useState<AppState | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const pending = useRef<Drafts>({});
  const sendTimer = useRef<number | undefined>(undefined);
  const noticeTimer = useRef<number | undefined>(undefined);
  const noticeId = useRef(0);

  const showNotice = useCallback((code: ErrorCode, context: string | null) => {
    noticeId.current += 1;
    setNotice({ id: noticeId.current, code, context });
    window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_MS);
  }, []);

  const fail = useCallback(
    (raw: unknown) => {
      const error = bridge.toIpcError(raw);
      showNotice(error.code, error.context);
    },
    [showNotice],
  );

  useEffect(() => {
    let cancelled = false;
    let gotEvent = false;
    let unsubscribe: bridge.Unsubscribe | null = null;
    bridge
      .subscribe({
        onState: (next) => {
          gotEvent = true;
          setState(next);
        },
        onCapture: (result) => {
          if (typeof result === "object" && "Rejected" in result) showNotice(result.Rejected, null);
        },
        onError: (error) => showNotice(error.code, error.context),
      })
      .then((stop) => {
        if (cancelled) stop();
        else unsubscribe = stop;
      })
      .catch(fail);
    bridge
      .getState()
      .then((initial) => {
        if (!cancelled && !gotEvent) setState(initial);
      })
      .catch(fail);
    return () => {
      cancelled = true;
      unsubscribe?.();
    };
  }, [fail, showNotice]);

  useEffect(
    () => () => {
      window.clearTimeout(sendTimer.current);
      window.clearTimeout(noticeTimer.current);
    },
    [],
  );

  const run = useCallback(
    (call: () => Promise<AppState>) => {
      call().then(setState).catch(fail);
    },
    [fail],
  );

  const flush = useCallback(() => {
    const sent = pending.current;
    pending.current = {};
    if (Object.keys(sent).length === 0) return;
    // Entfernt nur Entwürfe, die seither nicht weitergezogen wurden.
    const settle = () =>
      setDrafts((current) => {
        const next: Drafts = {};
        for (const key of ["cps", "randomizer_strength"] as const) {
          const value = current[key];
          if (value !== undefined && value !== sent[key]) next[key] = value;
        }
        return next;
      });
    bridge
      .updateConfig(sent)
      .then((next) => {
        setState(next);
        settle();
      })
      .catch((raw: unknown) => {
        settle();
        fail(raw);
      });
  }, [fail]);

  const setDraft = useCallback(
    (key: DraftKey, value: number) => {
      pending.current = { ...pending.current, [key]: value };
      setDrafts((current) => ({ ...current, [key]: value }));
      window.clearTimeout(sendTimer.current);
      sendTimer.current = window.setTimeout(flush, SEND_DELAY_MS);
    },
    [flush],
  );

  return {
    state,
    notice,
    drafts,
    setDraft,
    patch: (change) => run(() => bridge.updateConfig(change)),
    startCapture: () => run(bridge.startCapture),
    cancelCapture: () => run(bridge.cancelCapture),
    start: () => run(bridge.start),
    stop: () => run(bridge.stop),
    selectTarget: () => run(bridge.selectTarget),
    checkPermissions: () => run(bridge.checkPermissions),
    openPermissionSettings: (kind) => {
      bridge.openPermissionSettings(kind).catch(fail);
    },
  };
}
```

`apps/desktop/src/components/ActionBar.tsx`:

```tsx
import type { PermissionKind } from "../bridge";
import type { Texts } from "../i18n";
import type { ActionView } from "../view";

interface Props {
  action: ActionView;
  t: Texts;
  onStart: () => void;
  onStop: () => void;
  onRecheck: () => void;
  onOpenSettings: (kind: PermissionKind) => void;
}

export function ActionBar({ action, t, onStart, onStop, onRecheck, onOpenSettings }: Props) {
  if (action.kind === "permission") {
    return (
      <div className="flex flex-col gap-1.5">
        <p className="border-l-[3px] border-error pl-2 text-[12px] leading-[1.25] text-error">{t.blockPermissionHint}</p>
        <div className="flex flex-col gap-1.5">
          {action.missing.length === 0 ? (
            <button type="button" className="btn btn-red w-full" onClick={onRecheck}>
              {t.recheck}
            </button>
          ) : (
            action.missing.map((kind) => (
              <button key={kind} type="button" className="btn btn-red w-full" onClick={() => onOpenSettings(kind)}>
                {kind === "Accessibility" ? t.permAccessibility : t.permInputMonitoring}
              </button>
            ))
          )}
        </div>
      </div>
    );
  }

  if (action.kind === "hook") {
    return (
      <div className="flex flex-col gap-1.5">
        <p className="border-l-[3px] border-error pl-2 text-[12px] leading-[1.25] text-error">
          {action.unsupported ? t.blockUnsupported : t.blockHookHint}
        </p>
        {!action.unsupported && (
          <button type="button" className="btn btn-red w-full" onClick={onRecheck}>
            {t.recheck}
          </button>
        )}
      </div>
    );
  }

  return (
    <button
      type="button"
      className="btn btn-red btn-big"
      disabled={action.disabled}
      onClick={action.running ? onStop : onStart}
    >
      {action.running ? t.stop : t.start}
    </button>
  );
}
```

`apps/desktop/src/components/CpsControl.tsx`:

```tsx
import type { Limits } from "../bridge";
import type { Texts } from "../i18n";
import type { Language } from "../language";
import { formatCps, markerPercent, ruleHintText, sliderPercent, snapCps, stepCps } from "../view";
import type { CSSProperties } from "react";

interface Props {
  cps: number;
  limits: Limits;
  t: Texts;
  language: Language;
  showRuleHint: boolean;
  onChange: (cps: number) => void;
}

const THUMB = 14;
/** Halbe Breite der Marken-Beschriftung, damit sie nicht über den Rand ragt. */
const LABEL_HALF = 72;

export function CpsControl({ cps, limits, t, language, showRuleHint, onChange }: Props) {
  const over = showRuleHint;
  const marker = markerPercent(limits);
  const along = (percent: number) => `calc(${THUMB / 2}px + (100% - ${THUMB}px) * ${percent / 100})`;
  const sliderStyle = {
    "--p": sliderPercent(cps, limits) / 100,
    "--fill-color": over ? "var(--color-hint)" : "var(--color-red-button)",
  } as CSSProperties;

  return (
    <section className="flex flex-col gap-0.5">
      <div className="flex items-baseline gap-2 leading-none">
        <output className="font-mono text-[36px] leading-none font-bold tabular-nums" aria-live="off">
          {formatCps(cps, limits, language)}
        </output>
        <span className="font-pixel text-[11px] font-bold text-light uppercase">{t.cpsUnit}</span>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          className="btn btn-square"
          aria-label={t.cpsMinus}
          disabled={cps <= limits.cps_min}
          onClick={() => onChange(stepCps(cps, -1, limits))}
        >
          -
        </button>
        <div className="relative min-w-0 flex-1">
          <input
            type="range"
            className="slider"
            aria-label={t.cpsSlider}
            min={limits.cps_min}
            max={limits.cps_max}
            step={limits.cps_step}
            value={cps}
            style={sliderStyle}
            onChange={(event) => onChange(snapCps(event.currentTarget.valueAsNumber, limits))}
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-[3px] h-[18px] w-0.5 -translate-x-1/2 bg-hint"
            style={{ left: along(marker) }}
          />
          <div className="relative h-[15px]">
            <span
              className="absolute top-0 -translate-x-1/2 text-[11px] leading-[15px] whitespace-nowrap text-hint"
              style={{ left: `clamp(${LABEL_HALF}px, ${along(marker)}, calc(100% - ${LABEL_HALF}px))` }}
            >
              {t.safeMarker}
            </span>
          </div>
        </div>
        <button
          type="button"
          className="btn btn-square"
          aria-label={t.cpsPlus}
          disabled={cps >= limits.cps_max}
          onClick={() => onChange(stepCps(cps, 1, limits))}
        >
          +
        </button>
      </div>

      {/* Platz bleibt reserviert, damit nichts springt, wenn der Hinweis erscheint */}
      <div className="h-[18px]">
        {over && (
          <p className="toast-in border-l-[3px] border-hint pl-2 text-[11px] leading-[18px] text-hint">
            {ruleHintText(t, limits, language)}
          </p>
        )}
      </div>
    </section>
  );
}
```

`apps/desktop/src/components/FocusRow.tsx`:

```tsx
import type { Texts } from "../i18n";
import type { TargetView } from "../view";
import { Switch } from "./Switch";

interface Props {
  enabled: boolean;
  selecting: boolean;
  target: TargetView;
  /** Zielwahl nicht möglich, etwa im Blockzustand oder während der Aufnahme. */
  disabled: boolean;
  t: Texts;
  onToggle: (enabled: boolean) => void;
  onSelect: () => void;
}

export function FocusRow({ enabled, selecting, target, disabled, t, onToggle, onSelect }: Props) {
  return (
    <div className="flex flex-col gap-[3px]">
      <div className="flex h-7 items-center gap-2">
        <Switch checked={enabled} label={t.focusCheck} onChange={onToggle} />
        <span className="min-w-0 flex-1 text-[13px] font-semibold">{t.focusCheck}</span>
        <button type="button" className="btn" disabled={disabled && !selecting} onClick={onSelect}>
          {selecting ? t.selectTargetCancel : t.selectTarget}
        </button>
      </div>
      {/* Eine feste Zeile: Zielname, oder der Grund, warum ohne Ziel nicht gestartet wird */}
      <p
        className={`flex h-[15px] gap-1 text-[11px] leading-[15px] ${enabled ? "" : "opacity-50"}`}
        title={target.hasTarget ? target.name : undefined}
      >
        {target.warning !== null ? (
          <span className="truncate text-hint">{target.warning}</span>
        ) : (
          <>
            <span className="flex-none text-light">{t.targetLabel}:</span>
            <span className={`truncate ${target.hasTarget ? "text-text" : "text-light"}`}>{target.name}</span>
          </>
        )}
      </p>
    </div>
  );
}
```

`apps/desktop/src/components/Header.tsx`:

```tsx
import markUrl from "../assets/mark.png";
import type { StatusView } from "../view";

const TONE_CLASS: Record<StatusView["tone"], string> = {
  ready: "text-text",
  active: "text-active",
  stopped: "text-light",
  warning: "text-hint",
  error: "text-error",
  busy: "text-hint",
};

const DOT_CLASS: Record<StatusView["tone"], string> = {
  ready: "bg-light",
  active: "bg-active",
  stopped: "bg-light",
  warning: "bg-hint",
  error: "bg-error",
  busy: "bg-hint",
};

function Wordmark() {
  return (
    <div className="flex items-center gap-[7px]">
      <img src={markUrl} width={32} height={32} alt="" style={{ imageRendering: "pixelated" }} />
      <span
        className="font-brand text-[18px] leading-none font-normal [font-synthesis:none]"
        aria-label="fabi.ac"
      >
        <span aria-hidden="true">
          <span className="brand-half">f</span>ab<span className="brand-half">i</span>
          <span className="brand-dot">.</span>ac
        </span>
      </span>
    </div>
  );
}

export function Header({ status }: { status: StatusView }) {
  return (
    <header className="flex h-8 items-center justify-between gap-2">
      <Wordmark />
      {/* key startet die Einblendung bei jedem Statuswechsel neu */}
      <div role="status" className="min-w-0 text-right">
        <div key={status.key} className="status-in">
          <div className={`flex items-center justify-end gap-1.5 text-[13px] leading-[1.15] font-bold ${TONE_CLASS[status.tone]}`}>
            <span aria-hidden="true" className={`inline-block h-2 w-2 ${DOT_CLASS[status.tone]}`} />
            {status.label}
          </div>
          {status.detail !== null && (
            <div className="mt-px truncate text-[11px] leading-[1.15] text-light">{status.detail}</div>
          )}
        </div>
      </div>
    </header>
  );
}
```

`apps/desktop/src/components/HotkeyRow.tsx`:

```tsx
import type { Hotkey } from "../bridge";
import type { Texts } from "../i18n";

interface Props {
  hotkey: Hotkey | null;
  capturing: boolean;
  /** Während der Zielwahl oder im Blockzustand nicht aufnehmen. */
  disabled: boolean;
  t: Texts;
  onRecord: () => void;
  onCancel: () => void;
  onClear: () => void;
}

export function HotkeyRow({ hotkey, capturing, disabled, t, onRecord, onCancel, onClear }: Props) {
  return (
    <div className="flex h-[30px] items-center gap-2">
      {capturing ? (
        <>
          <span className="min-w-0 flex-1 border-2 border-focus px-2 py-[3px] text-[12px] leading-[1.2] font-semibold text-text">
            {t.hotkeyCapturing}
          </span>
          <button type="button" className="btn" onClick={onCancel}>
            {t.hotkeyCancel}
          </button>
        </>
      ) : (
        <>
          <span className="caption w-[52px] flex-none">{t.hotkey}</span>
          <span
            className={`min-w-0 flex-1 truncate border-2 border-line bg-panel px-2 py-[3px] font-mono text-[13px] leading-[1.2] font-semibold ${hotkey ? "text-text" : "text-light"}`}
            title={hotkey?.label}
          >
            {hotkey ? hotkey.label : t.hotkeyNone}
          </span>
          {hotkey && (
            <button
              type="button"
              className="btn btn-square"
              aria-label={t.hotkeyClear}
              title={t.hotkeyClear}
              disabled={disabled}
              onClick={onClear}
            >
              x
            </button>
          )}
          <button type="button" className="btn" disabled={disabled} onClick={onRecord}>
            {t.hotkeyRecord}
          </button>
        </>
      )}
    </div>
  );
}
```

`apps/desktop/src/components/LanguageRow.tsx`:

```tsx
import type { Texts } from "../i18n";
import type { LanguageSetting } from "../language";
import { Segmented } from "./Segmented";

interface Props {
  value: LanguageSetting;
  t: Texts;
  onChange: (value: LanguageSetting) => void;
}

export function LanguageRow({ value, t, onChange }: Props) {
  return (
    <div className="flex h-[22px] items-center justify-between">
      <span className="caption">{t.language}</span>
      <Segmented
        small
        name="language"
        label={t.language}
        value={value}
        onChange={onChange}
        options={[
          { value: "System", label: t.langSystem },
          { value: "De", label: t.langDe },
          { value: "En", label: t.langEn },
        ]}
      />
    </div>
  );
}
```

`apps/desktop/src/components/RandomizerRow.tsx`:

```tsx
import type { Limits } from "../bridge";
import type { Texts } from "../i18n";
import { Switch } from "./Switch";
import { strengthPercent } from "../view";
import type { CSSProperties } from "react";

interface Props {
  enabled: boolean;
  strength: number;
  limits: Limits;
  t: Texts;
  onToggle: (enabled: boolean) => void;
  onStrength: (percent: number) => void;
}

export function RandomizerRow({ enabled, strength, limits, t, onToggle, onStrength }: Props) {
  const max = Math.round(limits.randomizer_max * 100);
  const percent = strengthPercent(strength, limits);
  const style = { "--p": max === 0 ? 0 : percent / max } as CSSProperties;
  return (
    <div className="flex h-7 items-center gap-2">
      <Switch checked={enabled} label={t.randomizer} onChange={onToggle} />
      <span className="w-[78px] flex-none text-[13px] font-semibold">{t.randomizer}</span>
      <input
        type="range"
        className="slider min-w-0 flex-1"
        aria-label={t.randomizerStrength}
        min={0}
        max={max}
        step={1}
        value={percent}
        disabled={!enabled}
        style={style}
        onChange={(event) => onStrength(event.currentTarget.valueAsNumber)}
      />
      <span className="w-[34px] flex-none text-right font-mono text-[12px] font-semibold tabular-nums">{percent} %</span>
    </div>
  );
}
```

`apps/desktop/src/components/Segmented.tsx`:

```tsx
export interface Option<T extends string> {
  value: T;
  label: string;
}

interface Props<T extends string> {
  name: string;
  label: string;
  options: readonly Option<T>[];
  value: T;
  onChange: (value: T) => void;
  small?: boolean;
}

/** Auswahl aus wenigen Optionen. Native Radios, damit Pfeiltasten und Screenreader funktionieren. */
export function Segmented<T extends string>({ name, label, options, value, onChange, small }: Props<T>) {
  return (
    <div role="radiogroup" aria-label={label} className={small ? "seg seg-sm" : "seg"}>
      {options.map((option) => (
        <label key={option.value} className="seg-item">
          <input
            type="radio"
            name={name}
            value={option.value}
            checked={option.value === value}
            onChange={() => onChange(option.value)}
          />
          {option.label}
        </label>
      ))}
    </div>
  );
}
```

`apps/desktop/src/components/Switch.tsx`:

```tsx
interface Props {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}

export function Switch({ checked, label, onChange, disabled }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className="switch"
      onClick={() => onChange(!checked)}
    />
  );
}
```

`apps/desktop/src/components/Toast.tsx`:

```tsx
import type { Notice } from "../useClicker";
import { errorText, type Texts } from "../i18n";

/** Kurze Meldung, die über der Sprachzeile liegt. Der Bereich bleibt im DOM, damit Screenreader sie vorlesen. */
export function Toast({ notice, t }: { notice: Notice | null; t: Texts }) {
  return (
    <div role="status" aria-live="polite" className="pointer-events-none absolute inset-x-3 bottom-[8px] z-10">
      {notice !== null && (
        <p
          key={notice.id}
          className="toast-in border-2 border-error bg-base px-2 py-[3px] text-[12px] leading-[1.25] font-semibold text-error shadow-[0_3px_#09090c]"
          title={notice.context ?? undefined}
        >
          {errorText(t, notice.code)}
        </p>
      )}
    </div>
  );
}
```

- [ ] **Step 4: App zusammensetzen**

`apps/desktop/src/App.tsx`:

```tsx
import { useEffect } from "react";
import { ActionBar } from "./components/ActionBar";
import { CpsControl } from "./components/CpsControl";
import { FocusRow } from "./components/FocusRow";
import { Header } from "./components/Header";
import { HotkeyRow } from "./components/HotkeyRow";
import { LanguageRow } from "./components/LanguageRow";
import { RandomizerRow } from "./components/RandomizerRow";
import { Segmented } from "./components/Segmented";
import { Toast } from "./components/Toast";
import { texts } from "./i18n";
import { pickLanguage } from "./language";
import { useClicker } from "./useClicker";
import { actionView, hints, statusView, strengthFromPercent, targetView } from "./view";

export function App() {
  const clicker = useClicker();
  const { state, drafts } = clicker;
  const language = pickLanguage(state?.config.language ?? "System", navigator.language);
  const t = texts(language);

  useEffect(() => {
    document.documentElement.lang = language === "De" ? "de" : "en";
    document.title = t.appName;
  }, [language, t.appName]);

  if (state === null) {
    return <main className="h-screen bg-base" />;
  }

  const { config, limits } = state;
  const cps = drafts.cps ?? config.cps;
  const strength = drafts.randomizer_strength ?? config.randomizer_strength;
  const shown = hints(state, cps);
  const blocked = state.phase === "Blocked";

  return (
    <main className="relative flex h-screen flex-col gap-1 overflow-hidden px-3 pt-1.5 pb-2.5">
      <Header status={statusView(state, t)} />

      <CpsControl
        cps={cps}
        limits={limits}
        t={t}
        language={language}
        showRuleHint={shown.ruleHint}
        onChange={(value) => clicker.setDraft("cps", value)}
      />

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-[3px]">
          <span className="caption">{t.mode}</span>
          <Segmented
            name="mode"
            label={t.mode}
            value={config.mode}
            onChange={(mode) => clicker.patch({ mode })}
            options={[
              { value: "Hold", label: t.modeHold },
              { value: "Toggle", label: t.modeToggle },
            ]}
          />
        </div>
        <div className="flex flex-col gap-[3px]">
          <span className="caption">{t.clickButton}</span>
          <Segmented
            name="click"
            label={t.clickButton}
            value={config.click_button}
            onChange={(click_button) => clicker.patch({ click_button })}
            options={[
              { value: "Left", label: t.clickLeft },
              { value: "Right", label: t.clickRight },
            ]}
          />
        </div>
      </div>

      <HotkeyRow
        hotkey={config.hotkey}
        capturing={shown.capturing}
        disabled={blocked || state.selecting_target}
        t={t}
        onRecord={clicker.startCapture}
        onCancel={clicker.cancelCapture}
        onClear={() => clicker.patch({ clear_hotkey: true })}
      />

      <RandomizerRow
        enabled={config.randomizer_enabled}
        strength={strength}
        limits={limits}
        t={t}
        onToggle={(randomizer_enabled) => clicker.patch({ randomizer_enabled })}
        onStrength={(percent) => clicker.setDraft("randomizer_strength", strengthFromPercent(percent, limits))}
      />

      <FocusRow
        enabled={config.focus_check_enabled}
        selecting={state.selecting_target}
        target={targetView(state, t)}
        disabled={blocked || shown.capturing}
        t={t}
        onToggle={(focus_check_enabled) => clicker.patch({ focus_check_enabled })}
        onSelect={clicker.selectTarget}
      />

      <div className="mt-auto flex flex-col gap-1">
        <LanguageRow value={config.language} t={t} onChange={(value) => clicker.patch({ language: value })} />
        <ActionBar
          action={actionView(state)}
          t={t}
          onStart={clicker.start}
          onStop={clicker.stop}
          onRecheck={clicker.checkPermissions}
          onOpenSettings={clicker.openPermissionSettings}
        />
      </div>

      <Toast notice={clicker.notice} t={t} />
    </main>
  );
}
```

- [ ] **Step 5: Prüfungen**

Run: `pnpm check:ts`
Expected: Typecheck und Lint ohne Fehler, `Tests  48 passed (48)` im Desktop-Paket, beide Builds grün.

Run: `grep -c "data:font" apps/desktop/dist/assets/*.css`
Expected: `0` (keine eingebettete Schrift, sonst blockt die CSP sie).

- [ ] **Step 6: Screenshots aller Zustände ansehen**

Vorschau starten (`pnpm --filter @fabi-clicker/desktop exec vite preview --port 4173`, eigenen Prozess danach per PID beenden) und je Zustand ein Bild in 340 × 420 erzeugen. Headless-Chrome ignoriert Fenster unter etwa 500 px Breite, deshalb die Seite in einem iframe mit 340 × 420 rendern und zuschneiden. Zustände: alle neun Werte von `?mock=` in Deutsch, dazu `idle` und `over-limit` in Englisch und `blocked-permission&cps=22` in beiden Sprachen.

Expected je Bild: kein Scrollbalken, kein abgeschnittener Text, Marke bei 14 mit Beschriftung, Status als Text lesbar. Die Bilder wirklich ansehen. Ein Bild, das nicht passt, ist ein Befund und wird behoben.

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src apps/desktop/public
git commit -m "feat(desktop): Oberfläche mit CPS-Slider, Hotkey-Aufnahme, Fokus-Check und Status" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 6: App bauen, Handproben, Doku

**Files:**
- Modify: `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md`

- [ ] **Step 1: Gesamtprüfung und Release-Build**

Run: `pnpm check && pnpm rust:check:windows && pnpm --filter @fabi-clicker/desktop tauri build --no-bundle`
Expected: alles grün, 112 Rust-Tests, `Built application at: ...`.

- [ ] **Step 2: Start auf dem Entwicklungs-Mac**

Die gebaute Binärdatei starten, nur ihr Fenster fotografieren, die App per PID beenden.

Expected: Wortmarke in Monocraft, Zahlen in Source Code Pro, Status „Nicht unterstützt“, Zeile „Dieses System wird noch nicht unterstützt.“, Start nicht bedienbar. Das belegt Schriften, CSP und die echte IPC-Anbindung. Es belegt nichts über Klicks.

- [ ] **Step 3: Handproben unter Windows durch den Maintainer**

Voraussetzung wie in Teil 2: Rust mit MSVC-Build-Tools auf dem Windows-Rechner oder ein Build aus CI. Ergebnis je Zeile PASS oder FAIL.

| Nr. | Schritt | Erwartet |
|---|---|---|
| H1 | App starten | Fenster 340 × 420 Innenfläche, nichts abgeschnitten, Status „Bereit“ |
| H2 | „Aufnehmen“, dann F drücken. Wiederholen mit Esc, mit XButton1, im Modus Umschalten mit linker Maustaste | Hotkey F gesetzt. Esc bricht ab. Mouse 4 gesetzt. Linke Maustaste wird im Modus Umschalten abgelehnt, Meldung sichtbar |
| H3 | CPS-Slider langsam ziehen, Plus und Minus klicken, währenddessen den Hotkey drücken | Wert folgt der Maus ohne Sprung, Schritte 0,1, über 14 erscheint der Regelhinweis |
| H4 | Modus Halten: Hotkey über einem Klickzähler halten und loslassen | Klicks nur während des Haltens, Status „Aktiv“, danach „Gestoppt, per Hotkey“ |
| H5 | Modus Umschalten: Hotkey drücken, wieder drücken. Dann Start und Stop per Button | startet und stoppt je Druck, Taste gedrückt halten löst nicht mehrfach aus |
| H6 | Fokus-Check an ohne Ziel, dann „Ziel wählen“ und ein Fenster nach vorn holen, starten, Fenster wechseln | Start ohne Ziel gesperrt mit Begründung. Zielname erscheint. Beim Fensterwechsel Stopp mit „Fokus verloren“, kein Neustart |
| H7 | „Ziel wählen“ und 30 Sekunden nichts tun | Auswahl endet von selbst |
| H8 | Werte ändern, App beenden und neu starten | Werte bleiben, App ist nach dem Start inaktiv |
| H9 | Während aktiver Klicks das Fenster schließen | App endet, Maustaste hängt nicht, kein Prozess bleibt zurück |
| H10 | Sprache auf EN und zurück | alle Texte wechseln, nichts abgeschnitten |
| H11 | Gemessene CPS bei 14 und 22 gegen einen Klickzähler, Spiel im Vordergrund | Abweichung notieren (Befund zur Timer-Auflösung aus Teil 2) |

- [ ] **Step 4: Doku nachziehen**

`README.md`, Abschnitt „Stand“: Oberfläche und IPC sind fertig, die App ist unter Windows bedienbar, aber dort ungeprüft, solange Step 3 nicht gelaufen ist. Ergänzen: Vorschau im Browser mit `pnpm --filter @fabi-clicker/desktop dev` und `?mock=...`, sowie `UPDATE_BRIDGE_SAMPLE=1 cargo test bridge_sample` nach Änderungen am Zustand.

`CLAUDE.md`, „Offene Punkte“: Ergebnisse aus Step 3 eintragen, nicht gelaufene Zeilen als ungeprüft. Dazu der Punkt zur Innenfläche des Fensters unter macOS.

Spec, Abschnitt 10: Feld `platform` im Zustand, Fehler von `start` und Aufnahme als Events, Beispieldatei `bridge.sample.json` als Abgleich der Typen. Abschnitt 11: Tastendauer ohne Bedienelement.

- [ ] **Step 5: Commit**

```bash
git add README.md CLAUDE.md docs/superpowers/specs/2026-12-16-fabi-clicker-design.md
git commit -m "docs: Stand nach Etappe 4, Handproben und Bridge-Beispiel" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```
