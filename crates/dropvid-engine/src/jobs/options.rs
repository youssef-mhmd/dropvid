//! Download options and the yt-dlp command line built from them (PRD DL-4, EN-9).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Quality presets (PRD story 5, DL-4). A height preset takes the best stream
/// at or below that height, so a 720p video asked for at 1080p still downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    #[serde(rename = "best")]
    Best,
    #[serde(rename = "2160p")]
    P2160,
    #[serde(rename = "1440p")]
    P1440,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
    #[serde(rename = "480p")]
    P480,
    #[serde(rename = "360p")]
    P360,
    #[serde(rename = "audio")]
    AudioOnly,
}

impl Quality {
    /// The height cap of a resolution preset; `None` for Best and audio only.
    pub fn max_height(self) -> Option<u32> {
        match self {
            Self::P2160 => Some(2160),
            Self::P1440 => Some(1440),
            Self::P1080 => Some(1080),
            Self::P720 => Some(720),
            Self::P480 => Some(480),
            Self::P360 => Some(360),
            Self::Best | Self::AudioOnly => None,
        }
    }
}

impl std::str::FromStr for Quality {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "best" => Ok(Self::Best),
            "2160p" | "2160" | "4k" => Ok(Self::P2160),
            "1440p" | "1440" | "2k" => Ok(Self::P1440),
            "1080p" | "1080" => Ok(Self::P1080),
            "720p" | "720" => Ok(Self::P720),
            "480p" | "480" => Ok(Self::P480),
            "360p" | "360" => Ok(Self::P360),
            "audio" | "audio-only" => Ok(Self::AudioOnly),
            other => Err(format!(
                "unknown quality {other:?} (best, 2160p, 1440p, 1080p, 720p, 480p, 360p, audio)"
            )),
        }
    }
}

/// Container for video downloads (PRD §6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    /// MP4 when the streams fit without re-encoding, otherwise MKV (DL-4).
    #[default]
    Mp4,
    Mkv,
}

/// Format for audio-only downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    /// Usually a straight copy of YouTube's AAC stream — no re-encoding.
    #[default]
    M4a,
    /// Re-encoded with FFmpeg.
    Mp3,
}

impl std::str::FromStr for AudioFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "m4a" => Ok(Self::M4a),
            "mp3" => Ok(Self::Mp3),
            other => Err(format!("unknown audio format {other:?} (m4a, mp3)")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadOptions {
    pub quality: Quality,
    pub container: Container,
    pub audio_format: AudioFormat,
    /// Where finished files go.
    pub output_dir: PathBuf,
}

impl DownloadOptions {
    pub fn new(output_dir: impl Into<PathBuf>) -> Self {
        Self {
            quality: Quality::default(),
            container: Container::default(),
            audio_format: AudioFormat::default(),
            output_dir: output_dir.into(),
        }
    }
}

/// Marker prefixes on yt-dlp's stdout lines we ask it to print.
pub(crate) const INFO_MARK: &str = "[dropvid:info]";
pub(crate) const PROGRESS_MARK: &str = "[dropvid:progress]";
pub(crate) const POSTPROCESS_MARK: &str = "[dropvid:pp]";
pub(crate) const FILE_MARK: &str = "[dropvid:file]";

/// Everything that varies per run.
pub(crate) struct ArgsInput<'a> {
    pub ffmpeg_dir: &'a Path,
    pub deno: &'a Path,
    pub job_dir: &'a Path,
    pub cache_dir: &'a Path,
    pub options: &'a DownloadOptions,
    pub provider_args: &'a [String],
    pub url: &'a url::Url,
}

/// The full yt-dlp argument vector. Never passed through a shell (CLAUDE.md).
/// Only the managed Deno, never one on `PATH`. YouTube needs a JavaScript runtime
/// for its challenges; without one formats go missing and downloads get HTTP 403.
/// yt-dlp splits the value at the first `:`, so Windows paths are fine.
pub(crate) fn push_js_runtime(args: &mut Vec<OsString>, deno: &Path) {
    args.push("--no-js-runtimes".into());
    args.push("--js-runtimes".into());
    let mut runtime = OsString::from("deno:");
    runtime.push(deno);
    args.push(runtime);
}

pub(crate) fn ytdlp_args(input: &ArgsInput<'_>) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    let mut push = |a: &str| args.push(a.into());

    // Reproducible behavior: ignore user config, DropVid owns updates (EN-9).
    for a in [
        "--ignore-config",
        "--no-update",
        "--no-playlist",
        "--newline",
        "--progress",
        "--no-mtime",
        "--no-colors",
    ] {
        push(a);
    }

    // Format selection (DL-4).
    let merge = match input.options.container {
        Container::Mp4 => "mp4/mkv",
        Container::Mkv => "mkv",
    };
    match input.options.quality {
        Quality::Best => {
            push("-f");
            push("bv*+ba/b");
            // MP4 chosen: among the highest resolution/frame rate, prefer streams
            // that fit MP4 without re-encoding (H.264/AV1 + AAC) over WebM
            // (VP9 + Opus), which would force the MKV fallback.
            if input.options.container == Container::Mp4 {
                push("-S");
                push("res,fps,ext:mp4:m4a");
            }
            push("--merge-output-format");
            push(merge);
        }
        Quality::P2160
        | Quality::P1440
        | Quality::P1080
        | Quality::P720
        | Quality::P480
        | Quality::P360 => {
            let height = input.options.quality.max_height().unwrap_or(1080);
            // Prefer ≤ height, then H.264/AAC so MP4 needs no re-encode.
            let sort = format!("res:{height},vcodec:h264,acodec:aac");
            for a in [
                "-f",
                "bv*+ba/b",
                "-S",
                &sort,
                "--merge-output-format",
                merge,
            ] {
                push(a);
            }
        }
        Quality::AudioOnly => {
            let fmt = match input.options.audio_format {
                AudioFormat::M4a => "m4a",
                AudioFormat::Mp3 => "mp3",
            };
            for a in ["-f", "ba[ext=m4a]/ba/b", "-x", "--audio-format", fmt] {
                push(a);
            }
        }
    }

    // Machine-readable output.
    let info = format!(
        "video:{INFO_MARK}%(.{{id,title,duration,thumbnail,uploader,channel,live_status,is_live,webpage_url,extractor}})j"
    );
    let file = format!("after_move:{FILE_MARK}%(filepath)s");
    let progress = format!(
        "download:{PROGRESS_MARK}%(info.vcodec)s %(info.acodec)s %(progress.{{status,downloaded_bytes,total_bytes,total_bytes_estimate,speed,eta,fragment_index,fragment_count}})j"
    );
    let pp = format!("postprocess:{POSTPROCESS_MARK}%(progress.{{status,postprocessor}})j");
    for a in [
        "--print",
        &info,
        "--print",
        &file,
        "--progress-template",
        &progress,
        "--progress-template",
        &pp,
        "-o",
        "%(title).150B.%(ext)s",
    ] {
        push(a);
    }

    args.push("--ffmpeg-location".into());
    args.push(input.ffmpeg_dir.into());
    push_js_runtime(&mut args, input.deno);
    args.push("--cache-dir".into());
    args.push(input.cache_dir.into());
    let mut home = OsString::from("home:");
    home.push(input.job_dir);
    args.push("-P".into());
    args.push(home);

    for a in input.provider_args {
        args.push(a.into());
    }
    // `--` so the URL can never be read as an option (NF-4).
    args.push("--".into());
    args.push(input.url.as_str().into());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(options: &DownloadOptions) -> Vec<String> {
        let url = url::Url::parse("https://www.youtube.com/watch?v=dQw4w9WgXcQ").unwrap();
        ytdlp_args(&ArgsInput {
            ffmpeg_dir: Path::new("/bin/ff"),
            deno: Path::new("/bin/deno/deno"),
            job_dir: Path::new("/out/.dropvid-1"),
            cache_dir: Path::new("/cache"),
            options,
            provider_args: &["--extra".into()],
            url: &url,
        })
        .into_iter()
        .map(|a| a.into_string().unwrap())
        .collect()
    }

    fn value_of<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    }

    #[test]
    fn required_safety_flags() {
        let args = build(&DownloadOptions::new("/out"));
        for flag in [
            "--ignore-config",
            "--no-update",
            "--no-playlist",
            "--newline",
        ] {
            assert!(args.iter().any(|a| a == flag), "missing {flag}");
        }
        assert_eq!(value_of(&args, "--ffmpeg-location"), Some("/bin/ff"));
        assert_eq!(
            value_of(&args, "--js-runtimes"),
            Some("deno:/bin/deno/deno"),
            "managed Deno for YouTube's challenges"
        );
        let clear = args.iter().position(|a| a == "--no-js-runtimes").unwrap();
        let set = args.iter().position(|a| a == "--js-runtimes").unwrap();
        assert!(clear < set, "defaults (Deno on PATH) are cleared first");
        assert_eq!(value_of(&args, "-P"), Some("home:/out/.dropvid-1"));
        let n = args.len();
        assert_eq!(args[n - 2], "--");
        assert_eq!(args[n - 1], "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(args[n - 3], "--extra", "provider args go before --");
    }

    #[test]
    fn quality_presets() {
        let mut o = DownloadOptions::new("/out");
        let args = build(&o);
        assert_eq!(value_of(&args, "-f"), Some("bv*+ba/b"));
        assert_eq!(value_of(&args, "--merge-output-format"), Some("mp4/mkv"));
        assert_eq!(value_of(&args, "-S"), Some("res,fps,ext:mp4:m4a"));

        o.container = Container::Mkv;
        let args = build(&o);
        assert_eq!(value_of(&args, "-S"), None, "MKV takes any codec");
        assert_eq!(value_of(&args, "--merge-output-format"), Some("mkv"));

        o.quality = Quality::P720;
        o.container = Container::Mkv;
        let args = build(&o);
        assert_eq!(
            value_of(&args, "-S"),
            Some("res:720,vcodec:h264,acodec:aac")
        );
        assert_eq!(value_of(&args, "--merge-output-format"), Some("mkv"));

        o.quality = Quality::P2160;
        let args = build(&o);
        assert_eq!(
            value_of(&args, "-S"),
            Some("res:2160,vcodec:h264,acodec:aac")
        );
        o.quality = Quality::P360;
        let args = build(&o);
        assert_eq!(
            value_of(&args, "-S"),
            Some("res:360,vcodec:h264,acodec:aac")
        );

        o.quality = Quality::AudioOnly;
        o.audio_format = AudioFormat::Mp3;
        let args = build(&o);
        assert!(args.iter().any(|a| a == "-x"));
        assert_eq!(value_of(&args, "--audio-format"), Some("mp3"));
        assert_eq!(value_of(&args, "--merge-output-format"), None);
    }

    #[test]
    fn parses_cli_values() {
        assert_eq!("720p".parse::<Quality>(), Ok(Quality::P720));
        assert_eq!("AUDIO".parse::<Quality>(), Ok(Quality::AudioOnly));
        assert_eq!("4K".parse::<Quality>(), Ok(Quality::P2160));
        assert_eq!("1440".parse::<Quality>(), Ok(Quality::P1440));
        assert_eq!("480p".parse::<Quality>(), Ok(Quality::P480));
        assert!("8k".parse::<Quality>().is_err());
        assert_eq!("mp3".parse::<AudioFormat>(), Ok(AudioFormat::Mp3));
    }
}
