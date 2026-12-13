//! Browsing playlists and channels (PRD DL-9, DL-10): one page of entries at a
//! time from `yt-dlp --flat-playlist`, without downloading anything.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;
use url::Url;

use crate::jobs::{Failure, FailureKind, friendly_error, process, progress};
use crate::providers::{CollectionKind, Registry, Validation};
use crate::tools::ToolId;
use crate::updater::{UpdateReport, Updater};

/// Entries per page when the caller doesn't say.
pub const DEFAULT_PAGE: usize = 30;
/// Most entries one call may ask for.
pub const MAX_PAGE: usize = 100;
/// A listing that takes longer than this is given up.
const TIMEOUT: Duration = Duration::from_secs(120);
/// yt-dlp's JSON for one page is small; anything bigger is not what we asked for.
const MAX_JSON: u64 = 32 * 1024 * 1024;
const STDERR_TAIL: usize = 200;

/// The playlist or channel being browsed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CollectionInfo {
    pub kind: CollectionKind,
    pub title: Option<String>,
    /// Who made the playlist; for a channel, its name.
    pub channel: Option<String>,
    /// Number of videos, when the site says (playlists usually do, channels don't).
    pub count: Option<u64>,
    /// Channel avatar or playlist cover.
    pub thumbnail: Option<String>,
}

/// One video in a listing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: Option<String>,
    /// Canonical video link: pass it to `start_download` as is.
    pub url: String,
    pub title: Option<String>,
    /// Seconds.
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub channel: Option<String>,
    pub view_count: Option<u64>,
}

/// One page of a listing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    pub info: CollectionInfo,
    pub entries: Vec<Entry>,
    /// 1-based position of the first entry asked for.
    pub start: usize,
    /// Whether asking for the next page may return more.
    pub has_more: bool,
    /// Entries on this page left out because they can't be downloaded: private,
    /// deleted, members-only or sign-in only, live now or upcoming.
    pub hidden: usize,
}

/// A page plus the update check that ran before it (for the footer).
#[derive(Debug, Clone)]
pub struct Listed {
    pub page: Page,
    pub report: UpdateReport,
}

pub(crate) struct ListRequest<'a> {
    pub kind: CollectionKind,
    pub url: &'a Url,
    pub provider_args: &'a [String],
    pub cache_dir: &'a Path,
    pub start: usize,
    pub count: usize,
}

/// Runs yt-dlp for one page. Like a download, it gets its binaries from the
/// updater (EN-2): the check is fail-open and shared with concurrent callers.
pub(crate) async fn list(
    updater: &Updater,
    registry: &Registry,
    req: ListRequest<'_>,
) -> Result<Listed, Failure> {
    let ready = updater.ensure_ready().await.map_err(|e| Failure {
        kind: FailureKind::EngineUnavailable,
        message: "Couldn't install the download engine — check your connection".into(),
        details: Some(e.to_string()),
    })?;
    let (Some(ytdlp), Some(deno)) = (
        ready.lease.executable(ToolId::YtDlp),
        ready.lease.executable(ToolId::Deno),
    ) else {
        return Err(Failure {
            kind: FailureKind::EngineUnavailable,
            message: "The download engine is incomplete".into(),
            details: None,
        });
    };
    let start = req.start.max(1);
    let count = req.count.clamp(1, MAX_PAGE);
    let args = ytdlp_args(&req, &deno, start, count);
    tracing::debug!(?args, "listing with yt-dlp");

    let output = match tokio::time::timeout(TIMEOUT, run(&ytdlp, &args)).await {
        Ok(output) => output?,
        Err(_) => {
            return Err(Failure {
                kind: FailureKind::Download,
                message: "The site took too long to answer — try again".into(),
                details: None,
            });
        }
    };
    let page = parse(registry, req.kind, &output, start, count).map_err(|e| Failure {
        kind: FailureKind::Download,
        message: "Couldn't read the list of videos".into(),
        details: Some(e),
    })?;
    // The lease is only needed while yt-dlp runs.
    drop(ready.lease);
    Ok(Listed {
        page,
        report: ready.report,
    })
}

/// `--flat-playlist -J` for entries `start..=start+count`: one more than asked,
/// to learn whether there is a next page.
fn ytdlp_args(req: &ListRequest<'_>, deno: &Path, start: usize, count: usize) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--ignore-config",
        "--no-update",
        "--no-colors",
        "--flat-playlist",
        "--dump-single-json",
        "--playlist-items",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(format!("{start}:{}", start + count).into());
    args.push("--cache-dir".into());
    args.push(req.cache_dir.into());
    crate::jobs::push_js_runtime(&mut args, deno);
    for a in req.provider_args {
        args.push(a.into());
    }
    // `--` so the URL can never be read as an option (NF-4).
    args.push("--".into());
    args.push(req.url.as_str().into());
    args
}

/// Runs yt-dlp to completion and returns its stdout. Killed with its children if
/// the caller gives up (timeout, window closed).
async fn run(exe: &Path, args: &[OsString]) -> Result<Vec<u8>, Failure> {
    let mut child = process::command(exe, args).spawn().map_err(|e| Failure {
        kind: FailureKind::EngineUnavailable,
        message: "Couldn't start the download engine".into(),
        details: Some(format!("{}: {e}", exe.display())),
    })?;
    let mut guard = process::KillOnDrop::new(child.id());
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(Failure {
            kind: FailureKind::Download,
            message: "Couldn't read the download engine's output".into(),
            details: None,
        });
    };
    let read_out = async {
        let mut buf = Vec::new();
        let read = stdout.take(MAX_JSON).read_to_end(&mut buf).await;
        read.map(|_| buf)
    };
    let read_err = async {
        let mut buf = Vec::new();
        let _ = stderr.take(MAX_JSON).read_to_end(&mut buf).await;
        buf
    };
    let (out, err, status) = tokio::join!(read_out, read_err, child.wait());
    guard.disarm();

    let err = String::from_utf8_lossy(&err);
    let mut lines: Vec<String> = err.lines().map(str::to_owned).collect();
    if lines.len() > STDERR_TAIL {
        lines.drain(..lines.len() - STDERR_TAIL);
    }
    let failed = |message: String| Failure {
        kind: FailureKind::Download,
        message,
        details: Some(lines.join("\n")),
    };
    match status {
        Ok(s) if s.success() => {}
        _ => {
            let message = progress::last_error(&lines)
                .map(|e| friendly_error(&e))
                .unwrap_or_else(|| "Couldn't list the videos".to_owned());
            return Err(failed(message));
        }
    }
    out.map_err(|e| failed(format!("Couldn't read the list of videos: {e}")))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawList {
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    playlist_count: Option<u64>,
    thumbnails: Vec<RawThumb>,
    entries: Vec<serde_json::Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawEntry {
    id: Option<String>,
    url: Option<String>,
    webpage_url: Option<String>,
    title: Option<String>,
    duration: Option<f64>,
    thumbnails: Vec<RawThumb>,
    thumbnail: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    view_count: Option<u64>,
    live_status: Option<String>,
    availability: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawThumb {
    url: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

/// yt-dlp's `-J` output → a page. Entries that aren't single supported videos
/// (e.g. a playlist inside a channel) are left out.
fn parse(
    registry: &Registry,
    kind: CollectionKind,
    json: &[u8],
    start: usize,
    count: usize,
) -> Result<Page, String> {
    let raw: RawList = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let has_more = raw.entries.len() > count;
    let mut entries = Vec::new();
    let mut hidden = 0;
    for value in raw.entries.into_iter().take(count) {
        let Ok(e) = serde_json::from_value::<RawEntry>(value) else {
            continue;
        };
        match entry(registry, e) {
            Kept::Entry(e) => entries.push(e),
            Kept::Unavailable => hidden += 1,
            Kept::NotAVideo => {}
        }
    }
    let channel = raw.channel.or(raw.uploader);
    let info = CollectionInfo {
        kind,
        title: match kind {
            // yt-dlp titles a channel tab "Name - Videos".
            CollectionKind::Channel => channel.clone().or(raw.title),
            CollectionKind::Playlist => raw.title,
        },
        channel,
        count: raw.playlist_count,
        thumbnail: match kind {
            CollectionKind::Channel => avatar(&raw.thumbnails),
            CollectionKind::Playlist => preview(&raw.thumbnails),
        },
    };
    Ok(Page {
        info,
        entries,
        start,
        has_more,
        hidden,
    })
}

enum Kept {
    Entry(Entry),
    /// A video DropVid can't download (DL-9: hidden, but counted).
    Unavailable,
    /// Not a single video (a playlist inside a channel…): left out silently.
    NotAVideo,
}

fn entry(registry: &Registry, e: RawEntry) -> Kept {
    let Some(link) = e.url.as_deref().or(e.webpage_url.as_deref()) else {
        return Kept::NotAVideo;
    };
    let Validation::Supported(url) = registry.validate(link) else {
        return Kept::NotAVideo;
    };
    let live = matches!(e.live_status.as_deref(), Some("is_live" | "is_upcoming"));
    let restricted = matches!(
        e.availability.as_deref(),
        Some("private" | "premium_only" | "subscriber_only" | "needs_auth")
    );
    let gone = e.title.as_deref().is_some_and(|t| {
        registry
            .provider(url.provider())
            .is_some_and(|p| p.is_unavailable_title(t))
    });
    if live || restricted || gone {
        return Kept::Unavailable;
    }
    let thumbnail = preview(&e.thumbnails).or_else(|| e.thumbnail.filter(|t| is_https(t)));
    Kept::Entry(Entry {
        id: e.id,
        url: url.url().to_string(),
        title: e.title,
        duration: e.duration.filter(|d| d.is_finite() && *d > 0.0),
        thumbnail,
        channel: e.channel.or(e.uploader),
        view_count: e.view_count,
    })
}

fn is_https(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| u.scheme() == "https")
}

/// A card-sized thumbnail: the smallest at least 320 px wide, else the largest.
fn preview(thumbs: &[RawThumb]) -> Option<String> {
    let usable: Vec<(&str, u32)> = thumbs
        .iter()
        .filter_map(|t| Some((t.url.as_deref()?, t.width.unwrap_or(0))))
        .filter(|(u, _)| is_https(u))
        .collect();
    usable
        .iter()
        .filter(|(_, w)| *w >= 320)
        .min_by_key(|(_, w)| *w)
        .or_else(|| usable.iter().max_by_key(|(_, w)| *w))
        .map(|(u, _)| (*u).to_owned())
}

/// A channel's avatar: the largest square thumbnail (banners are wide).
fn avatar(thumbs: &[RawThumb]) -> Option<String> {
    thumbs
        .iter()
        .filter(|t| t.width.is_some() && t.width == t.height)
        .filter_map(|t| Some((t.url.as_deref()?, t.width.unwrap_or(0))))
        .filter(|(u, _)| is_https(u))
        .max_by_key(|(_, w)| *w)
        .map(|(u, _)| u.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(kind: CollectionKind, json: &str, count: usize) -> Page {
        parse(&Registry::default(), kind, json.as_bytes(), 1, count).unwrap()
    }

    // Trimmed from real yt-dlp 2026.12.12 output for a channel's Videos tab.
    const CHANNEL: &str = r#"{
        "id": "UCabc", "channel": "Some Channel", "title": "Some Channel - Videos",
        "uploader": "Some Channel", "playlist_count": null, "_type": "playlist",
        "thumbnails": [
            {"url": "https://yt3.example/banner", "width": 1060, "height": 175, "id": "0"},
            {"url": "https://yt3.example/avatar900", "width": 900, "height": 900, "id": "7"},
            {"url": "https://yt3.example/avatar_uncropped", "id": "avatar_uncropped"}
        ],
        "entries": [
            {"_type": "url", "ie_key": "Youtube", "id": "LE1G-j-CUIw",
             "url": "https://www.youtube.com/watch?v=LE1G-j-CUIw", "title": "First",
             "duration": 898, "view_count": 772000, "live_status": null,
             "thumbnails": [
                {"url": "https://i.ytimg.com/vi/LE1G-j-CUIw/hq720.jpg?a=1", "width": 360, "height": 202},
                {"url": "https://i.ytimg.com/vi/LE1G-j-CUIw/hq720.jpg?a=2", "width": 720, "height": 404}
             ]},
            {"_type": "url", "id": "CzMkJSoHn1U", "url": "https://www.youtube.com/shorts/CzMkJSoHn1U",
             "title": "A short", "duration": null,
             "thumbnails": [{"url": "https://i.ytimg.com/vi/CzMkJSoHn1U/frame0.jpg", "width": 405, "height": 720}]},
            {"_type": "url", "id": "upcomingxxx", "url": "https://www.youtube.com/watch?v=upcoming123",
             "title": "Soon", "live_status": "is_upcoming"},
            {"_type": "url", "url": "https://www.youtube.com/watch?v=private1234", "title": "[Private video]"},
            {"_type": "url", "url": "https://www.youtube.com/watch?v=members1234", "title": "Members",
             "availability": "subscriber_only"},
            {"_type": "url", "url": "https://www.youtube.com/watch?v=publicvideo", "title": "Fine",
             "availability": "public"},
            {"_type": "url", "url": "https://www.youtube.com/playlist?list=PLx", "title": "A playlist"},
            null
        ]
    }"#;

    #[test]
    fn parses_a_channel_page() {
        let p = page(CollectionKind::Channel, CHANNEL, 30);
        assert!(!p.has_more);
        assert_eq!(p.info.title.as_deref(), Some("Some Channel"));
        assert_eq!(p.info.channel.as_deref(), Some("Some Channel"));
        assert_eq!(p.info.count, None);
        assert_eq!(
            p.info.thumbnail.as_deref(),
            Some("https://yt3.example/avatar900")
        );
        let urls: Vec<&str> = p.entries.iter().map(|e| e.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://www.youtube.com/watch?v=LE1G-j-CUIw",
                "https://www.youtube.com/watch?v=CzMkJSoHn1U",
                "https://www.youtube.com/watch?v=publicvideo",
            ],
            "shorts get canonical links; the playlist and null are left out"
        );
        assert_eq!(p.hidden, 3, "upcoming, private and members-only");
        let first = &p.entries[0];
        assert_eq!(first.duration, Some(898.0));
        assert_eq!(first.view_count, Some(772_000));
        assert_eq!(
            first.thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/LE1G-j-CUIw/hq720.jpg?a=1")
        );
    }

    #[test]
    fn one_extra_entry_means_more() {
        let p = page(CollectionKind::Channel, CHANNEL, 2);
        assert!(p.has_more);
        assert_eq!(p.entries.len(), 2);
    }

    #[test]
    fn parses_a_playlist_page() {
        let json = r#"{
            "title": "Mix", "channel": "Music", "playlist_count": 182,
            "thumbnails": [{"url": "http://insecure.example/x.jpg", "width": 400, "height": 400}],
            "entries": [{"url": "https://www.youtube.com/watch?v=fOT0BUpITw8", "title": "Song",
                         "channel": "Artist", "duration": 235,
                         "thumbnails": [{"url": "https://i.ytimg.com/a.jpg", "width": 168, "height": 94},
                                        {"url": "https://i.ytimg.com/b.jpg", "width": 196, "height": 110}]}]
        }"#;
        let p = page(CollectionKind::Playlist, json, 30);
        assert_eq!(p.info.title.as_deref(), Some("Mix"));
        assert_eq!(p.info.channel.as_deref(), Some("Music"));
        assert_eq!(p.info.count, Some(182));
        assert_eq!(p.info.thumbnail, None, "only https images");
        let e = &p.entries[0];
        assert_eq!(e.channel.as_deref(), Some("Artist"));
        assert_eq!(
            e.thumbnail.as_deref(),
            Some("https://i.ytimg.com/b.jpg"),
            "the largest when none is 320 wide"
        );
    }

    #[test]
    fn bad_json_is_an_error() {
        assert!(
            parse(
                &Registry::default(),
                CollectionKind::Playlist,
                b"not json",
                1,
                30
            )
            .is_err()
        );
    }

    #[test]
    fn args_ask_for_one_extra_entry() {
        let url = Url::parse("https://www.youtube.com/@Some/videos").unwrap();
        let req = ListRequest {
            kind: CollectionKind::Channel,
            url: &url,
            provider_args: &[],
            cache_dir: Path::new("/cache"),
            start: 31,
            count: 30,
        };
        let args: Vec<String> = ytdlp_args(&req, Path::new("/bin/deno"), 31, 30)
            .into_iter()
            .map(|a| a.into_string().unwrap())
            .collect();
        for flag in ["--ignore-config", "--no-update", "--flat-playlist"] {
            assert!(args.iter().any(|a| a == flag), "missing {flag}");
        }
        let items = args.iter().position(|a| a == "--playlist-items").unwrap();
        assert_eq!(args[items + 1], "31:61");
        let n = args.len();
        assert_eq!(args[n - 2], "--");
        assert_eq!(args[n - 1], "https://www.youtube.com/@Some/videos");
    }
}
