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
