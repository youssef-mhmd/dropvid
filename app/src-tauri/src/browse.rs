//! Browsing playlists and channels for the UI: `list_collection` (PRD DL-9,
//! DL-10). Picked videos are then queued one by one with `start_download`.

use dropvid_engine::Engine;
use dropvid_engine::collections::{DEFAULT_PAGE, Page};
use dropvid_engine::jobs::{Failure, FailureKind};
use dropvid_engine::providers::{ChannelTab, Validation};
use tauri::{AppHandle, State};

use crate::updates;

/// One page of the playlist or channel in `text` (validated again here: the
/// engine is the source of truth, UI-4). `tab` picks a channel's list; `start`
/// is 1-based. Rejects with a [`Failure`].
#[tauri::command]
pub async fn list_collection(
    app: AppHandle,
    engine: State<'_, Engine>,
    text: String,
    tab: Option<ChannelTab>,
    start: Option<usize>,
    count: Option<usize>,
) -> Result<Page, Failure> {
    let text: String = text.chars().take(8192).collect();
    let collection = match engine.validate(&text) {
        Validation::Collection(c) => c,
        other => {
            return Err(Failure {
                kind: FailureKind::Unsupported,
                message: other.message(),
                details: None,
            });
        }
    };
    let start = start.unwrap_or(1);
    tracing::info!(url = %collection.url(), ?tab, start, "listing");
    let listed = engine
        .list(&collection, tab, start, count.unwrap_or(DEFAULT_PAGE))
        .await?;
    updates::emit_report(&app, &engine, listed.report);
    Ok(listed.page)
}
