//! The managed tools: what to download for each platform, what is installed, and where.

mod catalog;
mod manifest;
mod store;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use catalog::{Archive, AssetSpec, FileSpec, Release, ToolSource, catalog};
pub use manifest::{InstalledAsset, InstalledTool, Manifest};
pub(crate) use store::is_safe_name as is_safe_file_name;
pub use store::{ToolLease, ToolStore};

/// A tool DropVid manages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ToolId {
    #[serde(rename = "yt-dlp")]
    YtDlp,
    #[serde(rename = "ffmpeg")]
    Ffmpeg,
}

impl ToolId {
    pub const ALL: [ToolId; 2] = [ToolId::YtDlp, ToolId::Ffmpeg];

    /// Stable name, also used as the directory name under `bin/`.
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolId::YtDlp => "yt-dlp",
            ToolId::Ffmpeg => "ffmpeg",
        }
    }
}

impl fmt::Display for ToolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
