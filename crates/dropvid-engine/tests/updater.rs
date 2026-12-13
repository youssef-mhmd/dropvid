//! Updater against a mock GitHub (wiremock). No real network (CLAUDE.md).

// Test code may unwrap/panic freely (CLAUDE.md); clippy.toml only covers `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;
use std::sync::{Arc, Mutex};

use dropvid_engine::platform::{Arch, Os, Platform};
use dropvid_engine::tools::ToolId;
use dropvid_engine::updater::{ReleaseClient, ToolOutcome, UpdateEvent, Updater};
use dropvid_engine::{Error, Paths};
use sha2::{Digest, Sha256};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const LINUX: Platform = Platform::new(Os::Linux, Arch::X86_64);
const YTDLP_REPO: &str = "yt-dlp/yt-dlp";
const YTDLP_SUMS: &str = "SHA2-256SUMS";
const YTDLP_ASSET: &str = "yt-dlp_linux";
const FF_REPO: &str = "yt-dlp/FFmpeg-Builds";
const FF_SUMS: &str = "checksums.sha256";
const FF_ASSET: &str = "ffmpeg-master-latest-linux64-gpl.tar.xz";

fn sha256(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn fake_ytdlp(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho {version}\n").into_bytes()
}

fn fake_ffmpeg_tar_xz(version: &str) -> Vec<u8> {
    let ffmpeg = format!("#!/bin/sh\necho 'ffmpeg version {version} Copyright (c) 2000-2026'\n");
    let entries: [(&str, &[u8]); 3] = [
        (
            "ffmpeg-master-latest-linux64-gpl/bin/ffmpeg",
            ffmpeg.as_bytes(),
        ),
        (
            "ffmpeg-master-latest-linux64-gpl/bin/ffprobe",
            b"#!/bin/sh\n",
        ),
        ("ffmpeg-master-latest-linux64-gpl/LICENSE.txt", b"GPL"),
    ];
    let mut tar = tar::Builder::new(Vec::new());
    for (p, data) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, p, data).unwrap();
    }
    let mut xz =
        lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
    xz.write_all(&tar.into_inner().unwrap()).unwrap();
    xz.finish().unwrap()
}

/// A mock github.com serving one release per repo.
struct Upstream {
    server: MockServer,
}

impl Upstream {
    async fn start() -> Self {
        Self {
            server: MockServer::start().await,
        }
    }

    fn client(&self) -> ReleaseClient {
        ReleaseClient::with_base_url(self.server.uri().parse().unwrap()).unwrap()
    }

    /// Publishes a release. `listed_sha` overrides the checksum written in the sums file.
    async fn release(
        &self,
        repo: &str,
        tag: &str,
        sums_file: &str,
        asset: &str,
        bytes: Vec<u8>,
        listed_sha: Option<String>,
    ) {
        let sha = listed_sha.unwrap_or_else(|| sha256(&bytes));
        let base = self.server.uri();
        Mock::given(method("GET"))
            .and(path(format!(
                "/{repo}/releases/latest/download/{sums_file}"
            )))
            .respond_with(ResponseTemplate::new(302).insert_header(
                "Location",
                format!("{base}/{repo}/releases/download/{tag}/{sums_file}"),
            ))
            .mount(&self.server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/{repo}/releases/download/{tag}/{sums_file}")))
            .respond_with(ResponseTemplate::new(200).set_body_string(format!(
                "{}  something-else\n{sha}  {asset}\n",
                "0".repeat(64)
            )))
            .mount(&self.server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/{repo}/releases/download/{tag}/{asset}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .mount(&self.server)
            .await;
    }

    async fn ytdlp(&self, tag: &str) {
        self.release(
            YTDLP_REPO,
            tag,
            YTDLP_SUMS,
            YTDLP_ASSET,
            fake_ytdlp(tag),
            None,
        )
        .await;
    }

    async fn ffmpeg(&self, build: &str) {
        self.release(
            FF_REPO,
            "latest",
            FF_SUMS,
            FF_ASSET,
            fake_ffmpeg_tar_xz(build),
            None,
        )
        .await;
    }

    async fn reset(&self) {
        self.server.reset().await;
    }
}

fn updater(tmp: &tempfile::TempDir, client: ReleaseClient) -> Updater {
    Updater::with(Paths::under(tmp.path()), LINUX, client).unwrap()
}

/// A loopback URL nothing listens on.
fn dead_client() -> ReleaseClient {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    ReleaseClient::with_base_url(format!("http://127.0.0.1:{port}/").parse().unwrap()).unwrap()
}

fn ytdlp_dir(u: &Updater) -> std::path::PathBuf {
    let m = u.store().manifest();
    u.store()
        .version_dir(ToolId::YtDlp, &m.tools[&ToolId::YtDlp].dir)
        .unwrap()
}

#[tokio::test]
async fn fresh_install_then_up_to_date() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1-gaaaa-20260101").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());

    let ready = u.ensure_ready().await.unwrap();
    for tool in ToolId::ALL {
        assert!(
            matches!(
                ready.report.get(tool),
                Some(ToolOutcome::Updated { from: None, .. })
            ),
            "{tool}: {:?}",
            ready.report
        );
    }
    let ytdlp = ready.lease.executable(ToolId::YtDlp).unwrap();
    let ffdir = ready.lease.dir(ToolId::Ffmpeg).unwrap();
    assert!(ytdlp.is_file());
    assert!(ffdir.join("ffmpeg").is_file() && ffdir.join("ffprobe").is_file());
    assert!(!ffdir.join("LICENSE.txt").exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&ytdlp).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "not executable");
        // Versions come from running the binaries.
        assert_eq!(ready.lease.version(ToolId::YtDlp), Some("2026.01.01"));
        assert_eq!(
            ready.lease.version(ToolId::Ffmpeg),
            Some("N-1-gaaaa-20260101")
        );
    }

    let m = u.store().manifest();
    let yt = &m.tools[&ToolId::YtDlp];
    assert_eq!(yt.release_tag, "2026.01.01");
    assert_eq!(yt.assets[0].sha256, sha256(&fake_ytdlp("2026.01.01")));
    assert!(
        yt.assets[0]
            .source_url
            .ends_with("/yt-dlp/yt-dlp/releases/download/2026.01.01/yt-dlp_linux")
    );

    // Staging is cleaned up.
    let staging = Paths::under(tmp.path()).staging_dir();
    assert_eq!(
        std::fs::read_dir(&staging).map(|d| d.count()).unwrap_or(0),
        0
    );

    drop(ready);
    let report = u.check_now().await.unwrap();
    for tool in ToolId::ALL {
        assert!(
            matches!(report.get(tool), Some(ToolOutcome::UpToDate { .. })),
            "{report:?}"
        );
    }
}

#[tokio::test]
async fn new_release_is_installed_and_old_version_removed() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());
    drop(u.ensure_ready().await.unwrap());
    let old_dir = ytdlp_dir(&u);

    up.reset().await;
    up.ytdlp("2026.02.02").await;
    up.ffmpeg("N-1").await; // unchanged

    let ready = u.ensure_ready().await.unwrap();
    match ready.report.get(ToolId::YtDlp) {
        Some(ToolOutcome::Updated { from: Some(_), to }) => {
            #[cfg(unix)]
            assert_eq!(to, "2026.02.02");
            let _ = to;
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        ready.report.get(ToolId::Ffmpeg),
        Some(ToolOutcome::UpToDate { .. })
    ));
    assert_ne!(ytdlp_dir(&u), old_dir);
    assert!(!old_dir.exists(), "old version should be garbage-collected");
    assert_eq!(
        u.store().manifest().tools[&ToolId::YtDlp].release_tag,
        "2026.02.02"
    );
}

#[tokio::test]
async fn running_jobs_keep_their_version() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());
    let job = u.ensure_ready().await.unwrap(); // a "download" in progress
    let job_exe = job.lease.executable(ToolId::YtDlp).unwrap();

    up.reset().await;
    up.ytdlp("2026.02.02").await;
    up.ffmpeg("N-1").await;
    let next = u.ensure_ready().await.unwrap();
    assert_ne!(next.lease.executable(ToolId::YtDlp).unwrap(), job_exe);
    assert!(job_exe.is_file(), "in-use binary must not be removed");

    drop(job);
    drop(next);
    u.check_now().await.unwrap(); // GC runs during the check
    assert!(!job_exe.exists());
}

#[tokio::test]
async fn checksum_mismatch_keeps_installed_version() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());
    drop(u.ensure_ready().await.unwrap());
    let good_dir = ytdlp_dir(&u);

    // A release whose published checksum doesn't match the asset bytes.
    up.reset().await;
    up.release(
        YTDLP_REPO,
        "2026.02.02",
        YTDLP_SUMS,
        YTDLP_ASSET,
        b"tampered".to_vec(),
        Some(sha256(b"original")),
    )
    .await;
    up.ffmpeg("N-1").await;

    let ready = u.ensure_ready().await.unwrap();
    match ready.report.get(ToolId::YtDlp) {
        Some(ToolOutcome::UpdateFailed { reason, .. }) => {
            assert!(reason.contains("checksum mismatch"), "{reason}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(ytdlp_dir(&u), good_dir);
    assert!(
        ready
            .lease
            .executable(ToolId::YtDlp)
            .unwrap()
            .starts_with(&good_dir)
    );
    assert_eq!(
        std::fs::read_dir(good_dir.parent().unwrap())
            .unwrap()
            .count(),
        1,
        "tampered build must not be left on disk"
    );
}

#[tokio::test]
async fn checksum_mismatch_without_install_is_fatal() {
    let up = Upstream::start().await;
    up.release(
        YTDLP_REPO,
        "2026.01.01",
        YTDLP_SUMS,
        YTDLP_ASSET,
        b"tampered".to_vec(),
        Some(sha256(b"original")),
    )
    .await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());
    let err = u.ensure_ready().await.unwrap_err();
    assert!(
        matches!(
            err,
            Error::ToolMissing {
                tool: ToolId::YtDlp,
                ..
            }
        ),
        "{err}"
    );
}

#[tokio::test]
async fn offline_uses_installed_version() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    drop(updater(&tmp, up.client()).ensure_ready().await.unwrap());

    let offline = updater(&tmp, dead_client());
    let ready = offline.ensure_ready().await.unwrap();
    for tool in ToolId::ALL {
        let outcome = ready.report.get(tool).unwrap();
        assert!(
            matches!(outcome, ToolOutcome::CheckFailed { .. }),
            "{outcome:?}"
        );
        assert!(outcome.is_degraded());
    }
    assert!(ready.lease.executable(ToolId::YtDlp).unwrap().is_file());
}

#[tokio::test]
async fn offline_without_install_is_fatal() {
    let tmp = tempfile::tempdir().unwrap();
    let err = updater(&tmp, dead_client())
        .ensure_ready()
        .await
        .unwrap_err();
    assert!(matches!(err, Error::ToolMissing { .. }), "{err}");
}

#[tokio::test]
async fn rate_limited_check_fails_open() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());
    drop(u.ensure_ready().await.unwrap());

    up.reset().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&up.server)
        .await;
    let report = u.check_now().await.unwrap();
    match report.get(ToolId::YtDlp) {
        Some(ToolOutcome::CheckFailed { reason, .. }) => {
            assert!(reason.contains("429"), "{reason}")
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn concurrent_callers_share_one_check() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let u = updater(&tmp, up.client());

    let results = futures_util::future::join_all((0..5).map(|_| u.ensure_ready())).await;
    for r in &results {
        assert!(r.is_ok(), "{r:?}");
    }

    let probes = up
        .server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path().contains("/releases/latest/"))
        .count();
    assert_eq!(probes, 2, "one probe per tool for all five callers");
}

#[tokio::test]
async fn redirect_to_disallowed_host_is_refused() {
    let up = Upstream::start().await;
    let bytes = fake_ytdlp("x");
    let sha = sha256(&bytes);
    let base = up.server.uri();
    Mock::given(method("GET"))
        .and(path(format!(
            "/{YTDLP_REPO}/releases/latest/download/{YTDLP_SUMS}"
        )))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/{YTDLP_REPO}/releases/download/1/{YTDLP_SUMS}"),
        ))
        .mount(&up.server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!(
            "/{YTDLP_REPO}/releases/download/1/{YTDLP_SUMS}"
        )))
        .respond_with(ResponseTemplate::new(200).set_body_string(format!("{sha}  {YTDLP_ASSET}\n")))
        .mount(&up.server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!(
            "/{YTDLP_REPO}/releases/download/1/{YTDLP_ASSET}"
        )))
        .respond_with(
            ResponseTemplate::new(302).insert_header("Location", "https://evil.example.com/yt-dlp"),
        )
        .mount(&up.server)
        .await;
    let tmp = tempfile::tempdir().unwrap();
    let err = updater(&tmp, up.client()).ensure_ready().await.unwrap_err();
    match &err {
        Error::ToolMissing {
            tool: ToolId::YtDlp,
            reason,
        } => {
            assert!(reason.contains("disallowed"), "{reason}")
        }
        other => panic!("{other}"),
    }
}

#[tokio::test]
async fn progress_events_are_emitted() {
    let up = Upstream::start().await;
    up.ytdlp("2026.01.01").await;
    up.ffmpeg("N-1").await;
    let tmp = tempfile::tempdir().unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let u = updater(&tmp, up.client()).on_event(Arc::new(move |e| sink.lock().unwrap().push(e)));
    drop(u.ensure_ready().await.unwrap());

    let events = events.lock().unwrap();
    for tool in ToolId::ALL {
        let of_tool: Vec<_> = events
            .iter()
            .filter(|e| match e {
                UpdateEvent::Checking { tool: t }
                | UpdateEvent::Installing { tool: t }
                | UpdateEvent::Downloading { tool: t, .. }
                | UpdateEvent::Finished { tool: t, .. } => *t == tool,
            })
            .collect();
        assert!(
            matches!(of_tool.first(), Some(UpdateEvent::Checking { .. })),
            "{of_tool:?}"
        );
        assert!(
            of_tool
                .iter()
                .any(|e| matches!(e, UpdateEvent::Downloading { .. }))
        );
        assert!(
            of_tool
                .iter()
                .any(|e| matches!(e, UpdateEvent::Installing { .. }))
        );
        assert!(matches!(of_tool.last(), Some(UpdateEvent::Finished { .. })));
    }
}

/// Real GitHub. Run manually: `cargo test -p dropvid-engine --test updater -- --ignored`.
#[tokio::test]
#[ignore = "hits the real network and downloads ~100 MB"]
async fn real_github_install() {
    let tmp = tempfile::tempdir().unwrap();
    let u = Updater::new(Paths::under(tmp.path())).unwrap();
    let ready = u.ensure_ready().await.unwrap();
    println!("{:#?}", ready.report);
    for tool in ToolId::ALL {
        assert!(ready.lease.executable(tool).unwrap().is_file());
    }
    drop(ready);
    let again = u.check_now().await.unwrap();
    for tool in ToolId::ALL {
        assert!(
            matches!(again.get(tool), Some(ToolOutcome::UpToDate { .. })),
            "{again:?}"
        );
    }
}
