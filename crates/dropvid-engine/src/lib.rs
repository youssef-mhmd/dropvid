//! DropVid engine.
//!
//! Owns the managed yt-dlp and FFmpeg binaries, keeps them up to date from their
//! GitHub releases, and runs downloads. This crate must stay UI-agnostic: no Tauri
//! types here (see `CLAUDE.md`).
//!
//! Planned modules (see `docs/MILESTONES.md`):
//! - `tools`     — manifest, binary paths, per-OS asset names (M1)
//! - `updater`   — GitHub release check, download, SHA-256 verify, atomic swap (M1)
//! - `providers` — `Provider` trait and `YouTubeProvider` (M2)
//! - `jobs`      — yt-dlp process spawning, progress parsing, cancellation (M2)

pub mod error;
pub mod logging;
pub mod paths;

pub use error::{Error, Result};
pub use paths::Paths;

/// Version of the engine crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
