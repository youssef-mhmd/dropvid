//! Download jobs: run yt-dlp, report progress, put the file in place (PRD §6.2).

mod errors;
mod options;
mod output;
pub(crate) mod process;
pub(crate) mod progress;
pub mod queue;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub use errors::friendly as friendly_error;
pub(crate) use options::push_js_runtime;
pub use options::{AudioFormat, Container, DownloadOptions, Quality};
pub use output::{reserve_unique, sanitize_file_name};
pub use progress::VideoInfo;
pub use queue::Queue;

use crate::providers::SupportedUrl;
use crate::tools::{ToolId, ToolLease};
use crate::updater::{UpdateReport, Updater};
use progress::{Line, RawProgress, StreamKind};

/// UI updates at most this often (PRD DL-3: ≤ 10/s).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// stderr lines kept for the "Details" view (PRD DL-7).
const STDERR_TAIL: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct JobId(pub u64);

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "job-{}", self.0)
    }
}

/// Where a job is (PRD DL-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Waiting for a free download slot (DL-6).
    Queued,
    CheckingUpdates,
    FetchingInfo,
    DownloadingVideo,
    DownloadingAudio,
    /// A single file that contains both streams.
    Downloading,
    Merging,
    /// Audio extraction / re-encoding.
    Converting,
    /// Other FFmpeg fix-ups.
    Processing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    pub stage: Stage,
    /// 0–100 for the current stream.
    pub percent: Option<f64>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    /// Bytes per second.
    pub speed: Option<f64>,
    /// Seconds.
    pub eta: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// yt-dlp/FFmpeg aren't installed and couldn't be installed.
    EngineUnavailable,
    /// The video can't be downloaded by design (e.g. a live stream).
    Unsupported,
    /// yt-dlp failed.
    Download,
    /// Couldn't write the output.
    FileSystem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub kind: FailureKind,
    /// One line for the user.
    pub message: String,
    /// Raw log for the "Details" toggle.
    pub details: Option<String>,
}

/// Everything a job reports, in order. Exactly one of `Done`, `Failed`, `Cancelled`
/// comes last.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum JobEvent {
    Stage {
        stage: Stage,
    },
    /// Result of the update check that preceded the download (footer notices).
    Engine {
        report: UpdateReport,
    },
    Info {
        info: VideoInfo,
    },
    Progress {
        progress: Progress,
    },
    Done {
        path: PathBuf,
    },
    Failed {
        failure: Failure,
    },
    Cancelled,
}

impl JobEvent {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Done { .. } | Self::Failed { .. } | Self::Cancelled
        )
    }
}

/// A running job. Dropping the handle does not cancel the job; call [`JobHandle::cancel`].
#[derive(Debug)]
pub struct JobHandle {
    id: JobId,
    events: mpsc::UnboundedReceiver<JobEvent>,
    cancel: CancellationToken,
}

impl JobHandle {
    pub fn id(&self) -> JobId {
        self.id
    }

    /// Stops yt-dlp and FFmpeg and deletes partial files (PRD DL-6).
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// A token that cancels this job, for use from other tasks.
    pub fn cancel_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Next event, or `None` after the terminal event.
    pub async fn next_event(&mut self) -> Option<JobEvent> {
        self.events.recv().await
    }

    /// Runs to completion, passing every event to `f`; returns the terminal event.
    pub async fn wait(mut self, mut f: impl FnMut(&JobEvent)) -> JobEvent {
        let mut last = JobEvent::Failed {
            failure: Failure {
                kind: FailureKind::Download,
                message: "The download stopped unexpectedly".into(),
                details: None,
            },
        };
        while let Some(event) = self.events.recv().await {
            f(&event);
            last = event;
        }
        last
    }
}

/// Inputs for one job.
pub(crate) struct JobSpec {
    pub id: JobId,
    pub url: SupportedUrl,
    pub provider_args: Vec<String>,
    pub options: DownloadOptions,
    pub cache_dir: PathBuf,
}

/// Starts a job on the current tokio runtime.
pub(crate) fn spawn(updater: Arc<Updater>, queue: Arc<Queue>, spec: JobSpec) -> JobHandle {
    let (tx, rx) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let id = spec.id;
    let job = Job {
        tx,
        cancel: cancel.clone(),
        stage: None,
        last_progress: None,
    };
    // Take the place in line now, not inside the task: tasks may start in any
    // order, but the queue must follow the order downloads were requested.
    let entry = queue.join();
    tokio::spawn(job.run(updater, entry, spec));
    JobHandle {
        id,
        events: rx,
        cancel,
    }
}

struct Job {
    tx: mpsc::UnboundedSender<JobEvent>,
    cancel: CancellationToken,
    stage: Option<Stage>,
    last_progress: Option<Instant>,
}

enum Outcome {
    Done(PathBuf),
    Failed(Failure),
    Cancelled,
}

impl Job {
    async fn run(mut self, updater: Arc<Updater>, entry: queue::Entry, spec: JobSpec) {
        let id = spec.id;
        tracing::info!(%id, url = %spec.url.url(), quality = ?spec.options.quality, "job started");
        let outcome = self.execute(&updater, entry, spec).await;
        let event = match outcome {
            Outcome::Done(path) => {
                tracing::info!(%id, path = %path.display(), "job done");
                JobEvent::Done { path }
            }
            Outcome::Failed(failure) => {
                tracing::warn!(%id, message = %failure.message, "job failed");
                JobEvent::Failed { failure }
            }
            Outcome::Cancelled => {
                tracing::info!(%id, "job cancelled");
                JobEvent::Cancelled
            }
        };
        let _ = self.tx.send(event);
    }

    async fn execute(&mut self, updater: &Updater, entry: queue::Entry, spec: JobSpec) -> Outcome {
        // DL-6: wait for a slot first, so a job that waited still gets a fresh
        // update check when its turn comes. Held until the job ends.
        let _slot = match entry {
            queue::Entry::Ready(slot) => slot,
            queue::Entry::Waiting(waiter) => {
                self.set_stage(Stage::Queued);
                tokio::select! {
                    // Dropping the waiter leaves the line.
                    _ = self.cancel.cancelled() => return Outcome::Cancelled,
                    slot = waiter.ready() => slot,
                }
            }
        };

        // EN-2: every download starts with the update check.
        self.set_stage(Stage::CheckingUpdates);
        let ready = tokio::select! {
            _ = self.cancel.cancelled() => return Outcome::Cancelled,
            r = updater.ensure_ready() => r,
        };
        let ready = match ready {
            Ok(ready) => ready,
            Err(e) => {
                return Outcome::Failed(Failure {
                    kind: FailureKind::EngineUnavailable,
                    message: "Couldn't install the download engine — check your connection".into(),
                    details: Some(e.to_string()),
                });
            }
        };
        self.send(JobEvent::Engine {
            report: ready.report.clone(),
        });
        let lease = ready.lease; // held until the job ends

        let output_dir = &spec.options.output_dir;
        if let Err(e) = std::fs::create_dir_all(output_dir) {
            return fs_failure(output_dir, e);
        }
        let job_dir = output_dir.join(format!(".dropvid-{}-{}", spec.id.0, unix_nanos()));
        if let Err(e) = std::fs::create_dir(&job_dir) {
            return fs_failure(&job_dir, e);
        }
        // Partial files, fragments and anything else yt-dlp leaves go with the job dir.
        let _cleanup = RemoveDirOnDrop(job_dir.clone());

        self.set_stage(Stage::FetchingInfo);
        let file = match self.run_ytdlp(&lease, &spec, &job_dir).await {
            Ok(file) => file,
            Err(outcome) => return outcome,
        };
        match output::finalize(&file, output_dir) {
            Ok(path) => Outcome::Done(path),
            Err(e) => fs_failure(output_dir, e),
        }
    }

    /// Runs yt-dlp to completion; returns the finished file inside `job_dir`.
    async fn run_ytdlp(
        &mut self,
        lease: &ToolLease,
        spec: &JobSpec,
        job_dir: &Path,
    ) -> Result<PathBuf, Outcome> {
        let (Some(ytdlp), Some(ffmpeg_dir), Some(deno)) = (
            lease.executable(ToolId::YtDlp),
            lease.dir(ToolId::Ffmpeg),
            lease.executable(ToolId::Deno),
        ) else {
            return Err(Outcome::Failed(Failure {
                kind: FailureKind::EngineUnavailable,
                message: "The download engine is incomplete".into(),
                details: None,
            }));
        };
        let args = options::ytdlp_args(&options::ArgsInput {
            ffmpeg_dir,
            deno: &deno,
            job_dir,
            cache_dir: &spec.cache_dir,
            options: &spec.options,
            provider_args: &spec.provider_args,
            url: spec.url.url(),
        });
        tracing::debug!(?args, "spawning yt-dlp");

        let mut child = match process::command(&ytdlp, &args).spawn() {
            Ok(child) => child,
            Err(e) => {
                return Err(Outcome::Failed(Failure {
                    kind: FailureKind::EngineUnavailable,
                    message: "Couldn't start the download engine".into(),
                    details: Some(format!("{}: {e}", ytdlp.display())),
                }));
            }
        };
        let mut guard = process::KillOnDrop::new(child.id());
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return Err(Outcome::Failed(Failure {
                kind: FailureKind::Download,
                message: "Couldn't read the download engine's output".into(),
                details: None,
            }));
        };
        // One channel for both pipes: yt-dlp prints download progress on stdout but
        // post-processing progress (merge, convert) on stderr.
        let (line_tx, mut lines) = mpsc::unbounded_channel();
        tokio::spawn(forward_lines(stdout, Pipe::Out, line_tx.clone()));
        tokio::spawn(forward_lines(stderr, Pipe::Err, line_tx));

        let mut stderr_lines = std::collections::VecDeque::new();
        let mut reported_file = None;
        let mut refused: Option<Failure> = None;
        loop {
            let (pipe, line) = tokio::select! {
                _ = self.cancel.cancelled() => {
                    drop(guard); // kills the tree
                    let _ = child.wait().await;
                    return Err(Outcome::Cancelled);
                }
                next = lines.recv() => match next {
                    Some(next) => next,
                    None => break, // both pipes closed
                },
            };
            match progress::parse_line(&line) {
                Some(Line::Info(info)) => {
                    if info.is_live_or_upcoming() {
                        refused = Some(Failure {
                            kind: FailureKind::Unsupported,
                            message: "Live streams aren't supported yet".into(),
                            details: None,
                        });
                        break;
                    }
                    self.send(JobEvent::Info { info: *info });
                }
                Some(Line::Progress { stream, progress }) => self.progress(stream, &progress),
                Some(Line::PostProcess {
                    started: true,
                    postprocessor,
                }) => match postprocessor.as_str() {
                    "Merger" => self.set_stage(Stage::Merging),
                    "ExtractAudio" => self.set_stage(Stage::Converting),
                    "MoveFiles" => {}
                    _ => self.set_stage(Stage::Processing),
                },
                Some(Line::PostProcess { .. }) => {}
                Some(Line::File(path)) => reported_file = Some(path),
                None => {
                    tracing::debug!(target: "yt-dlp", "{line}");
                    if pipe == Pipe::Err {
                        if stderr_lines.len() == STDERR_TAIL {
                            stderr_lines.pop_front();
                        }
                        stderr_lines.push_back(line);
                    }
                }
            }
        }

        if let Some(failure) = refused {
            drop(guard);
            let _ = child.wait().await;
            return Err(Outcome::Failed(failure));
        }

        let status = tokio::select! {
            _ = self.cancel.cancelled() => {
                drop(guard);
                let _ = child.wait().await;
                return Err(Outcome::Cancelled);
            }
            s = child.wait() => s,
        };
        guard.disarm();
        // Anything still buffered after exit (the final ERROR line, usually).
        while let Ok((pipe, line)) = lines.try_recv() {
            if pipe == Pipe::Err && progress::parse_line(&line).is_none() {
                stderr_lines.push_back(line);
            }
        }
        let stderr_lines: Vec<String> = stderr_lines.into();

        match status {
            Ok(s) if s.success() => {}
            other => {
                // DL-7: a plain message; the raw log goes in `details`.
                let message = progress::last_error(&stderr_lines)
                    .map(|e| errors::friendly(&e))
                    .unwrap_or_else(|| {
                        tracing::warn!(status = ?other, "yt-dlp failed without an ERROR line");
                        "The download failed".to_owned()
                    });
                return Err(Outcome::Failed(Failure {
                    kind: FailureKind::Download,
                    message,
                    details: Some(stderr_lines.join("\n")),
                }));
            }
        }

        reported_file
            .filter(|p| p.starts_with(job_dir) && p.is_file())
            .or_else(|| find_output(job_dir))
            .ok_or_else(|| {
                Outcome::Failed(Failure {
                    kind: FailureKind::Download,
                    message: "The download finished but no file was produced".into(),
                    details: Some(stderr_lines.join("\n")),
                })
            })
    }

    fn progress(&mut self, stream: StreamKind, p: &RawProgress) {
        let stage = match stream {
            StreamKind::Video => Stage::DownloadingVideo,
            StreamKind::Audio => Stage::DownloadingAudio,
            StreamKind::Combined => Stage::Downloading,
        };
        let stage_changed = self.stage != Some(stage);
        self.set_stage(stage);
        let due = self
            .last_progress
            .is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL);
        if !(due || stage_changed || p.is_finished()) {
            return;
        }
        self.last_progress = Some(Instant::now());
        self.send(JobEvent::Progress {
            progress: Progress {
                stage,
                percent: p.percent(),
                downloaded_bytes: p.downloaded(),
                total_bytes: p.total(),
                speed: p.speed.filter(|s| s.is_finite() && *s > 0.0),
                eta: p
                    .eta
                    .filter(|e| e.is_finite() && *e >= 0.0)
                    .map(|e| e as u64),
            },
        });
    }

    fn set_stage(&mut self, stage: Stage) {
        if self.stage != Some(stage) {
            self.stage = Some(stage);
            self.send(JobEvent::Stage { stage });
        }
    }

    fn send(&self, event: JobEvent) {
        // The receiver may be gone (UI closed the item); the job still finishes.
        let _ = self.tx.send(event);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pipe {
    Out,
    Err,
}

/// Sends each non-empty line of `reader` (lossy UTF-8, line ending stripped).
async fn forward_lines(
    reader: impl AsyncRead + Unpin,
    pipe: Pipe,
    tx: mpsc::UnboundedSender<(Pipe, String)>,
) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf).trim_end().to_owned();
                if !line.is_empty() && tx.send((pipe, line)).is_err() {
                    break;
                }
            }
        }
    }
}

/// Fallback when yt-dlp didn't report the path: the largest finished file in the job dir.
fn find_output(job_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(job_dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            !(name.ends_with(".part") || name.ends_with(".ytdl") || name.contains(".temp."))
        })
        .max_by_key(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
        .map(|e| e.path())
}

fn fs_failure(path: &Path, e: std::io::Error) -> Outcome {
    Outcome::Failed(Failure {
        kind: FailureKind::FileSystem,
        message: format!("Couldn't save to {}", path.display()),
        details: Some(e.to_string()),
    })
}

fn unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

struct RemoveDirOnDrop(PathBuf);

impl Drop for RemoveDirOnDrop {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(path = %self.0.display(), error = %e, "could not remove job dir");
        }
    }
}
