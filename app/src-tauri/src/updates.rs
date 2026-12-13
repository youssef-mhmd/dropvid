//! Engine status and updates for the UI: `engine_status`, `engine_update` and the
//! `engine://status` event (PRD EN-5, EN-7, EN-8).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dropvid_engine::Engine;
use dropvid_engine::updater::{EngineStatus, EventSink, UpdateEvent, UpdateReport};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

pub const STATUS_EVENT: &str = "engine://status";

/// Byte-progress events come once per network chunk; the UI needs ~10 a second.
const DOWNLOAD_EVENT_INTERVAL: Duration = Duration::from_millis(100);

/// Payload of `engine://status`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StatusEvent {
    /// A check or install step is under way.
    Activity { event: UpdateEvent },
    /// A check finished (first run, "Check now", or the one before a download).
    Report {
        report: UpdateReport,
        status: EngineStatus,
    },
}

/// Forwards the engine's update progress to the UI as `engine://status`.
pub fn event_sink(app: AppHandle) -> EventSink {
    let last_download = Mutex::new(None::<Instant>);
    Arc::new(move |event: UpdateEvent| {
        if let UpdateEvent::Downloading {
            downloaded, total, ..
        } = &event
        {
            let finished = total.is_some_and(|t| *downloaded >= t);
            let mut last = last_download.lock().unwrap_or_else(PoisonError::into_inner);
            let now = Instant::now();
            if !finished && last.is_some_and(|t| now - t < DOWNLOAD_EVENT_INTERVAL) {
                return;
            }
            *last = Some(now);
        }
        emit(&app, StatusEvent::Activity { event });
    })
}

pub fn emit(app: &AppHandle, event: StatusEvent) {
    if let Err(err) = app.emit(STATUS_EVENT, event) {
        tracing::warn!(%err, "couldn't emit {STATUS_EVENT}");
    }
}

/// Emits the result of a check together with what is now installed.
pub fn emit_report(app: &AppHandle, engine: &Engine, report: UpdateReport) {
    emit(
        app,
        StatusEvent::Report {
            report,
            status: engine.status(),
        },
    );
}

/// What's installed, without network.
#[tauri::command]
pub fn engine_status(engine: State<'_, Engine>) -> EngineStatus {
    engine.status()
}

/// Checks GitHub and installs updates now (first run, "Check now"). Fail-open: only
/// errors when nothing could be installed at all (EN-5).
#[tauri::command]
pub async fn engine_update(
    app: AppHandle,
    engine: State<'_, Engine>,
) -> Result<UpdateReport, String> {
    match engine.check_updates().await {
        Ok(report) => {
            emit_report(&app, &engine, report.clone());
            Ok(report)
        }
        Err(err) => {
            tracing::warn!(%err, "engine update failed");
            Err(engine_error_message(&err))
        }
    }
}

/// One line for the user; the full error is in the log.
fn engine_error_message(err: &dropvid_engine::Error) -> String {
    match err {
        dropvid_engine::Error::ToolMissing { .. } => {
            "Couldn't install the engine — check your connection".to_owned()
        }
        other => format!("Couldn't install the engine: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dropvid_engine::tools::ToolId;
    use dropvid_engine::updater::{ToolOutcome, ToolReport, ToolStatus};

    /// `src/lib/engine.ts` (`EngineEvent`) relies on these shapes.
    #[test]
    fn status_event_json_matches_ui_types() {
        let activity = StatusEvent::Activity {
            event: UpdateEvent::Downloading {
                tool: ToolId::YtDlp,
                asset: "yt-dlp.exe".into(),
                downloaded: 5,
                total: Some(10),
            },
        };
        assert_eq!(
            serde_json::to_value(activity).unwrap(),
            serde_json::json!({
                "type": "activity",
                "event": {
                    "kind": "downloading", "tool": "yt-dlp", "asset": "yt-dlp.exe",
                    "downloaded": 5, "total": 10,
                },
            })
        );
        let report = StatusEvent::Report {
            report: UpdateReport {
                tools: vec![ToolReport {
                    tool: ToolId::Ffmpeg,
                    outcome: ToolOutcome::CheckFailed {
                        version: "N-1".into(),
                        reason: "offline".into(),
                    },
                }],
            },
            status: EngineStatus {
                ready: true,
                tools: vec![ToolStatus {
                    tool: ToolId::Ffmpeg,
                    version: Some("N-1".into()),
                }],
            },
        };
        assert_eq!(
            serde_json::to_value(report).unwrap(),
            serde_json::json!({
                "type": "report",
                "report": { "tools": [
                    { "tool": "ffmpeg", "status": "check_failed", "version": "N-1", "reason": "offline" },
                ]},
                "status": { "ready": true, "tools": [{ "tool": "ffmpeg", "version": "N-1" }] },
            })
        );
    }
}
