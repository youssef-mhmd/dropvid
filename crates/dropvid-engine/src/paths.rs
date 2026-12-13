//! Locations of DropVid's files on disk (PRD EN-1, NF-7).

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::{Error, Result};

/// Directories used by DropVid.
///
/// ```text
/// <data_dir>/bin/   managed yt-dlp, ffmpeg, ffprobe + manifest.json
/// <data_dir>/logs/  rotating log files
/// <config_dir>/     settings
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    data_dir: PathBuf,
    config_dir: PathBuf,
}

impl Paths {
    /// Platform-standard locations for the current user
    /// (e.g. `~/.local/share/dropvid` on Linux, `%APPDATA%\DropVid\DropVid\data` on Windows).
    pub fn from_os() -> Result<Self> {
        let dirs = ProjectDirs::from("com", "DropVid", "DropVid").ok_or(Error::NoDataDir)?;
        Ok(Self {
            data_dir: dirs.data_dir().to_path_buf(),
            config_dir: dirs.config_dir().to_path_buf(),
        })
    }

    /// All files under a single root directory. Used by tests and portable setups.
    pub fn under(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        Self {
            data_dir: root.join("data"),
            config_dir: root.join("config"),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Where the managed tool binaries and their manifest live.
    pub fn bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    /// `manifest.json` describing the installed tools.
    pub fn manifest_path(&self) -> PathBuf {
        self.bin_dir().join("manifest.json")
    }

    /// Scratch space for downloads; on the same volume as `bin/` so installs can rename.
    pub fn staging_dir(&self) -> PathBuf {
        self.bin_dir().join(".staging")
    }

    /// yt-dlp's cache (YouTube signature data), kept inside DropVid's data dir.
    pub fn ytdlp_cache_dir(&self) -> PathBuf {
        self.data_dir.join("cache").join("yt-dlp")
    }

    /// `settings.json` (PRD §6.5).
    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn log_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// Creates every directory if missing.
    pub fn ensure_exist(&self) -> Result<()> {
        for dir in [
            self.data_dir.clone(),
            self.config_dir.clone(),
            self.bin_dir(),
            self.log_dir(),
        ] {
            std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        }
        Ok(())
    }
}

/// The user's Downloads folder, or their home directory if there isn't one (PRD §6.5).
pub fn default_download_dir() -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    Some(
        dirs.download_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| dirs.home_dir().to_path_buf()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_root_layout() {
        let paths = Paths::under("/tmp/dv");
        assert_eq!(paths.bin_dir(), Path::new("/tmp/dv/data/bin"));
        assert_eq!(paths.log_dir(), Path::new("/tmp/dv/data/logs"));
        assert_eq!(paths.config_dir(), Path::new("/tmp/dv/config"));
    }

    #[test]
    fn ensure_exist_creates_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure_exist().unwrap();
        assert!(paths.bin_dir().is_dir());
        assert!(paths.log_dir().is_dir());
        assert!(paths.config_dir().is_dir());
        // Idempotent.
        paths.ensure_exist().unwrap();
    }
}
