//! The user's settings (PRD §6.5), stored as JSON in the config directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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

/// Every field has a default, so older or partial files still load. Unknown
/// keys (such as `max_concurrent` from before v0.6) are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where videos go; `None` = the OS Downloads folder.
    pub download_dir: Option<PathBuf>,
    /// Where audio-only downloads go; `None` = the video folder.
    pub audio_dir: Option<PathBuf>,
    pub quality: Quality,
    pub container: Container,
    pub audio_format: AudioFormat,
    /// Start a dropped link right away; off = choose quality first (DL-2).
    pub auto_start: bool,
    pub theme: Theme,
    /// Install new DropVid releases by itself (EN-11).
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: None,
            audio_dir: None,
            quality: Quality::default(),
            container: Container::default(),
            audio_format: AudioFormat::default(),
            auto_start: true,
            theme: Theme::default(),
            auto_update: true,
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

    /// Empty folders are treated as "not set".
    pub fn normalized(mut self) -> Self {
        for dir in [&mut self.download_dir, &mut self.audio_dir] {
            if dir.as_ref().is_some_and(|d| d.as_os_str().is_empty()) {
                *dir = None;
            }
        }
        self
    }

    /// The folder videos go to: the chosen one, else the OS Downloads folder.
    pub fn output_dir(&self) -> Option<PathBuf> {
        self.download_dir
            .clone()
            .or_else(crate::paths::default_download_dir)
    }

    /// The folder audio-only downloads go to: the chosen one, else the video folder.
    pub fn audio_output_dir(&self) -> Option<PathBuf> {
        self.audio_dir.clone().or_else(|| self.output_dir())
    }

    /// The folder for a download of this quality.
    pub fn output_dir_for(&self, quality: Quality) -> Option<PathBuf> {
        if quality == Quality::AudioOnly {
            self.audio_output_dir()
        } else {
            self.output_dir()
        }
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
            audio_dir: Some(dir.path().join("music")),
            quality: Quality::P720,
            container: Container::Mkv,
            audio_format: AudioFormat::Mp3,
            auto_start: false,
            theme: Theme::Dark,
            auto_update: false,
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
    fn partial_or_old_file_fills_in_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // `max_concurrent` was a setting before v0.6; it's ignored now.
        std::fs::write(
            &path,
            r#"{"quality": "1080p", "max_concurrent": 9, "download_dir": "", "audio_dir": "", "unknown": 1}"#,
        )
        .unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.quality, Quality::P1080);
        assert_eq!(s.download_dir, None);
        assert_eq!(s.audio_dir, None);
        assert!(s.auto_start);
        assert_eq!(s.theme, Theme::System);
        assert!(s.auto_update);
    }

    #[test]
    fn json_shape_for_the_ui() {
        let v = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "download_dir": null, "audio_dir": null, "quality": "best",
                "container": "mp4", "audio_format": "m4a", "auto_start": true,
                "theme": "system", "auto_update": true,
            })
        );
    }

    #[test]
    fn audio_goes_to_its_own_folder_or_the_video_folder() {
        let mut s = Settings {
            download_dir: Some(PathBuf::from("videos")),
            ..Settings::default()
        };
        assert_eq!(s.output_dir_for(Quality::P720), Some("videos".into()));
        assert_eq!(s.output_dir_for(Quality::AudioOnly), Some("videos".into()));
        s.audio_dir = Some(PathBuf::from("music"));
        assert_eq!(s.output_dir_for(Quality::Best), Some("videos".into()));
        assert_eq!(s.output_dir_for(Quality::AudioOnly), Some("music".into()));
    }
}
