//! Keeps yt-dlp and FFmpeg current (PRD §6.3).
//!
//! [`Updater::ensure_ready`] is the only way to get a [`ToolLease`] (the binary
//! paths), and it always runs the update check first (EN-2). Checks are fail-open
//! (EN-5): if GitHub can't be reached, the installed version is used and the report
//! says why. Only "nothing installed and can't install" is an error.
//!
//! **Update signal:** a tool is updated when the SHA-256 published for our platform's
//! asset differs from the one we installed — no version-string comparison needed.

mod archive;
mod checksums;
mod github;

use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::sync::Mutex;

pub use github::ReleaseClient;

use crate::platform::Platform;
use crate::tools::{
    InstalledAsset, InstalledTool, Release, ToolId, ToolLease, ToolSource, ToolStore, catalog,
};
use crate::{Error, Paths, Result};

/// What happened to one tool during a check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ToolOutcome {
    UpToDate {
        version: String,
    },
    Updated {
        from: Option<String>,
        to: String,
    },
    /// Couldn't reach/parse the release; using the installed version.
    CheckFailed {
        version: String,
        reason: String,
    },
    /// A newer release exists but installing it failed (download, checksum,
    /// extraction); using the installed version.
    UpdateFailed {
        version: String,
        reason: String,
    },
}

impl ToolOutcome {
    /// The version in use after the check.
    pub fn version(&self) -> &str {
        match self {
            Self::UpToDate { version }
            | Self::CheckFailed { version, .. }
            | Self::UpdateFailed { version, .. } => version,
            Self::Updated { to, .. } => to,
        }
    }

    /// True if the check or update failed and an older install is being used.
    pub fn is_degraded(&self) -> bool {
        matches!(self, Self::CheckFailed { .. } | Self::UpdateFailed { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolReport {
    pub tool: ToolId,
    #[serde(flatten)]
    pub outcome: ToolOutcome,
}

/// Result of one update check across all tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateReport {
    pub tools: Vec<ToolReport>,
}

impl UpdateReport {
    pub fn get(&self, tool: ToolId) -> Option<&ToolOutcome> {
        self.tools
            .iter()
            .find(|r| r.tool == tool)
            .map(|r| &r.outcome)
    }
}

/// Progress of a check, for the first-run screen and the footer (PRD EN-7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateEvent {
    Checking {
        tool: ToolId,
    },
    Downloading {
        tool: ToolId,
        asset: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Installing {
        tool: ToolId,
    },
    Finished {
        tool: ToolId,
        #[serde(flatten)]
        outcome: ToolOutcome,
    },
}

pub type EventSink = Arc<dyn Fn(UpdateEvent) + Send + Sync>;

/// What is installed right now, read from the manifest without any network
/// (first-run screen, footer, settings: PRD EN-7, EN-8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineStatus {
    /// Every tool is installed and its files are intact, so a download can run
    /// even if the next update check fails (EN-5).
    pub ready: bool,
    pub tools: Vec<ToolStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolStatus {
    pub tool: ToolId,
    /// `None` when not installed (or its files are missing).
    pub version: Option<String>,
}

/// Tools ready to use, plus what the check that preceded them found.
#[derive(Debug)]
pub struct Ready {
    pub report: UpdateReport,
    pub lease: ToolLease,
}

/// A resolved release: tag + (asset name, expected SHA-256) for each asset.
struct Plan {
    tag: String,
    assets: Vec<(String, String)>,
}

pub struct Updater {
    store: ToolStore,
    client: ReleaseClient,
    sources: Vec<ToolSource>,
    /// Single flight (EN-6): finish time and result of the last check.
    last: Mutex<Option<(Instant, UpdateReport)>>,
    events: Option<EventSink>,
}

impl Updater {
    /// Updater for this machine, talking to github.com.
    pub fn new(paths: Paths) -> Result<Self> {
        Self::with(paths, Platform::current()?, ReleaseClient::new()?)
    }

    /// Updater for an explicit platform and client (tests, mock servers).
    pub fn with(paths: Paths, platform: Platform, client: ReleaseClient) -> Result<Self> {
        Ok(Self {
            store: ToolStore::new(paths),
            client,
            sources: catalog(platform)?,
            last: Mutex::new(None),
            events: None,
        })
    }

    /// Receive [`UpdateEvent`]s.
    pub fn on_event(mut self, sink: EventSink) -> Self {
        self.events = Some(sink);
        self
    }

    pub fn store(&self) -> &ToolStore {
        &self.store
    }

    pub fn sources(&self) -> &[ToolSource] {
        &self.sources
    }

    /// Installed versions, from the manifest only. No network.
    pub fn status(&self) -> EngineStatus {
        let manifest = self.store.manifest();
        let tools: Vec<ToolStatus> = self
            .sources
            .iter()
            .map(|source| ToolStatus {
                tool: source.tool,
                version: manifest
                    .tools
                    .get(&source.tool)
                    .filter(|t| self.store.is_intact(source, t))
                    .map(|t| t.version.clone()),
            })
            .collect();
        EngineStatus {
            ready: tools.iter().all(|t| t.version.is_some()),
            tools,
        }
    }

    /// Checks for updates (installing them), then leases the binaries.
    ///
    /// Concurrent callers share one check: a caller that arrives while a check is
    /// running waits for it and reuses its result instead of starting another.
    pub async fn ensure_ready(&self) -> Result<Ready> {
        let requested = Instant::now();
        let mut last = self.last.lock().await;
        let report = match &*last {
            Some((finished, report)) if *finished >= requested => report.clone(),
            _ => {
                let report = self.run_check().await?;
                *last = Some((Instant::now(), report.clone()));
                report
            }
        };
        // Lease while still holding the lock so GC in another check can't race us.
        let lease = self.store.lease(&self.sources, &self.store.manifest())?;
        Ok(Ready { report, lease })
    }

    /// Runs a fresh check now ("Check now" in settings, `dropvid-cli engine update`).
    pub async fn check_now(&self) -> Result<UpdateReport> {
        let mut last = self.last.lock().await;
        let report = self.run_check().await?;
        *last = Some((Instant::now(), report.clone()));
        Ok(report)
    }

    async fn run_check(&self) -> Result<UpdateReport> {
        let mut tools = Vec::with_capacity(self.sources.len());
        for source in &self.sources {
            self.emit(UpdateEvent::Checking { tool: source.tool });
            let outcome = self.update_tool(source).await?;
            log_outcome(source.tool, &outcome);
            self.emit(UpdateEvent::Finished {
                tool: source.tool,
                outcome: outcome.clone(),
            });
            tools.push(ToolReport {
                tool: source.tool,
                outcome,
            });
        }
        Ok(UpdateReport { tools })
    }

    async fn update_tool(&self, source: &ToolSource) -> Result<ToolOutcome> {
        let manifest = self.store.manifest();
        let installed = manifest
            .tools
            .get(&source.tool)
            .filter(|t| self.store.is_intact(source, t))
            .cloned();

        let plan = match self.resolve(source).await {
            Ok(plan) => plan,
            Err(e) => {
                return fail_open(source.tool, installed, e, |version, reason| {
                    ToolOutcome::CheckFailed { version, reason }
                });
            }
        };

        if let Some(t) = &installed
            && t.has_assets(&plan.assets)
        {
            self.store.gc(source.tool, Some(&t.dir));
            return Ok(ToolOutcome::UpToDate {
                version: t.version.clone(),
            });
        }

        let new = match self.install(source, &plan).await {
            Ok(new) => new,
            Err(e) => {
                return fail_open(source.tool, installed, e, |version, reason| {
                    ToolOutcome::UpdateFailed { version, reason }
                });
            }
        };

        let mut manifest = self.store.manifest();
        manifest.tools.insert(source.tool, new.clone());
        self.store.save_manifest(&manifest)?;
        self.store.gc(source.tool, Some(&new.dir));

        Ok(ToolOutcome::Updated {
            from: installed.map(|t| t.version),
            to: new.version,
        })
    }

    /// Works out which release and SHA-256s are current upstream.
    async fn resolve(&self, source: &ToolSource) -> Result<Plan> {
        match &source.release {
            Release::Pinned { tag } => {
                let assets = source
                    .assets
                    .iter()
                    .map(|a| {
                        a.pinned_sha256
                            .clone()
                            .map(|sha| (a.name.clone(), sha))
                            .ok_or_else(|| Error::ChecksumMissing {
                                asset: a.name.clone(),
                            })
                    })
                    .collect::<Result<_>>()?;
                Ok(Plan {
                    tag: tag.clone(),
                    assets,
                })
            }
            Release::Latest { checksums_file } => {
                let tag = self.client.latest_tag(&source.repo, checksums_file).await?;
                let text = self
                    .client
                    .fetch_text(&source.repo, &tag, checksums_file)
                    .await?;
                let sums = checksums::parse(&text);
                let assets = source
                    .assets
                    .iter()
                    .map(|a| {
                        sums.get(&a.name)
                            .map(|sha| (a.name.clone(), sha.clone()))
                            .ok_or_else(|| Error::ChecksumMissing {
                                asset: a.name.clone(),
                            })
                    })
                    .collect::<Result<_>>()?;
                Ok(Plan { tag, assets })
            }
        }
    }

    /// Downloads, verifies and unpacks a release into a new version directory.
    async fn install(&self, source: &ToolSource, plan: &Plan) -> Result<InstalledTool> {
        let staging_root = self.store.paths().staging_dir();
        let staging = staging_root.join(format!(
            "{}-{}-{}",
            source.tool,
            std::process::id(),
            unix_nanos()
        ));
        let _cleanup = RemoveOnDrop(staging.clone());
        let downloads = staging.join("dl");
        let out = staging.join("out");
        for dir in [&downloads, &out] {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| Error::io(dir, e))?;
        }

        let mut installed_assets = Vec::new();
        for (spec, (name, expected)) in source.assets.iter().zip(&plan.assets) {
            let url = self.client.asset_url(&source.repo, &plan.tag, name)?;
            let file = downloads.join(name);
            let tool = source.tool;
            let actual = self
                .client
                .download(&url, &file, |downloaded, total| {
                    self.emit(UpdateEvent::Downloading {
                        tool,
                        asset: name.clone(),
                        downloaded,
                        total,
                    })
                })
                .await?;
            // EN-3: verify before anything is unpacked or made executable.
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(Error::ChecksumMismatch {
                    asset: name.clone(),
                    expected: expected.clone(),
                    actual,
                });
            }

            self.emit(UpdateEvent::Installing { tool });
            let (spec, file, out) = (spec.clone(), file.clone(), out.clone());
            tokio::task::spawn_blocking(move || archive::extract(&spec, &file, &out))
                .await
                .map_err(|e| Error::archive(name, e))??;

            installed_assets.push(InstalledAsset {
                name: name.clone(),
                source_url: url.to_string(),
                sha256: expected.to_ascii_lowercase(),
            });
        }

        for file in source.dest_files() {
            make_executable(&out.join(file))?;
        }

        let version = probe_version(source.tool, &out.join(&source.main_file))
            .await
            .unwrap_or_else(|| plan.tag.clone());

        let first_sha = plan.assets.first().map(|(_, s)| s.as_str()).unwrap_or("");
        let dir_name = format!(
            "{}-{}",
            sanitize(&plan.tag),
            first_sha.get(..12).unwrap_or(first_sha)
        );
        let root = self.store.tool_root(source.tool);
        let target = self
            .store
            .version_dir(source.tool, &dir_name)
            .ok_or_else(|| Error::BadRelease(format!("bad install dir {dir_name}")))?;
        tokio::fs::create_dir_all(&root)
            .await
            .map_err(|e| Error::io(&root, e))?;
        if tokio::fs::try_exists(&target).await.unwrap_or(false) {
            // Leftover from an interrupted install; it isn't the current version.
            if self.store.is_leased(&target) {
                return Err(Error::BadRelease(format!("{} is in use", target.display())));
            }
            tokio::fs::remove_dir_all(&target)
                .await
                .map_err(|e| Error::io(&target, e))?;
        }
        tokio::fs::rename(&out, &target)
            .await
            .map_err(|e| Error::io(&target, e))?;

        Ok(InstalledTool {
            version,
            release_tag: plan.tag.clone(),
            repo: source.repo.clone(),
            assets: installed_assets,
            dir: dir_name,
            installed_at: unix_secs(),
        })
    }

    fn emit(&self, event: UpdateEvent) {
        if let Some(sink) = &self.events {
            sink(event);
        }
    }
}

/// EN-5: with an install, degrade to `make(version, reason)`; without one, error.
fn fail_open(
    tool: ToolId,
    installed: Option<InstalledTool>,
    err: Error,
    make: impl FnOnce(String, String) -> ToolOutcome,
) -> Result<ToolOutcome> {
    match installed {
        Some(t) => Ok(make(t.version, err.to_string())),
        None => Err(Error::ToolMissing {
            tool,
            reason: err.to_string(),
        }),
    }
}

fn log_outcome(tool: ToolId, outcome: &ToolOutcome) {
    match outcome {
        ToolOutcome::UpToDate { version } => tracing::info!(%tool, %version, "up to date"),
        ToolOutcome::Updated { from, to } => {
            tracing::info!(%tool, from = from.as_deref().unwrap_or("none"), %to, "updated")
        }
        ToolOutcome::CheckFailed { version, reason } => {
            tracing::warn!(%tool, %version, %reason, "update check failed; using installed version")
        }
        ToolOutcome::UpdateFailed { version, reason } => {
            tracing::warn!(%tool, %version, %reason, "update failed; using installed version")
        }
    }
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| Error::io(path, e))?;
    #[cfg(target_os = "macos")]
    clear_quarantine(path);
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &std::path::Path) -> Result<()> {
    Ok(())
}

/// macOS: drop the quarantine flag so Gatekeeper doesn't block the verified binary
/// (PRD R4). Best effort — files we download ourselves usually don't carry it.
#[cfg(target_os = "macos")]
fn clear_quarantine(path: &std::path::Path) {
    let _ = std::process::Command::new("/usr/bin/xattr")
        .arg("-d")
        .arg("com.apple.quarantine")
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Runs the binary to read its version. `None` if it can't be run (wrong OS in
/// tests, AV interference…); callers fall back to the release tag.
async fn probe_version(tool: ToolId, exe: &std::path::Path) -> Option<String> {
    let flag = match tool {
        ToolId::YtDlp | ToolId::Deno => "--version",
        ToolId::Ffmpeg => "-version",
    };
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg(flag)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_version(tool, &String::from_utf8_lossy(&output.stdout))
}

/// `yt-dlp --version` → `2026.12.12`; `ffmpeg -version` →
/// `ffmpeg version N-129943-ge31778ac9c-20261213 Copyright…` → `N-129943-ge31778ac9c-20261213`;
/// `deno --version` → `deno 2.9.9 (stable, release, …)` → `2.9.9`.
fn parse_version(tool: ToolId, stdout: &str) -> Option<String> {
    let line = stdout.lines().next()?.trim();
    let v = match tool {
        ToolId::YtDlp => line,
        ToolId::Ffmpeg => line
            .strip_prefix("ffmpeg version ")?
            .split_whitespace()
            .next()?,
        ToolId::Deno => line.strip_prefix("deno ")?.split_whitespace().next()?,
    };
    (!v.is_empty() && v.len() <= 100).then(|| v.to_owned())
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_start_matches('.')
        .to_owned()
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

struct RemoveOnDrop(std::path::PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions() {
        assert_eq!(
            parse_version(ToolId::YtDlp, "2026.12.12\n").as_deref(),
            Some("2026.12.12")
        );
        assert_eq!(
            parse_version(
                ToolId::Ffmpeg,
                "ffmpeg version N-129943-ge31778ac9c-20261213 Copyright (c) 2000-2026\nbuilt with gcc"
            )
            .as_deref(),
            Some("N-129943-ge31778ac9c-20261213")
        );
        assert_eq!(
            parse_version(
                ToolId::Deno,
                "deno 2.9.9 (stable, release, x86_64-pc-windows-msvc)\nv8 14.0\n"
            )
            .as_deref(),
            Some("2.9.9")
        );
        assert_eq!(parse_version(ToolId::Ffmpeg, "garbage"), None);
        assert_eq!(parse_version(ToolId::YtDlp, ""), None);
    }

    #[test]
    fn sanitizes_tags() {
        assert_eq!(sanitize("2026.12.12"), "2026.12.12");
        assert_eq!(sanitize("../a b"), "_a_b");
    }
}
