//! Logging to a rotating file in the app data dir (PRD NF-7).

use std::path::Path;

pub use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt;
use tracing_subscriber::prelude::*;

use crate::{Error, Result};

/// Log files are named `dropvid.<date>.log`.
pub const LOG_FILE_PREFIX: &str = "dropvid";
/// Number of daily log files kept before the oldest is deleted.
pub const MAX_LOG_FILES: usize = 7;

/// Options for [`init`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LogOptions {
    /// Also write human-readable logs to stderr (CLI and dev builds).
    pub stderr: bool,
}

/// Installs the global `tracing` subscriber writing to daily-rotated files in `log_dir`.
///
/// The level comes from `RUST_LOG` and defaults to `info`. Keep the returned guard
/// alive for the life of the program; dropping it flushes and stops the file writer.
pub fn init(log_dir: &Path, opts: LogOptions) -> Result<WorkerGuard> {
    std::fs::create_dir_all(log_dir).map_err(|e| Error::io(log_dir, e))?;

    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE_PREFIX)
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(log_dir)
        .map_err(|e| Error::Logging(e.to_string()))?;
    let (file_writer, guard) = tracing_appender::non_blocking(appender);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let file_layer = fmt::layer().with_ansi(false).with_writer(file_writer);
    let stderr_layer = opts
        .stderr
        .then(|| fmt::layer().with_writer(std::io::stderr));

    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .try_init()
        .map_err(|e| Error::Logging(e.to_string()))?;

    Ok(guard)
}
