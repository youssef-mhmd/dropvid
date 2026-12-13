//! The user's settings (PRD §6.5), stored as JSON in the config directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::jobs::queue::{DEFAULT_CONCURRENT, MAX_CONCURRENT, MIN_CONCURRENT};
use crate::jobs::{AudioFormat, Container, DownloadOptions, Quality};
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Every field has a default, so older or partial files still load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where downloads go; `None` = the OS Downloads folder.
    pub download_dir: Option<PathBuf>,
    pub quality: Quality,
    pub container: Container,
    pub audio_format: AudioFormat,
    /// Downloads running at once, 1–4 (DL-6).
    pub max_concurrent: usize,
    /// Start a dropped link right away; off = choose quality first (DL-2).
    pub auto_start: bool,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: None,
            quality: Quality::default(),
            container: Container::default(),
            audio_format: AudioFormat::default(),
            max_concurrent: DEFAULT_CONCURRENT,
            auto_start: true,
            theme: Theme::default(),
        }
    }
}

impl Settings {
    /// Reads the settings. A missing file gives the defaults; an unreadable or
    /// corrupt one is logged and replaced by the defaults (never fatal).
    pub fn load(path: &Path) -> Self {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "cannot read settings; using defaults");
                return Self::default();
            }
        };
        match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) => s.normalized(),
            Err(e) => {
                tracing::warn!(error = %e, "corrupt settings; using defaults");
                Self::default()
            }
        }
    }

    /// Writes the settings atomically.
    pub fn save(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(&self.clone().normalized())
            .map_err(|e| Error::Settings(e.to_string()))?;
        crate::fsutil::write_atomic(path, &json)
    }

    /// Values brought into range: concurrency clamped to 1–4, an empty
    /// download folder treated as "not set".
    pub fn normalized(mut self) -> Self {
        self.max_concurrent = self.max_concurrent.clamp(MIN_CONCURRENT, MAX_CONCURRENT);
        if self
            .download_dir
            .as_ref()
            .is_some_and(|d| d.as_os_str().is_empty())
        {
            self.download_dir = None;
        }
        self
    }

    /// The folder downloads go to: the chosen one, else the OS Downloads folder.
    pub fn output_dir(&self) -> Option<PathBuf> {
        self.download_dir
            .clone()
            .or_else(crate::paths::default_download_dir)
    }

    /// Download options from these settings, into `output_dir`.
    pub fn download_options(&self, output_dir: impl Into<PathBuf>) -> DownloadOptions {
        let mut o = DownloadOptions::new(output_dir);
        o.quality = self.quality;
        o.container = self.container;
        o.audio_format = self.audio_format;
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_corrupt_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn round_trips_and_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cfg").join("settings.json");
        let s = Settings {
            download_dir: Some(dir.path().join("videos")),
            quality: Quality::P720,
            container: Container::Mkv,
            audio_format: AudioFormat::Mp3,
            max_concurrent: 3,
            auto_start: false,
            theme: Theme::Dark,
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        // No temp files left behind.
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
    }

    #[test]
    fn partial_file_fills_in_defaults_and_clamps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"quality": "1080p", "max_concurrent": 9, "download_dir": "", "unknown": 1}"#,
        )
        .unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.quality, Quality::P1080);
        assert_eq!(s.max_concurrent, 4);
        assert_eq!(s.download_dir, None);
        assert!(s.auto_start);
        assert_eq!(s.theme, Theme::System);
    }

    #[test]
    fn json_shape_for_the_ui() {
        let v = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "download_dir": null, "quality": "best", "container": "mp4",
                "audio_format": "m4a", "max_concurrent": 2, "auto_start": true,
                "theme": "system",
            })
        );
    }
}
