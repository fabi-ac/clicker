use serde::Serialize;

/// Feste Fehlercodes für IPC. Die Texte dazu stehen im Frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ErrorCode {
    InvalidValue,
    HotkeyNotAllowed,
    PermissionMissing,
    NoTarget,
    NotSupported,
    PlatformError,
    SettingsUnreadable,
}
