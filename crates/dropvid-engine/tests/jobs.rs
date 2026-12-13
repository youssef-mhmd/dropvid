//! Download jobs end to end with a fake yt-dlp (a shell script, so Unix only):
//! update check → spawn → parse output → move file → clean up.

#![cfg(unix)]
// Test code may unwrap/panic freely (CLAUDE.md); clippy.toml only covers `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::*;
use dropvid_engine::jobs::{DownloadOptions, FailureKind, JobEvent, JobHandle, Stage};
use dropvid_engine::providers::{Classified, MediaKind, Provider, Registry, Validation};
use dropvid_engine::tools::ToolId;
use dropvid_engine::updater::{ToolOutcome, Updater};
use dropvid_engine::{Engine, Paths};
use url::Url;

/// Accepts any `https://test.invalid/...` URL as a video.
struct TestProvider;

impl Provider for TestProvider {
    fn id(&self) -> &'static str {
        "test"
    }
    fn display_name(&self) -> &'static str {
        "Test"
    }
    fn matches(&self, url: &Url) -> bool {
        url.host_str() == Some("test.invalid")
    }
    fn classify(&self, url: &Url) -> Classified {
        Classified {
            kind: MediaKind::Video,
            canonical: Some(url.clone()),
            tab: None,
        }
    }
    fn ytdlp_args(&self) -> Vec<String> {
        vec!["--test-provider-arg".into()]
    }
}

/// Fake yt-dlp. Behavior is picked by the last path segment of the URL.
// Like the real yt-dlp, post-processing progress goes to stderr.
const FAKE_YTDLP: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo 2026.01.01; exit 0; fi
home=""; url=""; prev=""; after=0
for a in "$@"; do
  if [ "$after" = 1 ]; then url="$a"; fi
  if [ "$a" = "--" ]; then after=1; fi
  if [ "$prev" = "-P" ]; then home="${a#home:}"; fi
  prev="$a"
done
info() { echo "[dropvid:info]{\"id\": \"abc\", \"title\": \"Test Video\", \"duration\": 12.5$1}"; }
case "$url" in
  */hold-*)
    n="${url##*/hold-}"
    info
    : > "$home/../started-$n"
    while [ ! -e "$home/../go-$n" ]; do sleep 0.05; done
    printf 'V' > "$home/Hold $n.mp4"
    echo "[dropvid:file]$home/Hold $n.mp4"
    ;;
  */ok)
    info
    echo '[dropvid:progress]avc1 none {"status": "downloading", "downloaded_bytes": 50, "total_bytes": 100, "speed": 10.0, "eta": 5}'
    echo '[dropvid:progress]avc1 none {"status": "finished", "downloaded_bytes": 100, "total_bytes": 100}'
    echo 'WARNING: some warning' >&2
    echo '[dropvid:progress]none mp4a {"status": "downloading", "downloaded_bytes": 10, "total_bytes_estimate": 40.0}'
    echo '[dropvid:progress]none mp4a {"status": "finished", "downloaded_bytes": 40, "total_bytes": 40}'
    echo '[dropvid:pp]{"status": "started", "postprocessor": "Merger"}' >&2
    echo '[dropvid:pp]{"status": "finished", "postprocessor": "Merger"}' >&2
    printf 'VIDEO' > "$home/Test Video.mp4"
    echo "[dropvid:file]$home/Test Video.mp4"
    ;;
  */unreported)
    info
    printf 'VIDEO' > "$home/Clip.webm"
    printf 'partial' > "$home/Clip.f251.webm.part"
    ;;
  */flood)
    info
    i=0
    while [ $i -lt 2000 ]; do
      echo "[dropvid:progress]avc1 none {\"status\": \"downloading\", \"downloaded_bytes\": $i, \"total_bytes\": 2000}"
      i=$((i+1))
    done
    echo '[dropvid:progress]avc1 none {"status": "finished", "downloaded_bytes": 2000, "total_bytes": 2000}'
    printf 'V' > "$home/Flood.mp4"
    echo "[dropvid:file]$home/Flood.mp4"
    ;;
  */fail)
    echo 'WARNING: [youtube] something odd' >&2
    echo 'ERROR: [youtube] abc: Private video. Sign in if you have been granted access' >&2
    exit 1
    ;;
  */live)
    info ', "live_status": "is_live", "is_live": true'
    sleep 30
    ;;
  */slow)
    info
    printf 'partial' > "$home/Slow.mp4.part"
    sleep 60 &
    echo $! > "$home/../child.pid"
    wait
    ;;
  */args)
    printf '%s\n' "$@" > "$home/../args.txt"
    info
    printf 'A' > "$home/Args.mp4"
    echo "[dropvid:file]$home/Args.mp4"
    ;;
  */escape)
    info
    echo "[dropvid:file]/etc/passwd"
    ;;
esac
"#;

struct Fixture {
    upstream: Upstream,
    _data: tempfile::TempDir,
    out: tempfile::TempDir,
    engine: Engine,
}

async fn fixture() -> Fixture {
    let upstream = Upstream::start().await;
    upstream
        .ytdlp_with("2026.01.01", FAKE_YTDLP.as_bytes().to_vec())
        .await;
    upstream.ffmpeg("N-1").await;
    upstream.deno("2.0.0").await;
    let data = tempfile::tempdir().unwrap();
    let paths = Paths::under(data.path());
    let updater = Updater::with(paths.clone(), LINUX, upstream.client()).unwrap();
    let engine = Engine::with(paths, updater, Registry::new(vec![Arc::new(TestProvider)]));
    Fixture {
        upstream,
        _data: data,
        out: tempfile::tempdir().unwrap(),
        engine,
    }
}

impl Fixture {
    async fn run(&self, case: &str) -> (Vec<JobEvent>, JobEvent) {
        let Validation::Supported(url) = self
            .engine
            .validate(&format!("https://test.invalid/{case}"))
        else {
            panic!("not supported")
        };
        let job = self
            .engine
            .download(url, DownloadOptions::new(self.out.path()));
        let mut events = Vec::new();
        let last = tokio::time::timeout(
            Duration::from_secs(30),
            job.wait(|e| events.push(e.clone())),
        )
        .await
        .expect("job timed out");
        (events, last)
    }

    fn start(&self, case: &str) -> JobHandle {
        let Validation::Supported(url) = self
            .engine
            .validate(&format!("https://test.invalid/{case}"))
        else {
            panic!("not supported")
        };
        self.engine
            .download(url, DownloadOptions::new(self.out.path()))
    }

    /// `hold-<n>` jobs: has yt-dlp for job n started?
    fn has_started(&self, n: u32) -> bool {
        self.out.path().join(format!("started-{n}")).exists()
    }

    async fn started(&self, n: u32) {
        for _ in 0..500 {
            if self.has_started(n) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("hold-{n} never started");
    }

    /// Lets `hold-<n>` finish.
    fn go(&self, n: u32) {
        std::fs::write(self.out.path().join(format!("go-{n}")), "").unwrap();
    }

    fn out_entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.out.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

fn stages(events: &[JobEvent]) -> Vec<Stage> {
    events
        .iter()
        .filter_map(|e| match e {
            JobEvent::Stage { stage } => Some(*stage),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn successful_download() {
    let f = fixture().await;
    let (events, last) = f.run("ok").await;

    assert_eq!(
        stages(&events),
        [
            Stage::CheckingUpdates,
            Stage::FetchingInfo,
            Stage::DownloadingVideo,
            Stage::DownloadingAudio,
            Stage::Merging
        ]
    );
    assert!(events.iter().any(|e| matches!(e, JobEvent::Engine { .. })));
    let info = events.iter().find_map(|e| match e {
        JobEvent::Info { info } => Some(info),
        _ => None,
    });
    assert_eq!(info.and_then(|i| i.title.as_deref()), Some("Test Video"));
    let first_progress = events.iter().find_map(|e| match e {
        JobEvent::Progress { progress } => Some(progress),
        _ => None,
    });
    let p = first_progress.unwrap();
    assert_eq!(p.stage, Stage::DownloadingVideo);
    assert_eq!(p.percent, Some(50.0));
    assert_eq!((p.speed, p.eta), (Some(10.0), Some(5)));

    let JobEvent::Done { path } = last else {
        panic!("{last:?}")
    };
    assert_eq!(path, f.out.path().join("Test Video.mp4"));
    assert_eq!(std::fs::read(&path).unwrap(), b"VIDEO");
    assert_eq!(
        f.out_entries(),
        ["Test Video.mp4"],
        "job dir must be removed"
    );
}

#[tokio::test]
async fn same_title_twice_gets_a_suffix() {
    let f = fixture().await;
    f.run("ok").await;
    let (_, last) = f.run("ok").await;
    assert_eq!(
        last,
        JobEvent::Done {
            path: f.out.path().join("Test Video (1).mp4")
        }
    );
    assert_eq!(f.out_entries(), ["Test Video (1).mp4", "Test Video.mp4"]);
}

#[tokio::test]
async fn unreported_file_is_found_and_partials_ignored() {
    let f = fixture().await;
    let (_, last) = f.run("unreported").await;
    assert_eq!(
        last,
        JobEvent::Done {
            path: f.out.path().join("Clip.webm")
        }
    );
    assert_eq!(f.out_entries(), ["Clip.webm"]);
}

#[tokio::test]
async fn reported_path_outside_job_dir_is_not_moved() {
    let f = fixture().await;
    let (_, last) = f.run("escape").await;
    assert!(
        matches!(&last, JobEvent::Failed { failure } if failure.kind == FailureKind::Download),
        "{last:?}"
    );
    assert!(Path::new("/etc/passwd").exists());
    assert!(f.out_entries().is_empty());
}

#[tokio::test]
async fn progress_is_throttled() {
    let f = fixture().await;
    let (events, last) = f.run("flood").await;
    assert!(matches!(last, JobEvent::Done { .. }), "{last:?}");
    let progress: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            JobEvent::Progress { progress } => Some(progress),
            _ => None,
        })
        .collect();
    assert!(
        progress.len() < 50,
        "{} progress events for 2001 lines",
        progress.len()
    );
    assert_eq!(progress.last().unwrap().percent, Some(100.0));
}

#[tokio::test]
async fn ytdlp_error_is_reported() {
    let f = fixture().await;
    let (_, last) = f.run("fail").await;
    let JobEvent::Failed { failure } = last else {
        panic!("{last:?}")
    };
    assert_eq!(failure.kind, FailureKind::Download);
    // DL-7: plain message, raw log in details.
    assert_eq!(failure.message, "Video is private");
    let details = failure.details.unwrap();
    assert!(details.contains("WARNING: [youtube] something odd"));
    assert!(details.contains("ERROR: [youtube] abc: Private video."));
    assert!(f.out_entries().is_empty());
}

#[tokio::test]
async fn live_streams_are_refused() {
    let f = fixture().await;
    let started = std::time::Instant::now();
    let (events, last) = f.run("live").await;
    let JobEvent::Failed { failure } = last else {
        panic!("{last:?}")
    };
    assert_eq!(failure.kind, FailureKind::Unsupported);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "yt-dlp was not killed"
    );
    assert!(!events.iter().any(|e| matches!(e, JobEvent::Info { .. })));
    assert!(f.out_entries().is_empty());
}

#[tokio::test]
async fn cancel_kills_process_tree_and_cleans_up() {
    let f = fixture().await;
    let Validation::Supported(url) = f.engine.validate("https://test.invalid/slow") else {
        panic!()
    };
    let mut job = f.engine.download(url, DownloadOptions::new(f.out.path()));

    // Wait until yt-dlp is running and has started its child.
    let pid_file: PathBuf = f.out.path().join("child.pid");
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), job.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, JobEvent::Info { .. }) {
            break;
        }
    }
    let pid = loop {
        if let Ok(s) = std::fs::read_to_string(&pid_file)
            && let Ok(pid) = s.trim().parse::<u32>()
        {
            break pid;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(alive(pid));

    job.cancel();
    let last = tokio::time::timeout(Duration::from_secs(10), job.wait(|_| {}))
        .await
        .unwrap();
    assert_eq!(last, JobEvent::Cancelled);

    // The child (stand-in for ffmpeg) died with yt-dlp.
    for _ in 0..50 {
        if !alive(pid) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!alive(pid), "child process {pid} survived cancel");
    assert_eq!(
        f.out_entries(),
        ["child.pid"],
        "partial files must be removed"
    );
}

/// Drains a job's events as they arrive, so a hung test can show what each job did.
struct Recorder {
    events: Arc<std::sync::Mutex<Vec<JobEvent>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Recorder {
    fn new(mut job: JobHandle) -> Self {
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let task = tokio::spawn(async move {
            while let Some(e) = job.next_event().await {
                sink.lock().unwrap().push(e);
            }
        });
        Self { events, task }
    }

    fn events(&self) -> Vec<JobEvent> {
        self.events.lock().unwrap().clone()
    }

    async fn finish(self) -> (Vec<JobEvent>, JobEvent) {
        let Self { events, task } = self;
        tokio::time::timeout(Duration::from_secs(30), task)
            .await
            .expect("job timed out")
            .unwrap();
        let events = events.lock().unwrap().clone();
        let last = events.last().cloned().expect("no events");
        (events, last)
    }
}

impl Fixture {
    /// Like `started`, but on timeout shows every job's events.
    async fn started_or_dump(&self, n: u32, jobs: &[&Recorder]) {
        for _ in 0..500 {
            if self.has_started(n) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let dump: Vec<_> = jobs.iter().map(|j| j.events()).collect();
        panic!(
            "hold-{n} never started; out dir: {:?}; events: {dump:#?}",
            self.out_entries()
        );
    }
}

async fn finish(job: JobHandle) -> (Vec<JobEvent>, JobEvent) {
    let mut events = Vec::new();
    let last = tokio::time::timeout(
        Duration::from_secs(30),
        job.wait(|e| events.push(e.clone())),
    )
    .await
    .expect("job timed out");
    (events, last)
}

/// Waits for the job's next `Stage` event.
async fn next_stage(job: &mut JobHandle) -> Stage {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), job.next_event())
            .await
            .expect("no event")
            .expect("job ended");
        if let JobEvent::Stage { stage } = event {
            return stage;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_runs_two_at_a_time_in_order() {
    let f = fixture().await;
    assert_eq!(f.engine.max_concurrent(), 5, "default (DL-6)");
    f.engine.set_max_concurrent(2);
    let jobs: Vec<Recorder> = (1..=4)
        .map(|n| Recorder::new(f.start(&format!("hold-{n}"))))
        .collect();
    let all: Vec<&Recorder> = jobs.iter().collect();
    f.started_or_dump(1, &all).await;
    f.started_or_dump(2, &all).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!f.has_started(3) && !f.has_started(4), "only 2 at once");

    f.go(2);
    f.started_or_dump(3, &all).await; // first in line
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!f.has_started(4));
    f.go(1);
    f.started_or_dump(4, &all).await;
    f.go(3);
    f.go(4);

    for (i, job) in jobs.into_iter().enumerate() {
        let (events, last) = job.finish().await;
        assert!(
            matches!(last, JobEvent::Done { .. }),
            "job {}: {last:?}",
            i + 1
        );
        let first = stages(&events).first().copied();
        let expected = if i < 2 {
            Stage::CheckingUpdates
        } else {
            Stage::Queued
        };
        assert_eq!(first, Some(expected), "job {}", i + 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelling_a_queued_job_never_starts_it() {
    let f = fixture().await;
    f.engine.set_max_concurrent(1);
    let first = f.start("hold-1");
    let mut queued = f.start("hold-2");
    f.started(1).await;
    assert_eq!(next_stage(&mut queued).await, Stage::Queued);

    queued.cancel();
    let (_, last) = finish(queued).await;
    assert_eq!(last, JobEvent::Cancelled);

    // The next job (3) moves up as soon as 1 is done; 2 never ran.
    let third = f.start("hold-3");
    f.go(1);
    f.started(3).await;
    f.go(3);
    assert!(matches!(finish(first).await.1, JobEvent::Done { .. }));
    assert!(matches!(finish(third).await.1, JobEvent::Done { .. }));
    assert!(!f.has_started(2));
    assert!(
        f.out_entries().iter().all(|e| !e.starts_with(".dropvid-")),
        "{:?}",
        f.out_entries()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queued_job_picks_up_a_release_published_while_it_waited() {
    let f = fixture().await;
    f.engine.set_max_concurrent(1);
    let first = f.start("hold-1");
    f.started(1).await;

    // A new yt-dlp is released while job 1 runs and job 2 waits.
    f.upstream.reset().await;
    let mut script = FAKE_YTDLP.as_bytes().to_vec();
    script.extend_from_slice(b"\n# 2026.02.01\n");
    f.upstream.ytdlp_with("2026.02.01", script).await;
    f.upstream.ffmpeg("N-1").await;
    f.upstream.deno("2.0.0").await;
    let second = f.start("hold-2");

    f.go(1);
    f.started(2).await;
    f.go(2);
    // Job 1 ran to the end on the version it leased.
    assert!(matches!(finish(first).await.1, JobEvent::Done { .. }));
    let (events, last) = finish(second).await;
    assert!(matches!(last, JobEvent::Done { .. }), "{last:?}");
    let report = events
        .iter()
        .find_map(|e| match e {
            JobEvent::Engine { report } => Some(report.clone()),
            _ => None,
        })
        .expect("engine report");
    assert!(
        matches!(
            report.get(ToolId::YtDlp),
            Some(ToolOutcome::Updated { from: Some(_), .. })
        ),
        "{report:?}"
    );
}

#[tokio::test]
async fn ytdlp_gets_the_right_arguments() {
    let f = fixture().await;
    let (_, last) = f.run("args").await;
    assert!(matches!(last, JobEvent::Done { .. }), "{last:?}");
    let args: Vec<String> = std::fs::read_to_string(f.out.path().join("args.txt"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    for flag in [
        "--ignore-config",
        "--no-update",
        "--no-playlist",
        "--test-provider-arg",
    ] {
        assert!(args.iter().any(|a| a == flag), "missing {flag}: {args:?}");
    }
    let ffmpeg_dir = &args[args.iter().position(|a| a == "--ffmpeg-location").unwrap() + 1];
    assert!(
        Path::new(ffmpeg_dir).join("ffmpeg").is_file(),
        "{ffmpeg_dir}"
    );
    assert_eq!(&args[args.len() - 2..], ["--", "https://test.invalid/args"]);
}

#[tokio::test]
async fn no_engine_means_engine_unavailable() {
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let paths = Paths::under(data.path());
    let engine = Engine::with(
        paths.clone(),
        Updater::with(paths, LINUX, dead_client()).unwrap(),
        Registry::new(vec![Arc::new(TestProvider)]),
    );
    let Validation::Supported(url) = engine.validate("https://test.invalid/ok") else {
        panic!()
    };
    let last = engine
        .download(url, DownloadOptions::new(out.path()))
        .wait(|_| {})
        .await;
    assert!(
        matches!(&last, JobEvent::Failed { failure } if failure.kind == FailureKind::EngineUnavailable),
        "{last:?}"
    );
}

/// Running (not exited). A killed orphan can stay a zombie (`Z`) when PID 1 doesn't
/// reap, as in some containers; `kill -0` would still succeed on it.
fn alive(pid: u32) -> bool {
    std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|o| {
            let stat = String::from_utf8_lossy(&o.stdout);
            let stat = stat.trim();
            o.status.success() && !stat.is_empty() && !stat.starts_with('Z')
        })
}
