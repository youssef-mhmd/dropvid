//! Which links DropVid can download (PRD EN-10, UI-4, UI-5).
//!
//! The engine is the source of truth for "is this supported" — the UI only guesses
//! intent from drag types (CLAUDE.md). Adding a site means adding a [`Provider`].

mod youtube;

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use url::Url;

pub use youtube::YouTubeProvider;

/// What a URL points at, as far as the provider can tell from the URL alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Playlist,
    Channel,
    Live,
    /// On a supported site, but not a video (home page, search, settings…).
    NotAVideo,
}

impl fmt::Display for MediaKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MediaKind::Video => "video",
            MediaKind::Playlist => "playlist",
            MediaKind::Channel => "channel",
            MediaKind::Live => "live stream",
            MediaKind::NotAVideo => "page that isn't a video",
        })
    }
}

/// Lists of videos DropVid can browse (PRD DL-9, DL-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectionKind {
    Playlist,
    Channel,
}

impl fmt::Display for CollectionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CollectionKind::Playlist => "playlist",
            CollectionKind::Channel => "channel",
        })
    }
}

/// Which list of a channel to browse (DL-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelTab {
    #[default]
    Videos,
    Shorts,
    /// Past live streams.
    Streams,
}

/// A provider's verdict on one URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    pub kind: MediaKind,
    /// The URL to hand to yt-dlp. For [`MediaKind::Video`], stripped of playlist
    /// and tracking parameters; for playlists, the playlist page; for channels,
    /// the channel's home without a tab.
    pub canonical: Option<Url>,
    /// For channels: the tab the link pointed at, if any.
    pub tab: Option<ChannelTab>,
}

/// A site DropVid can download from.
pub trait Provider: Send + Sync + 'static {
    /// Stable id, e.g. `"youtube"`.
    fn id(&self) -> &'static str;
    /// Name shown to users, e.g. `"YouTube"`.
    fn display_name(&self) -> &'static str;
    /// True if `url` belongs to this site (host check only).
    fn matches(&self, url: &Url) -> bool;
    /// What kind of page `url` is. Only called when [`Provider::matches`] is true.
    fn classify(&self, url: &Url) -> Classified;
    /// Extra yt-dlp arguments for this site (before `--`).
    fn ytdlp_args(&self) -> Vec<String> {
        Vec::new()
    }
    /// True for a playlist entry the site marks as gone or private by its title
    /// alone, e.g. YouTube's "[Private video]" (DL-9).
    fn is_unavailable_title(&self, title: &str) -> bool {
        let _ = title;
        false
    }
    /// The page that lists a channel's `tab`, from the canonical channel URL.
    fn channel_tab_url(&self, channel: &Url, tab: ChannelTab) -> Url {
        let _ = tab;
        channel.clone()
    }
}

/// A link that a provider accepted as a single video. Only [`Registry::validate`]
/// creates these, so holding one means the URL was checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupportedUrl {
    provider: &'static str,
    provider_name: &'static str,
    url: Url,
}

impl SupportedUrl {
    pub fn provider(&self) -> &'static str {
        self.provider
    }
    pub fn provider_name(&self) -> &'static str {
        self.provider_name
    }
    /// Canonical URL passed to yt-dlp.
    pub fn url(&self) -> &Url {
        &self.url
    }
}

/// A link that a provider accepted as a playlist or channel. Only
/// [`Registry::validate`] creates these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupportedCollection {
    provider: &'static str,
    provider_name: &'static str,
    kind: CollectionKind,
    url: Url,
    /// For channels: the tab the link pointed at.
    tab: Option<ChannelTab>,
}

impl SupportedCollection {
    pub fn provider(&self) -> &'static str {
        self.provider
    }
    pub fn provider_name(&self) -> &'static str {
        self.provider_name
    }
    pub fn kind(&self) -> CollectionKind {
        self.kind
    }
    /// Canonical playlist page, or the channel's home.
    pub fn url(&self) -> &Url {
        &self.url
    }
    pub fn tab(&self) -> Option<ChannelTab> {
        self.tab
    }
}

/// Result of checking dropped or pasted text (PRD UI-5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Validation {
    Supported(SupportedUrl),
    /// A playlist or channel to browse (DL-9, DL-10).
    Collection(SupportedCollection),
    /// A link, but to a site no provider handles.
    UnsupportedSite {
        host: String,
    },
    /// A supported site, but nothing DropVid can download (live stream, home page…).
    UnsupportedKind {
        provider_name: &'static str,
        kind: MediaKind,
    },
    /// No http(s) link in the text.
    NotALink,
}

impl Validation {
    /// One-line message for the UI and CLI.
    pub fn message(&self) -> String {
        match self {
            Validation::Supported(s) => format!("{} video", s.provider_name),
            Validation::Collection(c) => format!("{} {}", c.provider_name, c.kind),
            Validation::UnsupportedSite { host } => format!("{host} isn't supported yet"),
            Validation::UnsupportedKind {
                provider_name,
                kind: MediaKind::NotAVideo,
            } => format!("That {provider_name} link isn't a video"),
            Validation::UnsupportedKind {
                provider_name,
                kind,
            } => format!("{provider_name} {kind}s aren't supported yet"),
            Validation::NotALink => "That's not a link".to_owned(),
        }
    }
}

/// The providers DropVid knows about.
#[derive(Clone)]
pub struct Registry {
    providers: Vec<Arc<dyn Provider>>,
}

impl Default for Registry {
    /// v1: YouTube only.
    fn default() -> Self {
        Self::new(vec![Arc::new(YouTubeProvider)])
    }
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.providers.iter().map(|p| p.id()))
            .finish()
    }
}

impl Registry {
    pub fn new(providers: Vec<Arc<dyn Provider>>) -> Self {
        Self { providers }
    }

    pub fn provider(&self, id: &str) -> Option<&dyn Provider> {
        self.providers
            .iter()
            .find(|p| p.id() == id)
            .map(|p| p.as_ref())
    }

    /// Checks dropped or pasted text: finds the first link and asks the providers.
    pub fn validate(&self, text: &str) -> Validation {
        let Some(url) = extract_url(text) else {
            return Validation::NotALink;
        };
        let Some(provider) = self.providers.iter().find(|p| p.matches(&url)) else {
            return Validation::UnsupportedSite {
                host: url.host_str().unwrap_or_default().to_owned(),
            };
        };
        let classified = provider.classify(&url);
        let collection = |kind, url| {
            Validation::Collection(SupportedCollection {
                provider: provider.id(),
                provider_name: provider.display_name(),
                kind,
                url,
                tab: classified.tab,
            })
        };
        match (classified.kind, classified.canonical.clone()) {
            (MediaKind::Video, Some(url)) => Validation::Supported(SupportedUrl {
                provider: provider.id(),
                provider_name: provider.display_name(),
                url,
            }),
            (MediaKind::Playlist, Some(url)) => collection(CollectionKind::Playlist, url),
            (MediaKind::Channel, Some(url)) => collection(CollectionKind::Channel, url),
            (MediaKind::Live, _) => Validation::UnsupportedKind {
                provider_name: provider.display_name(),
                kind: MediaKind::Live,
            },
            _ => Validation::UnsupportedKind {
                provider_name: provider.display_name(),
                kind: MediaKind::NotAVideo,
            },
        }
    }

    /// The page yt-dlp lists for `collection`: the playlist itself, or the
    /// channel's `tab` (default: the tab the link pointed at, else Videos).
    pub fn listing_url(&self, collection: &SupportedCollection, tab: Option<ChannelTab>) -> Url {
        match collection.kind {
            CollectionKind::Playlist => collection.url.clone(),
            CollectionKind::Channel => {
                let tab = tab.or(collection.tab).unwrap_or_default();
                match self.provider(collection.provider) {
                    Some(p) => p.channel_tab_url(&collection.url, tab),
                    None => collection.url.clone(),
                }
            }
        }
    }
}

/// First `http(s)://` link in `text`; also accepts a bare `www.` host.
///
/// Handles what drags and pastes deliver: `text/uri-list` (one URL per line, `#`
/// comments), `text/x-moz-url` (URL then title), or prose containing a link.
pub fn extract_url(text: &str) -> Option<Url> {
    const TRIM: &[char] = &[
        '<', '>', '(', ')', '[', ']', '{', '}', '"', '\'', ',', '.', ';', '!', '?', '`',
    ];
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .find_map(|token| {
            let token = token.trim_matches(TRIM);
            let lower = token.to_ascii_lowercase();
            let start = lower.find("https://").or_else(|| lower.find("http://"));
            let candidate = match start {
                Some(i) => token.get(i..)?.to_owned(),
                None if lower.starts_with("www.") => format!("https://{token}"),
                None => return None,
            };
            let url = Url::parse(&candidate).ok()?;
            (matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some_and(|h| h.contains('.')))
            .then_some(url)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_urls_from_drop_payloads() {
        let cases = [
            (
                "https://youtu.be/dQw4w9WgXcQ",
                Some("https://youtu.be/dQw4w9WgXcQ"),
            ),
            (
                "# from browser\r\nhttps://www.youtube.com/watch?v=dQw4w9WgXcQ\r\n",
                Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            ),
            (
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ\nRick Astley - Never Gonna Give You Up",
                Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            ),
            (
                "check this out (https://youtu.be/dQw4w9WgXcQ).",
                Some("https://youtu.be/dQw4w9WgXcQ"),
            ),
            ("<https://youtu.be/abc>", Some("https://youtu.be/abc")),
            (
                "www.youtube.com/watch?v=x",
                Some("https://www.youtube.com/watch?v=x"),
            ),
            ("HTTPS://YOUTU.BE/X", Some("https://youtu.be/X")),
            (
                "first http://a.com then https://b.com",
                Some("http://a.com/"),
            ),
            ("just some words", None),
            ("", None),
            ("file:///home/me/video.mp4", None),
            ("ftp://example.com/x", None),
            ("javascript:alert(1)", None),
            ("http://localhost", None),
        ];
        for (text, want) in cases {
            assert_eq!(
                extract_url(text).map(String::from).as_deref(),
                want,
                "{text:?}"
            );
        }
    }

    #[test]
    fn validates_through_registry() {
        let r = Registry::default();
        assert!(matches!(
            r.validate("https://youtu.be/dQw4w9WgXcQ"),
            Validation::Supported(s) if s.provider() == "youtube"
                && s.url().as_str() == "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        ));
        assert_eq!(
            r.validate("https://vimeo.com/123"),
            Validation::UnsupportedSite {
                host: "vimeo.com".into()
            }
        );
        assert!(matches!(
            r.validate("https://www.youtube.com/playlist?list=PL123"),
            Validation::Collection(c) if c.kind() == CollectionKind::Playlist
                && c.url().as_str() == "https://www.youtube.com/playlist?list=PL123"
        ));
        assert!(matches!(
            r.validate("https://www.youtube.com/@Some/shorts"),
            Validation::Collection(c) if c.kind() == CollectionKind::Channel
                && c.url().as_str() == "https://www.youtube.com/@Some"
                && c.tab() == Some(ChannelTab::Shorts)
        ));
        assert_eq!(
            r.validate("https://www.youtube.com/@Some/live"),
            Validation::UnsupportedKind {
                provider_name: "YouTube",
                kind: MediaKind::Live
            }
        );
        assert_eq!(r.validate("hello"), Validation::NotALink);
    }

    #[test]
    fn messages_are_human() {
        let r = Registry::default();
        assert_eq!(r.validate("hello").message(), "That's not a link");
        assert_eq!(
            r.validate("https://www.youtube.com/playlist?list=PL1")
                .message(),
            "YouTube playlist"
        );
        assert_eq!(
            r.validate("https://www.youtube.com/@Some").message(),
            "YouTube channel"
        );
        assert_eq!(
            r.validate("https://www.youtube.com/@Some/live").message(),
            "YouTube live streams aren't supported yet"
        );
        assert_eq!(
            r.validate("https://www.youtube.com/").message(),
            "That YouTube link isn't a video"
        );
    }

    #[test]
    fn listing_urls() {
        let r = Registry::default();
        let collection = |text: &str| match r.validate(text) {
            Validation::Collection(c) => c,
            other => panic!("{other:?}"),
        };
        let channel = collection("https://www.youtube.com/@Some/shorts");
        assert_eq!(
            r.listing_url(&channel, None).as_str(),
            "https://www.youtube.com/@Some/shorts"
        );
        assert_eq!(
            r.listing_url(&channel, Some(ChannelTab::Streams)).as_str(),
            "https://www.youtube.com/@Some/streams"
        );
        let home = collection("https://youtube.com/channel/UCabc/featured");
        assert_eq!(
            r.listing_url(&home, None).as_str(),
            "https://www.youtube.com/channel/UCabc/videos"
        );
        let playlist = collection("https://music.youtube.com/playlist?list=PLx&si=y");
        assert_eq!(
            r.listing_url(&playlist, Some(ChannelTab::Shorts)).as_str(),
            "https://www.youtube.com/playlist?list=PLx"
        );
    }
}
