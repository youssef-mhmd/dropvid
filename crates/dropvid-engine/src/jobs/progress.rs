//! Parsing the lines yt-dlp prints for us (see `options::ytdlp_args`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::options::{FILE_MARK, INFO_MARK, POSTPROCESS_MARK, PROGRESS_MARK};

/// What we know about the video once yt-dlp has extracted it (PRD DL-1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoInfo {
    pub id: Option<String>,
    pub title: Option<String>,
    /// Seconds.
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub uploader: Option<String>,
    pub channel: Option<String>,
    pub live_status: Option<String>,
    pub is_live: Option<bool>,
    pub webpage_url: Option<String>,
    pub extractor: Option<String>,
}

impl VideoInfo {
    /// Live now or scheduled — not downloadable as a single file (PRD non-goals).
    pub fn is_live_or_upcoming(&self) -> bool {
        self.is_live == Some(true)
            || matches!(self.live_status.as_deref(), Some("is_live" | "is_upcoming"))
    }
}

/// Which stream a progress line is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Video,
    Audio,
    /// A single file with both (or unknown codecs).
    Combined,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RawProgress {
    pub status: Option<String>,
    pub downloaded_bytes: Option<f64>,
    pub total_bytes: Option<f64>,
    pub total_bytes_estimate: Option<f64>,
    pub speed: Option<f64>,
    pub eta: Option<f64>,
    pub fragment_index: Option<f64>,
    pub fragment_count: Option<f64>,
}

impl RawProgress {
    pub fn is_finished(&self) -> bool {
        self.status.as_deref() == Some("finished")
    }

    pub fn downloaded(&self) -> u64 {
        to_u64(self.downloaded_bytes).unwrap_or(0)
    }

    pub fn total(&self) -> Option<u64> {
        to_u64(self.total_bytes)
            .or_else(|| to_u64(self.total_bytes_estimate))
            .filter(|t| *t > 0)
    }

    /// 0–100. Clamped because yt-dlp's estimates for fragmented streams can undershoot.
    pub fn percent(&self) -> Option<f64> {
        if self.is_finished() {
            return Some(100.0);
        }
        let total = self.total()? as f64;
        Some((self.downloaded() as f64 * 100.0 / total).clamp(0.0, 99.9))
    }
}

fn to_u64(v: Option<f64>) -> Option<u64> {
    v.filter(|v| v.is_finite() && *v >= 0.0).map(|v| v as u64)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Info(Box<VideoInfo>),
    Progress {
        stream: StreamKind,
        progress: RawProgress,
    },
    PostProcess {
        started: bool,
        postprocessor: String,
    },
    File(PathBuf),
}

#[derive(Deserialize)]
struct RawPostProcess {
    status: Option<String>,
    postprocessor: Option<String>,
}

/// Parses one stdout line. `None` for anything that isn't ours or is malformed.
pub fn parse_line(line: &str) -> Option<Line> {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = line.strip_prefix(INFO_MARK) {
        return serde_json::from_str(rest)
            .ok()
            .map(|i| Line::Info(Box::new(i)));
    }
    if let Some(rest) = line.strip_prefix(PROGRESS_MARK) {
        let mut parts = rest.splitn(3, ' ');
        let vcodec = parts.next()?;
        let acodec = parts.next()?;
        let progress = serde_json::from_str(parts.next()?).ok()?;
        let stream = match (vcodec, acodec) {
            ("none", _) => StreamKind::Audio,
            (_, "none") => StreamKind::Video,
            _ => StreamKind::Combined,
        };
        return Some(Line::Progress { stream, progress });
    }
    if let Some(rest) = line.strip_prefix(POSTPROCESS_MARK) {
        let pp: RawPostProcess = serde_json::from_str(rest).ok()?;
        return Some(Line::PostProcess {
            started: pp.status.as_deref() == Some("started"),
            postprocessor: pp.postprocessor?,
        });
    }
    if let Some(rest) = line.strip_prefix(FILE_MARK) {
        return (!rest.is_empty()).then(|| Line::File(PathBuf::from(rest)));
    }
    None
}

/// The message of the last `ERROR:` line in yt-dlp's stderr.
pub fn last_error(stderr_lines: &[String]) -> Option<String> {
    stderr_lines
        .iter()
        .rev()
        .find_map(|l| l.strip_prefix("ERROR: "))
        .map(|s| s.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Lines captured from a real yt-dlp 2026.12.12 run (local HLS, video + audio).
    const INFO: &str = r#"[dropvid:info]{"id": "master", "title": "master", "duration": 6, "webpage_url": "http://127.0.0.1:8765/master.m3u8", "extractor": "generic"}"#;
    const VIDEO: &str = r#"[dropvid:progress]avc1.f4001f none {"status": "downloading", "downloaded_bytes": 64512, "total_bytes_estimate": 208652.0, "speed": 0, "fragment_index": 0, "fragment_count": 1}"#;
    const VIDEO_DONE: &str = r#"[dropvid:progress]avc1.f4001f none {"status": "finished", "downloaded_bytes": 176908, "total_bytes": 176908, "speed": 15801817.237728134}"#;
    const AUDIO: &str = r#"[dropvid:progress]none NA {"status": "downloading", "downloaded_bytes": 19364, "total_bytes_estimate": 138896.0, "speed": 0, "fragment_index": 0, "fragment_count": 4}"#;
    const PP: &str = r#"[dropvid:pp]{"status": "started", "postprocessor": "Merger"}"#;

    #[test]
    fn parses_info() {
        let Some(Line::Info(info)) = parse_line(INFO) else {
            panic!()
        };
        assert_eq!(info.title.as_deref(), Some("master"));
        assert_eq!(info.duration, Some(6.0));
        assert!(!info.is_live_or_upcoming());
    }

    #[test]
    fn parses_progress_and_stream_kind() {
        let Some(Line::Progress { stream, progress }) = parse_line(VIDEO) else {
            panic!()
        };
        assert_eq!(stream, StreamKind::Video);
        assert_eq!(progress.downloaded(), 64512);
        assert_eq!(progress.total(), Some(208652));
        let pct = progress.percent().unwrap();
        assert!((pct - 30.9).abs() < 0.1, "{pct}");

        let Some(Line::Progress { stream, progress }) = parse_line(AUDIO) else {
            panic!()
        };
        assert_eq!(stream, StreamKind::Audio);
        assert!(!progress.is_finished());

        let Some(Line::Progress { progress, .. }) = parse_line(VIDEO_DONE) else {
            panic!()
        };
        assert!(progress.is_finished());
        assert_eq!(progress.percent(), Some(100.0));
        assert_eq!(progress.total(), Some(176908));
    }

    #[test]
    fn parses_postprocess_and_file() {
        assert_eq!(
            parse_line(PP),
            Some(Line::PostProcess {
                started: true,
                postprocessor: "Merger".into()
            })
        );
        assert_eq!(
            parse_line("[dropvid:file]/tmp/out/My Video.mp4\r\n"),
            Some(Line::File(PathBuf::from("/tmp/out/My Video.mp4")))
        );
    }

    #[test]
    fn ignores_noise_and_garbage() {
        for l in [
            "",
            "[download] 10% of 5MiB",
            "[dropvid:info]{not json",
            "[dropvid:progress]avc1",
            "[dropvid:progress]a b not-json",
            "[dropvid:pp]{}",
            "[dropvid:file]",
        ] {
            assert_eq!(parse_line(l), None, "{l:?}");
        }
    }

    #[test]
    fn live_detection() {
        let live = VideoInfo {
            live_status: Some("is_live".into()),
            ..Default::default()
        };
        assert!(live.is_live_or_upcoming());
        let upcoming = VideoInfo {
            live_status: Some("is_upcoming".into()),
            ..Default::default()
        };
        assert!(upcoming.is_live_or_upcoming());
        let vod = VideoInfo {
            live_status: Some("was_live".into()),
            ..Default::default()
        };
        assert!(!vod.is_live_or_upcoming());
    }

    #[test]
    fn finds_last_error() {
        let lines = vec![
            "WARNING: something".to_owned(),
            "ERROR: [generic] missing: Unable to download webpage: HTTP Error 404".to_owned(),
        ];
        assert_eq!(
            last_error(&lines).as_deref(),
            Some("[generic] missing: Unable to download webpage: HTTP Error 404")
        );
        assert_eq!(last_error(&[]), None);
    }
}
