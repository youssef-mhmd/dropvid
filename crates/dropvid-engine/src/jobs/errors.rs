//! yt-dlp error lines → plain messages (PRD DL-7). The raw log stays available
//! behind "Details" in the UI.

/// (substrings to look for, lowercase; message). First match wins, so specific
/// cases come before generic ones ("Private video" also says "unavailable").
const RULES: &[(&[&str], &str)] = &[
    (&["private video"], "Video is private"),
    (
        &[
            "confirm your age",
            "age-restricted",
            "age restricted",
            "inappropriate for some users",
        ],
        "Age-restricted video — needs a login, which DropVid doesn't support",
    ),
    (
        &[
            "members-only",
            "members only",
            "join this channel",
            "channel's members",
        ],
        "Members-only video — not supported",
    ),
    (
        &["not a bot"],
        "YouTube asked to confirm you're not a bot — try again later",
    ),
    (
        &[
            "not available in your country",
            "in your country",
            "geo restrict",
            "geo-restrict",
        ],
        "Video unavailable in your region",
    ),
    (&["copyright"], "Video was removed for copyright reasons"),
    (
        &["has been terminated", "account associated with this video"],
        "Video unavailable — the channel was removed",
    ),
    (
        &["removed by the uploader", "has been removed"],
        "Video was removed",
    ),
    (
        &["premieres in", "live event will begin", "is upcoming"],
        "This video hasn't premiered yet",
    ),
    (
        &["requested format is not available"],
        "That quality isn't available for this video — try another",
    ),
    (
        &["http error 429", "too many requests"],
        "YouTube is limiting requests — try again later",
    ),
    (
        &["no space left", "disk full", "not enough space"],
        "Not enough disk space",
    ),
    (
        &["video unavailable", "this video is not available"],
        "Video unavailable",
    ),
    (
        &[
            "unable to download webpage",
            "unable to download api page",
            "timed out",
            "getaddrinfo",
            "name or service not known",
            "temporary failure in name resolution",
            "connection reset",
            "connection refused",
            "connection aborted",
            "network is unreachable",
            "no route to host",
            "ssl:",
            "http error 5",
        ],
        "Network error — check your connection and retry",
    ),
    (
        &["unable to extract", "nsig", "signature extraction"],
        "YouTube changed something — retry after DropVid's next engine update",
    ),
];

/// A plain message for yt-dlp's last `ERROR:` text (without the `ERROR: ` prefix).
pub fn friendly(error: &str) -> String {
    let lower = error.to_lowercase();
    RULES
        .iter()
        .find(|(needles, _)| needles.iter().any(|n| lower.contains(n)))
        .map(|(_, message)| (*message).to_owned())
        .unwrap_or_else(|| strip_extractor(error).to_owned())
}

/// `"[youtube] abc123: Something"` → `"Something"`.
fn strip_extractor(error: &str) -> &str {
    let Some(rest) = error.strip_prefix('[') else {
        return error.trim();
    };
    let Some((_, rest)) = rest.split_once("] ") else {
        return error.trim();
    };
    // An id before ": " has no spaces; a sentence with a colon does.
    match rest.split_once(": ") {
        Some((id, msg)) if !id.contains(' ') && !msg.is_empty() => msg.trim(),
        _ => rest.trim(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_errors() {
        // Messages as yt-dlp prints them (after "ERROR: ").
        let cases = [
            (
                "[youtube] abc: Private video. Sign in if you've been granted access to this video",
                "Video is private",
            ),
            (
                "[youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users.",
                "Age-restricted video — needs a login, which DropVid doesn't support",
            ),
            (
                "[youtube] abc: Join this channel to get access to members-only content like this video, and other exclusive perks.",
                "Members-only video — not supported",
            ),
            (
                "[youtube] abc: Sign in to confirm you’re not a bot. Use --cookies-from-browser or --cookies for the authentication.",
                "YouTube asked to confirm you're not a bot — try again later",
            ),
            (
                "[youtube] abc: The uploader has not made this video available in your country",
                "Video unavailable in your region",
            ),
            (
                "[youtube] abc: Video unavailable. This video is no longer available due to a copyright claim by X",
                "Video was removed for copyright reasons",
            ),
            (
                "[youtube] abc: Video unavailable. This video is no longer available because the YouTube account associated with this video has been terminated.",
                "Video unavailable — the channel was removed",
            ),
            (
                "[youtube] abc: Video unavailable. This video has been removed by the uploader",
                "Video was removed",
            ),
            (
                "[youtube] abc: Premieres in 3 hours",
                "This video hasn't premiered yet",
            ),
            (
                "[youtube] abc: Requested format is not available. Use --list-formats for a list of available formats",
                "That quality isn't available for this video — try another",
            ),
            (
                "Unable to download video data: HTTP Error 429: Too Many Requests",
                "YouTube is limiting requests — try again later",
            ),
            (
                "unable to write data: [Errno 28] No space left on device",
                "Not enough disk space",
            ),
            ("[youtube] abc: Video unavailable", "Video unavailable"),
            (
                "[youtube] abc: Unable to download webpage: <urlopen error [Errno -3] Temporary failure in name resolution> (caused by TransportError(...))",
                "Network error — check your connection and retry",
            ),
            (
                "Unable to download video data: HTTP Error 503: Service Unavailable",
                "Network error — check your connection and retry",
            ),
            (
                "[youtube] abc: Unable to extract nsig function code",
                "YouTube changed something — retry after DropVid's next engine update",
            ),
        ];
        for (raw, want) in cases {
            assert_eq!(friendly(raw), want, "{raw}");
        }
    }

    #[test]
    fn unknown_errors_keep_the_message_without_the_prefix() {
        assert_eq!(
            friendly("[youtube] abc123: Something new happened"),
            "Something new happened"
        );
        assert_eq!(
            friendly("[generic] Something odd: thing happened"),
            "Something odd: thing happened"
        );
        assert_eq!(friendly("  plain failure "), "plain failure");
    }
}
