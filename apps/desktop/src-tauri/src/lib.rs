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
