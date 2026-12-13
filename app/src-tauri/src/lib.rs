//! Tauri shell: wires the webview UI to `dropvid-engine` through commands and events.

mod app_update;
mod browse;
mod downloads;
mod settings;
mod updates;

use dropvid_engine::logging::{self, LogOptions};
use dropvid_engine::providers::Validation;
use dropvid_engine::{Engine, Paths};
use tauri::{Manager, State};

/// Keeps the log writer alive for the life of the app.
struct LogGuard(#[allow(dead_code)] logging::WorkerGuard);

/// Versions shown in the UI footer.
#[derive(serde::Serialize)]
struct AppInfo {
    app: &'static str,
    engine: &'static str,
    /// `windows`, `macos` or `linux`: the UI draws its own title bar on Windows.
    os: &'static str,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        app: env!("CARGO_PKG_VERSION"),
        engine: dropvid_engine::VERSION,
        os: std::env::consts::OS,
    }
}

/// [`Validation`] plus the user-facing message, so the UI and CLI word things the same.
#[derive(serde::Serialize)]
struct ValidationResponse {
    #[serde(flatten)]
    validation: Validation,
    message: String,
}

/// Is this dropped/pasted text a supported link? (PRD UI-4, UI-5, UI-6.) No network.
#[tauri::command]
fn validate_url(text: String, engine: State<'_, Engine>) -> ValidationResponse {
    // Drops can carry whole HTML fragments; nothing useful is that long.
    let text: String = text.chars().take(8192).collect();
    let validation = engine.validate(&text);
    tracing::debug!(result = ?validation, "validate_url");
    ValidationResponse {
        message: validation.message(),
        validation,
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
    let events = updates::event_sink(app.handle().clone());
    let settings_path = paths.settings_path();
    app.manage(Engine::with_update_events(paths, events)?);
    app.manage(downloads::Downloads::default());
    let settings = settings::SettingsState::load(settings_path);
    settings::apply(app.handle(), &settings.get());
    app.manage(settings);
    app.manage(app_update::AppUpdate::default());
    app_update::start_auto_checks(app.handle());
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "DropVid started");
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            app_info,
            validate_url,
            updates::engine_status,
            updates::engine_update,
            browse::list_collection,
            app_update::app_update_status,
            app_update::app_update_check,
            app_update::app_update_install,
            downloads::start_download,
            downloads::cancel_download,
            downloads::open_file,
            downloads::show_in_folder,
            settings::get_settings,
            settings::update_settings,
            settings::pick_download_dir,
            settings::open_logs,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            tracing::error!(%err, "tauri runtime error");
            eprintln!("DropVid failed to start: {err}");
            std::process::exit(1);
        }
    };
    app.run(|handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event
            && downloads::on_exit_requested(handle)
        {
            api.prevent_exit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use dropvid_engine::providers::Registry;

    fn response(text: &str) -> serde_json::Value {
        let validation = Registry::default().validate(text);
        serde_json::to_value(ValidationResponse {
            message: validation.message(),
            validation,
        })
        .unwrap()
    }

    /// The UI's `Validation` type in `src/lib/engine.ts` relies on this shape.
    #[test]
    fn validation_json_matches_ui_types() {
        assert_eq!(
            response("https://youtu.be/dQw4w9WgXcQ"),
            serde_json::json!({
                "result": "supported",
                "provider": "youtube",
                "provider_name": "YouTube",
                "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                "message": "YouTube video",
            })
        );
        assert_eq!(
            response("https://www.youtube.com/playlist?list=PL1"),
            serde_json::json!({
                "result": "collection",
                "provider": "youtube",
                "provider_name": "YouTube",
                "kind": "playlist",
                "url": "https://www.youtube.com/playlist?list=PL1",
                "tab": null,
                "message": "YouTube playlist",
            })
        );
        assert_eq!(
            response("https://www.youtube.com/@Some/shorts"),
            serde_json::json!({
                "result": "collection",
                "provider": "youtube",
                "provider_name": "YouTube",
                "kind": "channel",
                "url": "https://www.youtube.com/@Some",
                "tab": "shorts",
                "message": "YouTube channel",
            })
        );
        assert_eq!(
            response("https://www.youtube.com/@Some/live"),
            serde_json::json!({
                "result": "unsupported_kind",
                "provider_name": "YouTube",
                "kind": "live",
                "message": "YouTube live streams aren't supported yet",
            })
        );
        assert_eq!(
            response("https://vimeo.com/1"),
            serde_json::json!({
                "result": "unsupported_site",
                "host": "vimeo.com",
                "message": "vimeo.com isn't supported yet",
            })
        );
        assert_eq!(
            response("hi"),
            serde_json::json!({ "result": "not_a_link", "message": "That's not a link" })
        );
    }
}
