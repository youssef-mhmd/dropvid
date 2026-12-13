//! Real yt-dlp + FFmpeg, no YouTube: a local HLS stream with separate video and
//! audio renditions, so format selection, both downloads and the merge all run.
//!
//! Needs the network once to install the tools (uses the normal data dir):
//! `cargo test -p dropvid-engine --test e2e -- --ignored --nocapture`
//!
//! A real YouTube download runs only when `DROPVID_TEST_YOUTUBE_URL` is set.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dropvid_engine::jobs::{AudioFormat, DownloadOptions, JobEvent, Quality};
use dropvid_engine::providers::{Classified, MediaKind, Provider, Registry, Validation};
use dropvid_engine::tools::ToolId;
use dropvid_engine::updater::Updater;
use dropvid_engine::{Engine, Paths};
use url::Url;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct LocalProvider;

impl Provider for LocalProvider {
    fn id(&self) -> &'static str {
        "local"
    }
    fn display_name(&self) -> &'static str {
        "Local"
    }
    fn matches(&self, url: &Url) -> bool {
        url.host_str() == Some("127.0.0.1")
    }
    fn classify(&self, url: &Url) -> Classified {
        Classified {
            kind: MediaKind::Video,
            canonical: Some(url.clone()),
            tab: None,
        }
    }
}

/// Makes a 4-second 1280x720 H.264 + AAC HLS stream with separate renditions.
fn make_hls(ffmpeg: &Path, dir: &Path) {
    let status = std::process::Command::new(ffmpeg)
        .current_dir(dir)
        .args([
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=4:size=1280x720:rate=25",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=4",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-c:a",
            "aac",
            "-f",
            "hls",
            "-hls_time",
            "2",
            "-hls_playlist_type",
            "vod",
            "-master_pl_name",
            "master.m3u8",
            "-var_stream_map",
            "v:0,agroup:aud,name:video a:0,agroup:aud,name:audio,default:yes",
            "-hls_segment_filename",
            "%v_%03d.ts",
            "%v.m3u8",
        ])
        .status()
        .unwrap();
    assert!(status.success());
}

async fn serve_dir(dir: &Path) -> MockServer {
    let server = MockServer::start().await;
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        Mock::given(method("GET"))
            .and(path(format!("/hls/{name}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(std::fs::read(&p).unwrap()))
            .mount(&server)
            .await;
    }
    server
}

fn ffprobe_streams(ffprobe: &Path, file: &Path) -> Vec<String> {
    let out = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(file)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

async fn download(engine: &Engine, text: &str, options: DownloadOptions) -> PathBuf {
    let Validation::Supported(url) = engine.validate(text) else {
        panic!("{text} not supported")
    };
    let last = engine
        .download(url, options)
        .wait(|e| println!("{}", serde_json::to_string(e).unwrap()))
        .await;
    match last {
        JobEvent::Done { path } => path,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the real yt-dlp/FFmpeg (installed from GitHub on first run)"]
async fn real_tools_merge_hls_video_and_audio() {
    let paths = Paths::from_os().unwrap();
    let updater = Updater::new(paths.clone()).unwrap();
    let engine = Engine::with(paths, updater, Registry::new(vec![Arc::new(LocalProvider)]));
    let ready = engine.updater().ensure_ready().await.unwrap();
    let ffdir = ready.lease.dir(ToolId::Ffmpeg).unwrap().to_path_buf();
    let ffmpeg = ready.lease.executable(ToolId::Ffmpeg).unwrap();
    let ffprobe = ffdir.join(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    });

    let media = tempfile::tempdir().unwrap();
    make_hls(&ffmpeg, media.path());
    let server = serve_dir(media.path()).await;
    let url = format!("{}/hls/master.m3u8", server.uri());
    let out = tempfile::tempdir().unwrap();

    // Video + audio, merged by FFmpeg.
    let video = download(&engine, &url, DownloadOptions::new(out.path())).await;
    println!("video: {}", video.display());
    assert!(video.starts_with(out.path()));
    let mut streams = ffprobe_streams(&ffprobe, &video);
    streams.sort();
    assert_eq!(streams, ["audio", "video"], "{}", video.display());

    // Same again → " (1)" suffix.
    let again = download(&engine, &url, DownloadOptions::new(out.path())).await;
    assert!(
        again.to_string_lossy().contains(" (1)."),
        "{}",
        again.display()
    );

    // Audio only → MP3.
    let mut opts = DownloadOptions::new(out.path());
    opts.quality = Quality::AudioOnly;
    opts.audio_format = AudioFormat::Mp3;
    let audio = download(&engine, &url, opts).await;
    assert_eq!(audio.extension().unwrap(), "mp3");
    assert_eq!(ffprobe_streams(&ffprobe, &audio), ["audio"]);

    // 720p preset on the same stream.
    let mut opts = DownloadOptions::new(out.path());
    opts.quality = Quality::P720;
    let p720 = download(&engine, &url, opts).await;
    assert!(ffprobe_streams(&ffprobe, &p720).contains(&"video".to_owned()));

    // Nothing but the four outputs: no job dirs, no partials.
    let mut names: Vec<_> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    println!("{names:?}");
    assert_eq!(names.len(), 4);
    assert!(names.iter().all(|n| !n.starts_with('.')));
}

#[tokio::test]
#[ignore = "downloads from YouTube; set DROPVID_TEST_YOUTUBE_URL"]
async fn real_youtube_download() {
    let Ok(url) = std::env::var("DROPVID_TEST_YOUTUBE_URL") else {
        eprintln!("DROPVID_TEST_YOUTUBE_URL not set; skipping");
        return;
    };
    let engine = Engine::new(Paths::from_os().unwrap()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut opts = DownloadOptions::new(out.path());
    opts.quality = Quality::P720;
    let file = download(&engine, &url, opts).await;
    println!("{}", file.display());
    assert_eq!(file.extension().unwrap(), "mp4");
}
