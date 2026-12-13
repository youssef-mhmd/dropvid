//! YouTube (PRD EN-10). All YouTube URL rules live here and nowhere else (CLAUDE.md).

use url::Url;

use super::{Classified, MediaKind, Provider};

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
            ["watch", ..] => match query("v") {
                Some(id) => video(&id),
                None if query("list").is_some() => other(MediaKind::Playlist),
                None => other(MediaKind::NotAVideo),
            },
            ["playlist", ..] => other(MediaKind::Playlist),
            [prefix, id, ..] if VIDEO_PATHS.contains(prefix) => video(id),
            [first, .., "live"] if first.starts_with('@') || CHANNEL_PATHS.contains(first) => {
                other(MediaKind::Live)
            }
            [first, ..] if first.starts_with('@') || CHANNEL_PATHS.contains(first) => {
                other(MediaKind::Channel)
            }
            _ => other(MediaKind::NotAVideo),
        }
    }
}

fn other(kind: MediaKind) -> Classified {
    Classified {
        kind,
        canonical: None,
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
    fn other_kinds() {
        let cases = [
            (
                "https://www.youtube.com/playlist?list=PLabc",
                MediaKind::Playlist,
            ),
            (
                "https://www.youtube.com/watch?list=PLabc",
                MediaKind::Playlist,
            ),
            ("https://www.youtube.com/@SomeChannel", MediaKind::Channel),
            (
                "https://www.youtube.com/@SomeChannel/videos",
                MediaKind::Channel,
            ),
            ("https://www.youtube.com/channel/UCabc", MediaKind::Channel),
            ("https://www.youtube.com/c/Name", MediaKind::Channel),
            ("https://www.youtube.com/user/Name", MediaKind::Channel),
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
