//! The engine's front door: validate links and start downloads.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::jobs::{self, DownloadOptions, JobHandle, JobId, JobSpec};
use crate::providers::{Registry, SupportedUrl, Validation};
use crate::updater::{EngineStatus, EventSink, UpdateReport, Updater};
use crate::{Paths, Result};

pub struct Engine {
    paths: Paths,
    updater: Arc<Updater>,
    registry: Registry,
    next_id: AtomicU64,
}

impl Engine {
    /// Engine for this machine: real GitHub, YouTube provider.
    pub fn new(paths: Paths) -> Result<Self> {
        let updater = Updater::new(paths.clone())?;
        Ok(Self::with(paths, updater, Registry::default()))
    }

    /// Like [`Engine::new`], and every update check (before downloads or from
    /// [`Engine::check_updates`]) reports its progress to `events` (PRD EN-7).
    pub fn with_update_events(paths: Paths, events: EventSink) -> Result<Self> {
        let updater = Updater::new(paths.clone())?.on_event(events);
        Ok(Self::with(paths, updater, Registry::default()))
    }

    /// Engine with an explicit updater and providers (tests).
    pub fn with(paths: Paths, updater: Updater, registry: Registry) -> Self {
        Self {
            paths,
            updater: Arc::new(updater),
            registry,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn updater(&self) -> &Arc<Updater> {
        &self.updater
    }

    /// Installed tool versions, without network.
    pub fn status(&self) -> EngineStatus {
        self.updater.status()
    }

    /// Checks GitHub now and installs updates (first run, "Check now"). Fail-open
    /// like the check before a download; errors only when nothing is installed.
    pub async fn check_updates(&self) -> Result<UpdateReport> {
        self.updater.check_now().await
    }

    /// Is this dropped/pasted text a supported link? (PRD UI-4, UI-5, UI-6.)
    pub fn validate(&self, text: &str) -> Validation {
        self.registry.validate(text)
    }

    /// Starts a download on the current tokio runtime. The job checks for engine
    /// updates first (EN-2), then fetches info and downloads (DL-1…DL-5).
    pub fn download(&self, url: SupportedUrl, options: DownloadOptions) -> JobHandle {
        let provider_args = self
            .registry
            .provider(url.provider())
            .map(|p| p.ytdlp_args())
            .unwrap_or_default();
        let spec = JobSpec {
            id: JobId(self.next_id.fetch_add(1, Ordering::Relaxed)),
            url,
            provider_args,
            options,
            cache_dir: self.paths.ytdlp_cache_dir(),
        };
        jobs::spawn(Arc::clone(&self.updater), spec)
    }
}
