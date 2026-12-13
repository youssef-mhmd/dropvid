//! YouTube (PRD EN-10). All YouTube URL rules live here and nowhere else (CLAUDE.md).

use url::Url;

use super::{ChannelTab, Classified, MediaKind, Provider};

const HOSTS: &[&str] = &[
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtube-nocookie.com",
    "www.youtube-nocookie.com",
    "youtu.be",
];

/// Path prefixes followed by a video id: `/shorts/<id>`, `/embed/<id>`…
const VIDEO_PATHS: &[&str] = &["shorts", "embed", "v", "e", "live"];
/// Path prefixes for channels.
const CHANNEL_PATHS: &[&str] = &["channel", "c", "user"];

#[derive(Debug, Clone, Copy, Default)]
pub struct YouTubeProvider;

impl Provider for YouTubeProvider {
    fn id(&self) -> &'static str {
        "youtube"
    }

    fn display_name(&self) -> &'static str {
        "YouTube"
    }

    fn matches(&self, url: &Url) -> bool {
        url.host_str()
            .is_some_and(|h| HOSTS.iter().any(|known| h.eq_ignore_ascii_case(known)))
    }

    fn classify(&self, url: &Url) -> Classified {
        let segments: Vec<&str> = url
            .path_segments()
            .map(|s| s.filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let query = |key: &str| {
            url.query_pairs()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.into_owned())
        };
        let video = |id: &str| match canonical(id) {
            Some(url) => Classified {
                kind: MediaKind::Video,
                canonical: Some(url),
                tab: None,
            },
            None => other(MediaKind::NotAVideo),
        };
        let playlist = || match query("list").as_deref().and_then(playlist_url) {
            Some(url) => Classified {
                kind: MediaKind::Playlist,
                canonical: Some(url),
                tab: None,
            },
            None => other(MediaKind::NotAVideo),
        };

        if url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("youtu.be"))
        {
            return match segments.first() {
                Some(id) => video(id),
                None => other(MediaKind::NotAVideo),
            };
        }

        match segments.as_slice() {
            // A video opened from a playlist is still that one video.
            ["watch", ..] => match query("v") {
                Some(id) => video(&id),
                None => playlist(),
            },
            ["playlist", ..] => playlist(),
            [prefix, id, ..] if VIDEO_PATHS.contains(prefix) => video(id),
            [first, .., "live"] if first.starts_with('@') || CHANNEL_PATHS.contains(first) => {
                other(MediaKind::Live)
            }
            [handle, rest @ ..] if handle.starts_with('@') => channel(&[handle], rest),
            [prefix, name, rest @ ..] if CHANNEL_PATHS.contains(prefix) => {
                channel(&[prefix, name], rest)
            }
            _ => other(MediaKind::NotAVideo),
        }
    }

    fn is_unavailable_title(&self, title: &str) -> bool {
        matches!(
            title.trim(),
            "[Private video]" | "[Deleted video]" | "[Unavailable video]"
        )
    }

    fn channel_tab_url(&self, channel: &Url, tab: ChannelTab) -> Url {
        let mut url = channel.clone();
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.pop_if_empty().push(match tab {
                ChannelTab::Videos => "videos",
                ChannelTab::Shorts => "shorts",
                ChannelTab::Streams => "streams",
            });
        }
        url
    }
}

/// A channel link: `base` names the channel (`@handle`, `channel/UC…`), `rest`
/// may name a tab.
fn channel(base: &[&str], rest: &[&str]) -> Classified {
    let valid = base
        .iter()
        .all(|s| !matches!(*s, "" | "." | "..") && s.len() <= 200)
        && base.first().is_some_and(|s| *s != "@");
    let canonical = valid
        .then(|| Url::parse(&format!("https://www.youtube.com/{}", base.join("/"))).ok())
        .flatten();
    let Some(canonical) = canonical else {
        return other(MediaKind::NotAVideo);
    };
    Classified {
        kind: MediaKind::Channel,
        canonical: Some(canonical),
        tab: match rest.first() {
            Some(&"videos") => Some(ChannelTab::Videos),
            Some(&"shorts") => Some(ChannelTab::Shorts),
            Some(&"streams") => Some(ChannelTab::Streams),
            _ => None,
        },
    }
}

/// `https://www.youtube.com/playlist?list=<id>` for a well-formed playlist id.
fn playlist_url(id: &str) -> Option<Url> {
    let valid = (2..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return None;
    }
    Url::parse(&format!("https://www.youtube.com/playlist?list={id}")).ok()
}

fn other(kind: MediaKind) -> Classified {
    Classified {
        kind,
        canonical: None,
        tab: None,
    }
}

/// `https://www.youtube.com/watch?v=<id>` for a well-formed 11-character id.
fn canonical(id: &str) -> Option<Url> {
    let valid = id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return None;
    }
    Url::parse(&format!("https://www.youtube.com/watch?v={id}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "dQw4w9WgXcQ";

    fn classify(s: &str) -> (bool, MediaKind, Option<String>) {
        let url = Url::parse(s).unwrap();
        let p = YouTubeProvider;
        let c = p.classify(&url);
        (p.matches(&url), c.kind, c.canonical.map(String::from))
    }

    fn tab_of(s: &str) -> Option<ChannelTab> {
        YouTubeProvider.classify(&Url::parse(s).unwrap()).tab
    }

    #[test]
    fn video_urls() {
        let canonical = format!("https://www.youtube.com/watch?v={ID}");
        for url in [
            format!("https://www.youtube.com/watch?v={ID}"),
            format!("https://youtube.com/watch?v={ID}&t=42s"),
            format!("https://m.youtube.com/watch?v={ID}"),
            format!("https://music.youtube.com/watch?v={ID}&si=abc"),
            format!("https://www.youtube.com/watch?v={ID}&list=PLabc&index=3"),
            format!("https://www.youtube.com/watch?feature=share&v={ID}"),
            format!("https://youtu.be/{ID}"),
            format!("https://youtu.be/{ID}?si=tracking&t=10"),
            format!("https://www.youtube.com/shorts/{ID}"),
            format!("https://youtube.com/shorts/{ID}?feature=share"),
            format!("https://www.youtube.com/embed/{ID}"),
            format!("https://www.youtube-nocookie.com/embed/{ID}"),
            format!("https://www.youtube.com/live/{ID}"),
            format!("https://www.youtube.com/v/{ID}"),
            format!("http://WWW.YOUTUBE.COM/watch?v={ID}"),
        ] {
            assert_eq!(
                classify(&url),
                (true, MediaKind::Video, Some(canonical.clone())),
                "{url}"
            );
        }
    }

    #[test]
    fn playlist_urls() {
        let want = "https://www.youtube.com/playlist?list=PLabc_-9";
        for url in [
            "https://www.youtube.com/playlist?list=PLabc_-9",
            "https://youtube.com/playlist?list=PLabc_-9&si=tracking",
            "https://music.youtube.com/playlist?list=PLabc_-9",
            "https://m.youtube.com/watch?list=PLabc_-9",
        ] {
            assert_eq!(
                classify(url),
                (true, MediaKind::Playlist, Some(want.into())),
                "{url}"
            );
        }
        for url in [
            "https://www.youtube.com/playlist",
            "https://www.youtube.com/playlist?list=",
            "https://www.youtube.com/playlist?list=PL%22%3E",
        ] {
            assert_eq!(classify(url).1, MediaKind::NotAVideo, "{url}");
        }
    }

    #[test]
    fn channel_urls() {
        let cases = [
            (
                "https://www.youtube.com/@SomeChannel",
                "https://www.youtube.com/@SomeChannel",
                None,
            ),
            (
                "https://youtube.com/@SomeChannel/videos?si=x",
                "https://www.youtube.com/@SomeChannel",
                Some(ChannelTab::Videos),
            ),
            (
                "https://m.youtube.com/@SomeChannel/shorts",
                "https://www.youtube.com/@SomeChannel",
                Some(ChannelTab::Shorts),
            ),
            (
                "https://www.youtube.com/@SomeChannel/streams",
                "https://www.youtube.com/@SomeChannel",
                Some(ChannelTab::Streams),
            ),
            (
                "https://www.youtube.com/@SomeChannel/featured",
                "https://www.youtube.com/@SomeChannel",
                None,
            ),
            (
                "https://www.youtube.com/channel/UCabc/videos",
                "https://www.youtube.com/channel/UCabc",
                Some(ChannelTab::Videos),
            ),
            (
                "https://www.youtube.com/c/Name",
                "https://www.youtube.com/c/Name",
                None,
            ),
            (
                "https://www.youtube.com/user/Name",
                "https://www.youtube.com/user/Name",
                None,
            ),
            (
                "https://www.youtube.com/@%E4%B8%AD%E6%96%87",
                "https://www.youtube.com/@%E4%B8%AD%E6%96%87",
                None,
            ),
        ];
        for (url, canonical, tab) in cases {
            assert_eq!(
                classify(url),
                (true, MediaKind::Channel, Some(canonical.into())),
                "{url}"
            );
            assert_eq!(tab_of(url), tab, "{url}");
        }
        let tab = |base: &str, t| {
            YouTubeProvider
                .channel_tab_url(&Url::parse(base).unwrap(), t)
                .to_string()
        };
        assert_eq!(
            tab("https://www.youtube.com/@Some", ChannelTab::Videos),
            "https://www.youtube.com/@Some/videos"
        );
        assert_eq!(
            tab("https://www.youtube.com/channel/UCabc", ChannelTab::Streams),
            "https://www.youtube.com/channel/UCabc/streams"
        );
    }

    #[test]
    fn other_kinds() {
        let cases = [
            ("https://www.youtube.com/c", MediaKind::NotAVideo),
            ("https://www.youtube.com/@", MediaKind::NotAVideo),
            ("https://www.youtube.com/@SomeChannel/live", MediaKind::Live),
            (
                "https://www.youtube.com/channel/UCabc/live",
                MediaKind::Live,
            ),
            ("https://www.youtube.com/", MediaKind::NotAVideo),
            (
                "https://www.youtube.com/results?search_query=x",
                MediaKind::NotAVideo,
            ),
            (
                "https://www.youtube.com/feed/subscriptions",
                MediaKind::NotAVideo,
            ),
            ("https://www.youtube.com/watch", MediaKind::NotAVideo),
            (
                "https://www.youtube.com/watch?v=short",
                MediaKind::NotAVideo,
            ),
            (
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ%22%3E",
                MediaKind::NotAVideo,
            ),
            ("https://youtu.be/", MediaKind::NotAVideo),
            ("https://www.youtube.com/shorts/", MediaKind::NotAVideo),
        ];
        for (url, kind) in cases {
            let (matches, got, canonical) = classify(url);
            assert!(matches, "{url}");
            assert_eq!(got, kind, "{url}");
            assert_eq!(canonical, None, "{url}");
        }
    }

    #[test]
    fn unavailable_titles() {
        for t in [
            "[Private video]",
            "[Deleted video]",
            " [Unavailable video] ",
        ] {
            assert!(YouTubeProvider.is_unavailable_title(t), "{t}");
        }
        for t in ["Private video", "[Private video] reaction", "Song"] {
            assert!(!YouTubeProvider.is_unavailable_title(t), "{t}");
        }
    }

    #[test]
    fn other_sites_do_not_match() {
        for url in [
            "https://vimeo.com/1",
            "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ",
            "https://notyoutube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be.evil.com/dQw4w9WgXcQ",
        ] {
            assert!(!YouTubeProvider.matches(&Url::parse(url).unwrap()), "{url}");
        }
    }
}
