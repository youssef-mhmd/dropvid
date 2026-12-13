//! DropVid updating itself from its GitHub releases (PRD EN-11).
//!
//! Uses Tauri's updater: `latest.json` from the latest (non-pre-release) GitHub
//! release, installers signed with DropVid's updater key and checked against the
//! public key in `tauri.conf.json` before anything is installed. This is separate
//! from the engine's yt-dlp/FFmpeg updates (EN-1…EN-8).
//!
//! Flow: check → download in the background → `Ready` → the user restarts (or
//! the sidebar button does it). Installing stops running downloads first.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::downloads;
use crate::settings::SettingsState;

/// First automatic check, after start-up has settled.
const FIRST_CHECK: Duration = Duration::from_secs(10);
/// Later automatic checks while the app stays open.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Where the app update is; sent as `app-update://status`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Checking,
    UpToDate,
    Downloading {
        version: String,
        downloaded: u64,
        total: Option<u64>,
    },
    /// Downloaded and verified; installs on restart.
    Ready {
        version: String,
        notes: Option<String>,
    },
    Installing {
        version: String,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    /// This app's version.
    current: &'static str,
    #[serde(flatten)]
    phase: Phase,
}

struct Inner {
    phase: Phase,
    /// The update and its downloaded installer, once `Ready`.
    pending: Option<(Update, Vec<u8>)>,
}

pub struct AppUpdate {
    inner: Mutex<Inner>,
}

impl Default for AppUpdate {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                phase: Phase::Idle,
                pending: None,
            }),
        }
    }
}

impl AppUpdate {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn status(&self) -> Status {
        Status {
            current: env!("CARGO_PKG_VERSION"),
            phase: self.lock().phase.clone(),
        }
    }

    /// Claims the right to check: false while a check, download or install is
    /// running or an update is already waiting.
    fn begin_check(&self) -> bool {
        let mut inner = self.lock();
        let busy = matches!(
            inner.phase,
            Phase::Checking
                | Phase::Downloading { .. }
                | Phase::Ready { .. }
                | Phase::Installing { .. }
        );
        if !busy {
            inner.phase = Phase::Checking;
        }
        !busy
    }
}

fn set(app: &AppHandle, phase: Phase) {
    app.state::<AppUpdate>().lock().phase = phase;
    emit(app);
}

fn emit(app: &AppHandle) {
    let status = app.state::<AppUpdate>().status();
    if let Err(err) = app.emit("app-update://status", status) {
        tracing::warn!(%err, "couldn't emit app-update://status");
    }
}

/// Checks GitHub and, if there's a newer release, downloads it. `quiet`
/// (automatic checks) keeps failures out of the UI: they're only logged.
async fn check_and_download(app: AppHandle, quiet: bool) {
    if !app.state::<AppUpdate>().begin_check() {
        return;
    }
    emit(&app);
    let fail = |app: &AppHandle, err: String| {
        tracing::warn!(%err, "app update failed");
        set(
            app,
            if quiet {
                Phase::Idle
            } else {
                Phase::Failed {
                    message: "Couldn't check for DropVid updates — try again later".into(),
                }
            },
        );
    };

    let update = match app.updater().map_err(|e| e.to_string()) {
        Ok(updater) => updater.check().await.map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    let update = match update {
        Ok(Some(update)) => update,
        Ok(None) => {
            tracing::info!("DropVid is up to date");
            set(&app, Phase::UpToDate);
            return;
        }
        Err(err) => return fail(&app, err),
    };

    let version = update.version.clone();
    tracing::info!(%version, "DropVid update found; downloading");
    set(
        &app,
        Phase::Downloading {
            version: version.clone(),
            downloaded: 0,
            total: None,
        },
    );
    let mut downloaded = 0u64;
    let mut last_emit = std::time::Instant::now();
    let progress_app = app.clone();
    let progress_version = version.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                if last_emit.elapsed() >= Duration::from_millis(250) {
                    last_emit = std::time::Instant::now();
                    set(
                        &progress_app,
                        Phase::Downloading {
                            version: progress_version.clone(),
                            downloaded,
                            total,
                        },
                    );
                }
            },
            || {},
        )
        .await;
    match bytes {
        Ok(bytes) => {
            tracing::info!(%version, "DropVid update downloaded and verified");
            let notes = update.body.clone().filter(|b| !b.trim().is_empty());
            {
                let state = app.state::<AppUpdate>();
                let mut inner = state.lock();
                inner.pending = Some((update, bytes));
                inner.phase = Phase::Ready { version, notes };
            }
            emit(&app);
        }
        Err(err) => fail(&app, err.to_string()),
    }
}

/// Starts the automatic checks (release builds, when the setting is on).
pub fn start_auto_checks(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if app.state::<SettingsState>().get().auto_update {
                check_and_download(app.clone(), true).await;
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

#[tauri::command]
pub fn app_update_status(state: State<'_, AppUpdate>) -> Status {
    state.status()
}

/// "Check for updates" in Settings: checks now and downloads what it finds.
/// Progress and the result arrive as `app-update://status`.
#[tauri::command]
pub async fn app_update_check(app: AppHandle) -> Status {
    check_and_download(app.clone(), false).await;
    app.state::<AppUpdate>().status()
}

/// Installs the downloaded update and restarts DropVid. Running downloads are
/// cancelled first, as on exit (NF-3).
#[tauri::command]
pub async fn app_update_install(app: AppHandle) -> Result<(), String> {
    let pending = {
        let state = app.state::<AppUpdate>();
        let mut inner = state.lock();
        let pending = inner.pending.take();
        if let Some((update, _)) = &pending {
            inner.phase = Phase::Installing {
                version: update.version.clone(),
            };
        }
        pending
    };
    let Some((update, bytes)) = pending else {
        return Err("No update is ready to install".into());
    };
    emit(&app);
    downloads::stop_all(&app).await;
    tracing::info!(version = %update.version, "installing DropVid update");
    if let Err(err) = update.install(bytes) {
        tracing::error!(%err, "installing the update failed");
        set(
            &app,
            Phase::Failed {
                message: "Couldn't install the update — try again, or download it from GitHub"
                    .into(),
            },
        );
        return Err(err.to_string());
    }
    // Windows: the installer has taken over and this process is exiting.
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `src/lib/engine.ts` (`AppUpdateStatus`) relies on these shapes.
    #[test]
    fn status_json_matches_ui_types() {
        let status = |phase| {
            serde_json::to_value(Status {
                current: "0.5.0",
                phase,
            })
            .unwrap()
        };
        assert_eq!(
            status(Phase::Idle),
            json!({ "current": "0.5.0", "state": "idle" })
        );
        assert_eq!(
            status(Phase::Downloading {
                version: "0.6.0".into(),
                downloaded: 10,
                total: Some(20)
            }),
            json!({ "current": "0.5.0", "state": "downloading", "version": "0.6.0",
                    "downloaded": 10, "total": 20 })
        );
        assert_eq!(
            status(Phase::Ready {
                version: "0.6.0".into(),
                notes: None
            }),
            json!({ "current": "0.5.0", "state": "ready", "version": "0.6.0", "notes": null })
        );
        assert_eq!(
            status(Phase::Failed {
                message: "m".into()
            }),
            json!({ "current": "0.5.0", "state": "failed", "message": "m" })
        );
    }

    #[test]
    fn only_one_check_at_a_time() {
        let u = AppUpdate::default();
        assert!(u.begin_check());
        assert!(!u.begin_check(), "a check is running");
        u.lock().phase = Phase::Ready {
            version: "1".into(),
            notes: None,
        };
        assert!(!u.begin_check(), "an update is waiting");
        u.lock().phase = Phase::Failed {
            message: "m".into(),
        };
        assert!(u.begin_check());
    }
}
