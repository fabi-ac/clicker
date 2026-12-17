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
