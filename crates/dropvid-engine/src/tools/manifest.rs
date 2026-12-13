//! `bin/manifest.json`: what is installed (PRD EN-1).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::tools::ToolId;
use crate::{Error, Result};

const SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub tools: BTreeMap<ToolId, InstalledTool>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            tools: BTreeMap::new(),
        }
    }
}

/// One installed tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTool {
    /// Human-readable version (`2026.12.12`, `N-129943-ge31778ac9c-20261213`, …).
    pub version: String,
    /// GitHub release tag it came from.
    pub release_tag: String,
    /// `owner/name` it came from.
    pub repo: String,
    /// Downloaded assets and their verified SHA-256.
    pub assets: Vec<InstalledAsset>,
    /// Version directory under `bin/<tool>/`.
    pub dir: String,
    /// Unix seconds.
    pub installed_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAsset {
    pub name: String,
    pub source_url: String,
    pub sha256: String,
}

impl InstalledTool {
    /// True if these exact assets (same names and SHA-256s) are installed.
    pub fn has_assets(&self, wanted: &[(String, String)]) -> bool {
        self.assets.len() == wanted.len()
            && wanted.iter().all(|(name, sha)| {
                self.assets
                    .iter()
                    .any(|a| &a.name == name && a.sha256.eq_ignore_ascii_case(sha))
            })
    }
}

impl Manifest {
    /// Reads the manifest. A missing file is an empty manifest; an unreadable or
    /// corrupt one is logged and treated as empty, so the tools get reinstalled.
    pub fn load(path: &Path) -> Self {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "cannot read manifest; ignoring it");
                return Self::default();
            }
        };
        match serde_json::from_slice::<Manifest>(&bytes) {
            Ok(m) if m.schema == SCHEMA => m,
            Ok(m) => {
                tracing::warn!(schema = m.schema, "unknown manifest schema; ignoring it");
                Self::default()
            }
            Err(e) => {
                tracing::warn!(error = %e, "corrupt manifest; ignoring it");
                Self::default()
            }
        }
    }

    /// Writes the manifest atomically: temp file in the same dir, fsync, rename.
    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path
            .parent()
            .ok_or_else(|| Error::Manifest(format!("no parent dir for {}", path.display())))?;
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let json = serde_json::to_vec_pretty(self).map_err(|e| Error::Manifest(e.to_string()))?;

        let tmp = dir.join(format!(".manifest.{}.tmp", std::process::id()));
        let write = || -> std::io::Result<()> {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&json)?;
            f.sync_all()?;
            Ok(())
        };
        if let Err(e) = write() {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::io(&tmp, e));
        }
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            Error::io(path, e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Manifest {
        let mut m = Manifest::default();
        m.tools.insert(
            ToolId::YtDlp,
            InstalledTool {
                version: "2026.12.12".into(),
                release_tag: "2026.12.12".into(),
                repo: "yt-dlp/yt-dlp".into(),
                assets: vec![InstalledAsset {
                    name: "yt-dlp_linux".into(),
                    source_url: "https://github.com/x".into(),
                    sha256: "ab".repeat(32),
                }],
                dir: "2026.12.12-abababababab".into(),
                installed_at: 1,
            },
        );
        m
    }

    #[test]
    fn round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("bin/manifest.json");
        let m = sample();
        m.save(&path).unwrap();
        assert_eq!(Manifest::load(&path), m);
        // No temp files left behind.
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn missing_or_corrupt_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("manifest.json");
        assert_eq!(Manifest::load(&path), Manifest::default());
        std::fs::write(&path, b"{ not json").unwrap();
        assert_eq!(Manifest::load(&path), Manifest::default());
        std::fs::write(&path, br#"{"schema": 99, "tools": {}}"#).unwrap();
        assert_eq!(Manifest::load(&path), Manifest::default());
    }

    #[test]
    fn has_assets_compares_names_and_hashes() {
        let t = sample().tools.remove(&ToolId::YtDlp).unwrap();
        let sha = "AB".repeat(32);
        assert!(t.has_assets(&[("yt-dlp_linux".into(), sha.clone())]));
        assert!(!t.has_assets(&[("yt-dlp_linux".into(), "cd".repeat(32))]));
        assert!(!t.has_assets(&[("other".into(), sha)]));
        assert!(!t.has_assets(&[]));
    }
}
