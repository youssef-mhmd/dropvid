//! Tauri shell: wires the webview UI to `dropvid-engine` through commands and events.

use dropvid_engine::Paths;
use dropvid_engine::logging::{self, LogOptions};
use tauri::Manager;

/// Keeps the log writer alive for the life of the app.
struct LogGuard(#[allow(dead_code)] dropvid_engine::logging::WorkerGuard);

/// Versions shown in the UI footer.
#[derive(serde::Serialize)]
struct AppInfo {
    app: &'static str,
    engine: &'static str,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        app: env!("CARGO_PKG_VERSION"),
        engine: dropvid_engine::VERSION,
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let paths = Paths::from_os()?;
    paths.ensure_exist()?;
    let guard = logging::init(
        &paths.log_dir(),
        LogOptions {
            stderr: cfg!(debug_assertions),
        },
    )?;
    app.manage(LogGuard(guard));
    app.manage(paths);
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "DropVid started");
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        tracing::error!(%err, "tauri runtime error");
        eprintln!("DropVid failed to start: {err}");
        std::process::exit(1);
    }
}
