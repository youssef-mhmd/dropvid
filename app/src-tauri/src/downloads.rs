//! Downloads for the UI: `start_download`, `cancel_download`, `open_file`,
//! `show_in_folder` and the `download://*` events (PRD DL-1…DL-8).
//!
//! The engine stays free of Tauri types: this module turns each
//! [`JobEvent`] into a Tauri event (see [`route`]).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dropvid_engine::Engine;
use dropvid_engine::jobs::{
    AudioFormat, Container, Failure, JobEvent, JobHandle, Progress, Quality, Stage, VideoInfo,
    sanitize_file_name,
};
use dropvid_engine::providers::Validation;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;

use crate::settings::SettingsState;
use crate::updates;

/// How long app exit waits for cancelled jobs to stop their processes (NF-3).
const EXIT_GRACE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Downloads {
    jobs: Mutex<HashMap<u64, Job>>,
}

struct Job {
    cancel: CancellationToken,
    /// Set when the job finished with a file.
    path: Option<PathBuf>,
    running: bool,
}

impl Downloads {
    fn jobs(&self) -> MutexGuard<'_, HashMap<u64, Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn any_running(&self) -> bool {
        self.jobs().values().any(|j| j.running)
    }

    fn cancel_all(&self) {
        for job in self.jobs().values().filter(|j| j.running) {
            job.cancel.cancel();
        }
    }

    fn finished(&self, id: u64, path: Option<PathBuf>) {
        if let Some(job) = self.jobs().get_mut(&id) {
            job.running = false;
            job.path = path;
        }
    }

    fn file(&self, id: u64) -> Result<PathBuf, String> {
        self.jobs()
            .get(&id)
            .and_then(|j| j.path.clone())
            .ok_or_else(|| "That download has no file".to_owned())
    }
}

/// Returned by `start_download`; events for this job carry the same `id`.
#[derive(Debug, Serialize)]
pub struct Started {
    id: u64,
    /// The canonical link that is being downloaded.
    url: String,
    output_dir: PathBuf,
}

/// Payloads of the `download://*` events.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Payload {
    Progress {
        id: u64,
        stage: Stage,
        /// `None` when only the stage changed.
        progress: Option<Progress>,
    },
    Info {
        id: u64,
        info: VideoInfo,
    },
    Done {
        id: u64,
        path: PathBuf,
    },
    Error {
        id: u64,
        failure: Failure,
    },
    Cancelled {
        id: u64,
    },
}

/// Where a job event goes. `None` for the engine report, which becomes `engine://status`.
pub fn route(id: u64, event: JobEvent) -> Option<(&'static str, Payload)> {
    Some(match event {
        JobEvent::Stage { stage } => (
            "download://progress",
            Payload::Progress {
                id,
                stage,
                progress: None,
            },
        ),
        JobEvent::Progress { progress } => (
            "download://progress",
            Payload::Progress {
                id,
                stage: progress.stage,
                progress: Some(progress),
            },
        ),
        JobEvent::Info { info } => ("download://info", Payload::Info { id, info }),
        JobEvent::Done { path } => ("download://done", Payload::Done { id, path }),
        JobEvent::Failed { failure } => ("download://error", Payload::Error { id, failure }),
        JobEvent::Cancelled => ("download://cancelled", Payload::Cancelled { id }),
        JobEvent::Engine { .. } => return None,
    })
}

/// Per-download overrides of the saved quality and formats.
#[derive(Debug, Default, Deserialize)]
pub struct Choice {
    quality: Option<Quality>,
    container: Option<Container>,
    audio_format: Option<AudioFormat>,
    /// Save inside this folder of the output folder, e.g. a playlist's title
    /// (DL-9). Made safe as a single folder name; never a path.
    subfolder: Option<String>,
}

/// `base` plus `name` as one safe folder name; `base` if `name` is blank.
fn with_subfolder(base: PathBuf, name: Option<&str>) -> PathBuf {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => {
            let name: String = name.chars().take(150).collect();
            base.join(sanitize_file_name(&name))
        }
        None => base,
    }
}

/// Validates `text` again (the engine is the source of truth, UI-4) and queues a
/// download into the folder from the settings. `choice` overrides the saved
/// quality and formats for this one download.
/// Progress arrives as `download://*` events.
#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    engine: State<'_, Engine>,
    downloads: State<'_, Downloads>,
    settings: State<'_, SettingsState>,
    text: String,
    choice: Option<Choice>,
) -> Result<Started, String> {
    let text: String = text.chars().take(8192).collect();
    let url = match engine.validate(&text) {
        Validation::Supported(url) => url,
        other => return Err(other.message()),
    };
    let settings = settings.get();
    let choice = choice.unwrap_or_default();
    // Audio-only downloads go to the audio folder.
    let quality = choice.quality.unwrap_or(settings.quality);
    let output_dir = settings
        .output_dir_for(quality)
        .ok_or_else(|| "Couldn't find your Downloads folder — choose one in Settings".to_owned())?;
    let output_dir = with_subfolder(output_dir, choice.subfolder.as_deref());
    let mut options = settings.download_options(&output_dir);
    options.quality = quality;
    if let Some(c) = choice.container {
        options.container = c;
    }
    if let Some(a) = choice.audio_format {
        options.audio_format = a;
    }

    let canonical = url.url().to_string();
    let handle = engine.download(url, options);
    let id = handle.id().0;
    downloads.jobs().insert(
        id,
        Job {
            cancel: handle.cancel_token(),
            path: None,
            running: true,
        },
    );
    tracing::info!(id, url = %canonical, "download started");
    tauri::async_runtime::spawn(forward(app, id, handle));
    Ok(Started {
        id,
        url: canonical,
        output_dir,
    })
}

/// Sends a job's events to the UI until it ends.
async fn forward(app: AppHandle, id: u64, mut handle: JobHandle) {
    let mut path = None;
    while let Some(event) = handle.next_event().await {
        if let JobEvent::Engine { report } = &event {
            let engine = app.state::<Engine>();
            updates::emit_report(&app, &engine, report.clone());
            continue;
        }
        if let JobEvent::Done { path: p } = &event {
            path = Some(p.clone());
        }
        let terminal = event.is_terminal();
        if let Some((name, payload)) = route(id, event)
            && let Err(err) = app.emit(name, payload)
        {
            tracing::warn!(%err, "couldn't emit {name}");
        }
        if terminal {
            break;
        }
    }
    app.state::<Downloads>().finished(id, path);
}

/// Stops a download and deletes its partial files (DL-6). Unknown ids are ignored.
#[tauri::command]
pub fn cancel_download(downloads: State<'_, Downloads>, id: u64) {
    if let Some(job) = downloads.jobs().get(&id) {
        job.cancel.cancel();
    }
}

/// Opens a finished download with the default app (DL-8). Only files DropVid
/// downloaded in this session can be opened, by job id.
#[tauri::command]
pub fn open_file(app: AppHandle, downloads: State<'_, Downloads>, id: u64) -> Result<(), String> {
    let path = downloads.file(id)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Couldn't open the file: {e}"))
}

/// Shows a finished download in the file manager (DL-8).
#[tauri::command]
pub fn show_in_folder(
    app: AppHandle,
    downloads: State<'_, Downloads>,
    id: u64,
) -> Result<(), String> {
    let path = downloads.file(id)?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|e| format!("Couldn't show the file: {e}"))
}

/// Cancels every running download and waits (up to [`EXIT_GRACE`]) for their
/// processes to stop and their partial files to go — before an app update.
pub async fn stop_all(app: &AppHandle) {
    let downloads = app.state::<Downloads>();
    if !downloads.any_running() {
        return;
    }
    downloads.cancel_all();
    let deadline = tokio::time::Instant::now() + EXIT_GRACE;
    while downloads.any_running() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// On exit, cancel running jobs and give them a moment to kill yt-dlp/FFmpeg and
/// delete partial files before the process ends (NF-3). Returns true if exit was
/// deferred; the app exits again once the jobs have stopped.
pub fn on_exit_requested(app: &AppHandle) -> bool {
    let downloads = app.state::<Downloads>();
    if !downloads.any_running() {
        return false;
    }
    tracing::info!("exit requested: cancelling running downloads");
    downloads.cancel_all();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let deadline = tokio::time::Instant::now() + EXIT_GRACE;
        while app.state::<Downloads>().any_running() && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // Mark everything stopped so this exit isn't deferred again.
        for job in app.state::<Downloads>().jobs().values_mut() {
            job.running = false;
        }
        app.exit(0);
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use dropvid_engine::jobs::FailureKind;
    use serde_json::json;

    fn routed(event: JobEvent) -> (&'static str, serde_json::Value) {
        let (name, payload) = route(7, event).unwrap();
        (name, serde_json::to_value(payload).unwrap())
    }

    /// `src/lib/engine.ts` (`DownloadEvents`) relies on these names and shapes.
    #[test]
    fn job_events_map_to_ui_events() {
        assert_eq!(
            routed(JobEvent::Stage {
                stage: Stage::CheckingUpdates
            }),
            (
                "download://progress",
                json!({ "id": 7, "stage": "checking_updates", "progress": null })
            )
        );
        let progress = Progress {
            stage: Stage::DownloadingVideo,
            percent: Some(50.0),
            downloaded_bytes: 10,
            total_bytes: Some(20),
            speed: Some(1.5),
            eta: Some(3),
        };
        assert_eq!(
            routed(JobEvent::Progress { progress }),
            (
                "download://progress",
                json!({ "id": 7, "stage": "downloading_video", "progress": {
                    "stage": "downloading_video", "percent": 50.0, "downloaded_bytes": 10,
                    "total_bytes": 20, "speed": 1.5, "eta": 3,
                }})
            )
        );
        let (name, info) = routed(JobEvent::Info {
            info: VideoInfo {
                title: Some("T".into()),
                duration: Some(61.0),
                ..VideoInfo::default()
            },
        });
        assert_eq!(name, "download://info");
        assert_eq!(info["id"], 7);
        assert_eq!(info["info"]["title"], "T");
        assert_eq!(info["info"]["duration"], 61.0);
        assert_eq!(
            routed(JobEvent::Done {
                path: PathBuf::from("v.mp4")
            }),
            ("download://done", json!({ "id": 7, "path": "v.mp4" }))
        );
        assert_eq!(
            routed(JobEvent::Failed {
                failure: Failure {
                    kind: FailureKind::Download,
                    message: "Video unavailable".into(),
                    details: Some("ERROR: …".into()),
                }
            }),
            (
                "download://error",
                json!({ "id": 7, "failure": {
                    "kind": "download", "message": "Video unavailable", "details": "ERROR: …",
                }})
            )
        );
        assert_eq!(
            routed(JobEvent::Cancelled),
            ("download://cancelled", json!({ "id": 7 }))
        );
    }

    #[test]
    fn subfolders_stay_inside_the_output_folder() {
        let base = PathBuf::from("out");
        assert_eq!(with_subfolder(base.clone(), None), base);
        assert_eq!(with_subfolder(base.clone(), Some("  ")), base);
        assert_eq!(
            with_subfolder(base.clone(), Some("My mix: 2026")),
            base.join("My mix_ 2026")
        );
        for evil in ["..", "../x", "a/b", "a\\b", "C:\\x", "/etc"] {
            let dir = with_subfolder(base.clone(), Some(evil));
            assert_eq!(dir.parent(), Some(base.as_path()), "{evil}");
            assert_ne!(dir.file_name().unwrap(), "..", "{evil}");
        }
    }

    #[test]
    fn engine_report_is_not_a_download_event() {
        let report = dropvid_engine::updater::UpdateReport { tools: vec![] };
        assert!(route(7, JobEvent::Engine { report }).is_none());
    }
}
