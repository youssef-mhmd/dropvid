//! DropVid engine.
//!
//! Owns the managed yt-dlp and FFmpeg binaries, keeps them up to date from their
//! GitHub releases, and runs downloads. This crate must stay UI-agnostic: no Tauri
//! types here (see `CLAUDE.md`).
//!
//! - [`tools`]   — tool catalog (which asset per platform), `manifest.json`, version dirs, leases
//! - [`updater`] — release check, download, SHA-256 verify, install, single-flight (PRD §6.3)
//! - `providers` — `Provider` trait and `YouTubeProvider` (M2)
//! - `jobs`      — yt-dlp process spawning, progress parsing, cancellation (M2)

pub mod error;
pub mod logging;
pub mod paths;
pub mod platform;
pub mod tools;
pub mod updater;

pub use error::{Error, Result};
pub use paths::Paths;
pub use platform::Platform;

/// Version of the engine crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `User-Agent` sent on every request (PRD EN-4). No personal data.
pub(crate) fn user_agent() -> String {
    format!("DropVid/{VERSION}")
}
