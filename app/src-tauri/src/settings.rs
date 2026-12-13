//! Settings for the UI: `get_settings`, `update_settings`, `pick_download_dir`,
//! `open_logs` (PRD §6.5, EN-8, NF-7). The file format lives in the engine.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use dropvid_engine::settings::Theme;
use dropvid_engine::{Engine, Settings};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub struct SettingsState {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsState {
    pub fn load(path: PathBuf) -> Self {
        let current = Mutex::new(Settings::load(&path));
        Self { path, current }
    }

    pub fn get(&self) -> Settings {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Applies settings that act immediately: concurrency (DL-6) and theme.
pub fn apply(app: &AppHandle, settings: &Settings) {
    app.state::<Engine>()
        .set_max_concurrent(settings.max_concurrent);
    let theme = match settings.theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    for window in app.webview_windows().values() {
        if let Err(err) = window.set_theme(theme) {
            tracing::warn!(%err, "couldn't set the window theme");
        }
    }
}

/// Settings plus what the UI needs to show for them.
#[derive(Debug, Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    /// The folder downloads actually go to (the chosen one or Downloads).
    effective_download_dir: Option<PathBuf>,
}

fn view(settings: Settings) -> SettingsView {
    SettingsView {
        effective_download_dir: settings.output_dir(),
        settings,
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, SettingsState>) -> SettingsView {
    view(state.get())
}

/// Saves the settings and applies them. Returns them as stored (clamped).
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, SettingsState>,
    settings: Settings,
) -> Result<SettingsView, String> {
    let settings = settings.normalized();
    settings
        .save(&state.path)
        .map_err(|e| format!("Couldn't save settings: {e}"))?;
    *state.lock() = settings.clone();
    apply(&app, &settings);
    tracing::info!(?settings, "settings saved");
    Ok(view(settings))
}

/// Native folder picker for the download folder. `None` if cancelled.
#[tauri::command]
pub async fn pick_download_dir(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let start = app.state::<SettingsState>().get().output_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Choose where DropVid saves videos");
        if let Some(dir) = start {
            dialog = dialog.set_directory(dir);
        }
        dialog
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
    })
    .await
    .map_err(|e| format!("Couldn't open the folder picker: {e}"))
}

/// Opens the log folder (NF-7).
#[tauri::command]
pub fn open_logs(app: AppHandle, engine: State<'_, Engine>) -> Result<(), String> {
    let dir = engine.paths().log_dir();
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Couldn't open the log folder: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `src/lib/engine.ts` (`Settings`) relies on this shape.
    #[test]
    fn settings_view_json_matches_ui_types() {
        let v = serde_json::to_value(view(Settings {
            download_dir: Some(PathBuf::from("videos")),
            ..Settings::default()
        }))
        .unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "download_dir": "videos", "quality": "best", "container": "mp4",
                "audio_format": "m4a", "max_concurrent": 2, "auto_start": true,
                "theme": "system", "effective_download_dir": "videos",
            })
        );
    }
}
