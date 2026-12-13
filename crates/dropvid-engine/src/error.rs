use std::path::PathBuf;

use crate::tools::ToolId;

/// Errors returned by the engine.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The OS did not report a home/data directory for the current user.
    #[error("could not determine the application data directory")]
    NoDataDir,

    /// A filesystem operation failed.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// The global logger could not be installed.
    #[error("failed to initialise logging: {0}")]
    Logging(String),

    /// yt-dlp/FFmpeg builds are not available for this OS/CPU.
    #[error("unsupported platform: {os}/{arch}")]
    UnsupportedPlatform {
        os: &'static str,
        arch: &'static str,
    },

    /// The request could not be completed (DNS, TLS, timeout, connection reset…).
    #[error("network error for {url}: {reason}")]
    Network { url: String, reason: String },

    /// The server answered with an unexpected HTTP status.
    #[error("HTTP {status} from {url}")]
    HttpStatus { url: String, status: u16 },

    /// A URL that is not HTTPS or not on the allow-list (PRD NF-4).
    #[error("refusing to contact disallowed URL: {0}")]
    DisallowedUrl(String),

    /// The release metadata did not look like a GitHub release.
    #[error("unexpected release data: {0}")]
    BadRelease(String),

    /// The release's checksum file has no entry for the asset we need.
    #[error("no checksum published for {asset}")]
    ChecksumMissing { asset: String },

    /// A downloaded file did not match its published SHA-256 (PRD EN-3).
    #[error("checksum mismatch for {asset}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        asset: String,
        expected: String,
        actual: String,
    },

    /// A downloaded archive could not be unpacked.
    #[error("could not extract {asset}: {reason}")]
    Archive { asset: String, reason: String },

    /// A tool is not installed and could not be installed now (PRD EN-5).
    #[error("{tool} is not installed and could not be installed: {reason}")]
    ToolMissing { tool: ToolId, reason: String },

    /// `manifest.json` could not be written.
    #[error("could not write the tool manifest: {0}")]
    Manifest(String),

    #[error("could not write the settings: {0}")]
    Settings(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Network error with the whole cause chain in the message (reqwest's own
    /// `Display` hides the cause, e.g. *why* a redirect was refused).
    pub(crate) fn network(url: impl ToString, err: &(dyn std::error::Error + 'static)) -> Self {
        let mut reason = err.to_string();
        let mut source = err.source();
        while let Some(s) = source {
            let msg = s.to_string();
            if !reason.contains(&msg) {
                reason.push_str(": ");
                reason.push_str(&msg);
            }
            source = s.source();
        }
        Self::Network {
            url: url.to_string(),
            reason,
        }
    }

    pub(crate) fn archive(asset: &str, reason: impl ToString) -> Self {
        Self::Archive {
            asset: asset.to_owned(),
            reason: reason.to_string(),
        }
    }
}
