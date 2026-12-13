//! On-disk layout of the managed tools, and leases that keep in-use versions alive.
//!
//! ```text
//! bin/manifest.json
//! bin/yt-dlp/<version-dir>/yt-dlp[.exe]
//! bin/ffmpeg/<version-dir>/ffmpeg[.exe], ffprobe[.exe]
//! bin/.staging/            downloads in progress
//! ```
//!
//! Every install goes into a new version directory and the manifest is switched
//! atomically, so a running job keeps using the binaries it started with (PRD EN-6).
//! Old directories are deleted only when no [`ToolLease`] references them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::tools::{InstalledTool, Manifest, ToolId, ToolSource};
use crate::{Error, Paths, Result};

type LeaseCounts = Arc<Mutex<HashMap<PathBuf, usize>>>;

#[derive(Debug, Clone)]
pub struct ToolStore {
    paths: Paths,
    leases: LeaseCounts,
}

impl ToolStore {
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            leases: Arc::default(),
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn manifest(&self) -> Manifest {
        Manifest::load(&self.paths.manifest_path())
    }

    pub fn save_manifest(&self, manifest: &Manifest) -> Result<()> {
        manifest.save(&self.paths.manifest_path())
    }

    /// `bin/<tool>/`.
    pub fn tool_root(&self, tool: ToolId) -> PathBuf {
        self.paths.bin_dir().join(tool.as_str())
    }

    /// `bin/<tool>/<dir>`, or `None` if `dir` is not a safe directory name
    /// (the manifest is data on disk, so don't trust it to build paths).
    pub fn version_dir(&self, tool: ToolId, dir: &str) -> Option<PathBuf> {
        is_safe_name(dir).then(|| self.tool_root(tool).join(dir))
    }

    /// True if the manifest entry points at a directory holding every expected file.
    pub fn is_intact(&self, source: &ToolSource, installed: &InstalledTool) -> bool {
        let Some(dir) = self.version_dir(source.tool, &installed.dir) else {
            return false;
        };
        source.dest_files().all(|f| dir.join(f).is_file())
    }

    /// Pins the currently installed version of every tool until the lease is dropped.
    pub fn lease(&self, sources: &[ToolSource], manifest: &Manifest) -> Result<ToolLease> {
        let mut dirs = BTreeMap::new();
        let mut versions = BTreeMap::new();
        for source in sources {
            let missing = |reason: &str| Error::ToolMissing {
                tool: source.tool,
                reason: reason.to_owned(),
            };
            let installed = manifest
                .tools
                .get(&source.tool)
                .ok_or_else(|| missing("not in manifest"))?;
            if !self.is_intact(source, installed) {
                return Err(missing("installed files are missing"));
            }
            let dir = self
                .version_dir(source.tool, &installed.dir)
                .ok_or_else(|| missing("invalid install directory"))?;
            dirs.insert(source.tool, (dir, source.main_file.clone()));
            versions.insert(source.tool, installed.version.clone());
        }

        let mut counts = lock(&self.leases);
        for (dir, _) in dirs.values() {
            *counts.entry(dir.clone()).or_insert(0) += 1;
        }
        drop(counts);

        Ok(ToolLease {
            dirs,
            versions,
            counts: Arc::clone(&self.leases),
        })
    }

    /// True if a live [`ToolLease`] holds `dir`.
    pub fn is_leased(&self, dir: &Path) -> bool {
        lock(&self.leases).get(dir).is_some_and(|n| *n > 0)
    }

    /// Deletes version directories of `tool` other than `keep` that no lease holds.
    /// Best effort: failures (e.g. a file still open on Windows) are retried next time.
    pub fn gc(&self, tool: ToolId, keep: Option<&str>) {
        let root = self.tool_root(tool);
        let Ok(entries) = std::fs::read_dir(&root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if keep.is_some_and(|k| name == k) || !path.is_dir() || self.is_leased(&path) {
                continue;
            }
            match std::fs::remove_dir_all(&path) {
                Ok(()) => tracing::debug!(path = %path.display(), "removed old tool version"),
                Err(e) => {
                    tracing::debug!(path = %path.display(), error = %e, "could not remove old tool version")
                }
            }
        }
    }
}

/// Paths to the managed binaries, valid while this value is alive.
///
/// Obtained only from [`crate::updater::Updater::ensure_ready`], which runs the update
/// check first (PRD EN-2) — there is no other way to get the binary paths.
#[derive(Debug)]
pub struct ToolLease {
    /// tool → (version dir, main file name)
    dirs: BTreeMap<ToolId, (PathBuf, String)>,
    versions: BTreeMap<ToolId, String>,
    counts: LeaseCounts,
}

impl ToolLease {
    /// Full path of a tool's main executable.
    pub fn executable(&self, tool: ToolId) -> Option<PathBuf> {
        self.dirs.get(&tool).map(|(dir, main)| dir.join(main))
    }

    /// Directory holding a tool's files (for `--ffmpeg-location`).
    pub fn dir(&self, tool: ToolId) -> Option<&Path> {
        self.dirs.get(&tool).map(|(dir, _)| dir.as_path())
    }

    pub fn version(&self, tool: ToolId) -> Option<&str> {
        self.versions.get(&tool).map(String::as_str)
    }
}

impl Drop for ToolLease {
    fn drop(&mut self) {
        let mut counts = lock(&self.counts);
        for (dir, _) in self.dirs.values() {
            if let Some(n) = counts.get_mut(dir) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    counts.remove(dir);
                }
            }
        }
    }
}

/// A poisoned lock only means another thread panicked mid-update of a counter map;
/// the map is still usable.
fn lock(m: &Mutex<HashMap<PathBuf, usize>>) -> MutexGuard<'_, HashMap<PathBuf, usize>> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A single path component made of `[A-Za-z0-9._+-]`, not starting with `.`.
pub(crate) fn is_safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{Arch, Os, Platform};
    use crate::tools::{InstalledAsset, catalog};

    fn setup() -> (tempfile::TempDir, ToolStore, Vec<ToolSource>, Manifest) {
        let tmp = tempfile::tempdir().unwrap();
        let store = ToolStore::new(Paths::under(tmp.path()));
        let sources = catalog(Platform::new(Os::Linux, Arch::X86_64)).unwrap();
        let mut manifest = Manifest::default();
        for s in &sources {
            let dir = store.tool_root(s.tool).join("v1");
            std::fs::create_dir_all(&dir).unwrap();
            for f in s.dest_files() {
                std::fs::write(dir.join(f), b"bin").unwrap();
            }
            manifest.tools.insert(
                s.tool,
                InstalledTool {
                    version: "1".into(),
                    release_tag: "v1".into(),
                    repo: s.repo.clone(),
                    assets: vec![InstalledAsset {
                        name: "a".into(),
                        source_url: "u".into(),
                        sha256: "0".repeat(64),
                    }],
                    dir: "v1".into(),
                    installed_at: 0,
                },
            );
        }
        (tmp, store, sources, manifest)
    }

    #[test]
    fn safe_names() {
        assert!(is_safe_name("2026.12.12-abcdef012345"));
        assert!(is_safe_name("latest-0123"));
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", ".hidden", "a b"] {
            assert!(!is_safe_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn lease_gives_paths_and_blocks_gc() {
        let (_tmp, store, sources, manifest) = setup();
        let lease = store.lease(&sources, &manifest).unwrap();
        let ytdlp = lease.executable(ToolId::YtDlp).unwrap();
        assert!(ytdlp.ends_with("yt-dlp/v1/yt-dlp"));
        assert!(lease.dir(ToolId::Ffmpeg).unwrap().join("ffprobe").is_file());
        assert_eq!(lease.version(ToolId::Ffmpeg), Some("1"));

        // A newer version is now current; v1 is still leased so it survives GC.
        store.gc(ToolId::YtDlp, Some("v2"));
        assert!(ytdlp.is_file());

        drop(lease);
        store.gc(ToolId::YtDlp, Some("v2"));
        assert!(!ytdlp.exists());
    }

    #[test]
    fn lease_fails_when_files_missing() {
        let (_tmp, store, sources, manifest) = setup();
        std::fs::remove_file(store.tool_root(ToolId::Ffmpeg).join("v1/ffprobe")).unwrap();
        assert!(matches!(
            store.lease(&sources, &manifest),
            Err(Error::ToolMissing {
                tool: ToolId::Ffmpeg,
                ..
            })
        ));
    }

    #[test]
    fn manifest_dir_traversal_is_rejected() {
        let (_tmp, store, sources, mut manifest) = setup();
        if let Some(t) = manifest.tools.get_mut(&ToolId::YtDlp) {
            t.dir = "../../etc".into();
        }
        assert!(store.lease(&sources, &manifest).is_err());
    }
}
