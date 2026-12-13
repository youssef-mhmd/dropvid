//! Talking to GitHub releases over plain `github.com` URLs (not the REST API).
//!
//! - **Latest tag:** `GET /<repo>/releases/latest/download/<file>` answers with a
//!   redirect to `/<repo>/releases/download/<tag>/<file>`; we read the tag from it
//!   without following. This avoids the REST API's 60 requests/hour limit (PRD R1).
//! - **Files:** fetched from the tag-pinned URL, so the checksum file and the assets
//!   always come from the same release even if a new one is published mid-update.
//!
//! Only HTTPS to `github.com` and `*.githubusercontent.com` is allowed, including
//! on redirects (PRD NF-4). Plain-HTTP loopback is allowed only when the client was
//! built for a loopback base URL (tests).

use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::redirect::Policy;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use url::{Host, Url};

use crate::tools::is_safe_file_name;
use crate::{Error, Result};

/// Timeout for the check requests (redirect probe, checksum file) (PRD EN-5).
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A download fails if no bytes arrive for this long.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Upper bounds, to fail fast on a wrong URL instead of filling the disk.
const MAX_TEXT_BYTES: usize = 1024 * 1024;
const MAX_ASSET_BYTES: u64 = 1024 * 1024 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone)]
pub struct ReleaseClient {
    base: Url,
    allow_loopback_http: bool,
    /// Follows allow-listed redirects (downloads).
    http: reqwest::Client,
    /// Never follows redirects (tag discovery).
    probe: reqwest::Client,
}

impl ReleaseClient {
    /// Client for `https://github.com`.
    pub fn new() -> Result<Self> {
        let base =
            Url::parse("https://github.com/").map_err(|e| Error::DisallowedUrl(e.to_string()))?;
        Self::with_base_url(base)
    }

    /// Client for another base URL. Must be HTTPS on an allowed host, or a loopback
    /// address (used by tests with a local mock server).
    pub fn with_base_url(mut base: Url) -> Result<Self> {
        let allow_loopback_http = is_loopback(&base);
        if !is_allowed(&base, allow_loopback_http) {
            return Err(Error::DisallowedUrl(base.to_string()));
        }
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let builder = || {
            reqwest::Client::builder()
                .user_agent(crate::user_agent())
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
                .https_only(!allow_loopback_http)
        };
        let build_err = |e: reqwest::Error| Error::network(&base, &e);
        let http = builder()
            .redirect(redirect_policy(allow_loopback_http))
            .build()
            .map_err(build_err)?;
        let probe = builder()
            .redirect(Policy::none())
            .build()
            .map_err(build_err)?;
        Ok(Self {
            base,
            allow_loopback_http,
            http,
            probe,
        })
    }

    /// `https://github.com/<repo>/releases/download/<tag>/<file>`.
    pub fn asset_url(&self, repo: &str, tag: &str, file: &str) -> Result<Url> {
        if !is_safe_repo(repo) || !is_safe_file_name(tag) || !is_safe_file_name(file) {
            return Err(Error::BadRelease(format!(
                "unsafe release path {repo} {tag} {file}"
            )));
        }
        self.base
            .join(&format!("{repo}/releases/download/{tag}/{file}"))
            .map_err(|e| Error::BadRelease(e.to_string()))
    }

    /// Tag of `repo`'s latest release, read from the `releases/latest/download/<file>`
    /// redirect. `file` must exist in that release (use its checksum file).
    pub async fn latest_tag(&self, repo: &str, file: &str) -> Result<String> {
        if !is_safe_repo(repo) || !is_safe_file_name(file) {
            return Err(Error::BadRelease(format!("unsafe path {repo} {file}")));
        }
        let url = self
            .base
            .join(&format!("{repo}/releases/latest/download/{file}"))
            .map_err(|e| Error::BadRelease(e.to_string()))?;
        let resp = self
            .probe
            .get(url.clone())
            .timeout(CHECK_TIMEOUT)
            .send()
            .await
            .map_err(|e| net_err(&url, e))?;
        let status = resp.status();
        if !status.is_redirection() {
            return Err(Error::HttpStatus {
                url: url.to_string(),
                status: status.as_u16(),
            });
        }
        let location = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| Error::BadRelease(format!("redirect without Location from {url}")))?;
        let target = url
            .join(location)
            .map_err(|e| Error::BadRelease(format!("bad Location {location:?}: {e}")))?;
        tag_from_download_url(&target, repo, file)
    }

    /// Downloads a small text file (checksum list) from a release.
    pub async fn fetch_text(&self, repo: &str, tag: &str, file: &str) -> Result<String> {
        let url = self.asset_url(repo, tag, file)?;
        let resp = self.get_ok(&url, Some(CHECK_TIMEOUT)).await?;
        if resp
            .content_length()
            .is_some_and(|n| n > MAX_TEXT_BYTES as u64)
        {
            return Err(Error::BadRelease(format!("{file} is too large")));
        }
        let bytes = resp.bytes().await.map_err(|e| net_err(&url, e))?;
        if bytes.len() > MAX_TEXT_BYTES {
            return Err(Error::BadRelease(format!("{file} is too large")));
        }
        String::from_utf8(bytes.to_vec())
            .map_err(|_| Error::BadRelease(format!("{file} is not UTF-8")))
    }

    /// Streams a release asset to `dest`, hashing as it goes. Returns the lowercase
    /// hex SHA-256 of what was written. `progress(downloaded, total)` is throttled.
    pub async fn download(
        &self,
        url: &Url,
        dest: &Path,
        mut progress: impl FnMut(u64, Option<u64>),
    ) -> Result<String> {
        let resp = self.get_ok(url, None).await?;
        let total = resp.content_length();
        if total.is_some_and(|n| n > MAX_ASSET_BYTES) {
            return Err(Error::BadRelease(format!("{url} is too large")));
        }

        let mut file = tokio::fs::File::create(dest)
            .await
            .map_err(|e| Error::io(dest, e))?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0u64;
        let mut last_report = Instant::now();
        progress(0, total);

        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| net_err(url, e))?;
            downloaded += chunk.len() as u64;
            if downloaded > MAX_ASSET_BYTES {
                return Err(Error::BadRelease(format!("{url} is too large")));
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|e| Error::io(dest, e))?;
            if last_report.elapsed() >= PROGRESS_INTERVAL {
                progress(downloaded, total);
                last_report = Instant::now();
            }
        }
        file.flush().await.map_err(|e| Error::io(dest, e))?;
        file.sync_all().await.map_err(|e| Error::io(dest, e))?;
        progress(downloaded, total);
        Ok(hex::encode(hasher.finalize()))
    }

    async fn get_ok(&self, url: &Url, timeout: Option<Duration>) -> Result<reqwest::Response> {
        if !is_allowed(url, self.allow_loopback_http) {
            return Err(Error::DisallowedUrl(url.to_string()));
        }
        let mut req = self.http.get(url.clone());
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        let resp = req.send().await.map_err(|e| net_err(url, e))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::HttpStatus {
                url: url.to_string(),
                status: status.as_u16(),
            });
        }
        Ok(resp)
    }
}

fn net_err(url: &Url, source: reqwest::Error) -> Error {
    Error::network(url, &source)
}

fn redirect_policy(allow_loopback_http: bool) -> Policy {
    Policy::custom(move |attempt| {
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if is_allowed(attempt.url(), allow_loopback_http) {
            attempt.follow()
        } else {
            let url = attempt.url().to_string();
            attempt.error(format!("redirect to disallowed URL {url}"))
        }
    })
}

/// HTTPS to github.com / *.githubusercontent.com; loopback (any scheme of http/https)
/// only when `allow_loopback` is set.
pub(crate) fn is_allowed(url: &Url, allow_loopback: bool) -> bool {
    if allow_loopback && is_loopback(url) && matches!(url.scheme(), "http" | "https") {
        return true;
    }
    url.scheme() == "https"
        && match url.host() {
            Some(Host::Domain(d)) => {
                let d = d.to_ascii_lowercase();
                d == "github.com" || d.ends_with(".githubusercontent.com")
            }
            _ => false,
        }
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}

/// `owner/name` with safe characters.
fn is_safe_repo(repo: &str) -> bool {
    matches!(repo.split_once('/'), Some((o, n)) if is_safe_file_name(o) && is_safe_file_name(n))
}

/// Extracts `<tag>` from `…/<repo>/releases/download/<tag>/<file>`.
fn tag_from_download_url(url: &Url, repo: &str, file: &str) -> Result<String> {
    let bad = || Error::BadRelease(format!("unexpected redirect target {url}"));
    let segments: Vec<&str> = url.path_segments().ok_or_else(bad)?.collect();
    let n = segments.len();
    if n < 6 {
        return Err(bad());
    }
    let (owner, name) = repo.split_once('/').ok_or_else(bad)?;
    let tail = &segments[n - 6..];
    let matches = tail[0].eq_ignore_ascii_case(owner)
        && tail[1].eq_ignore_ascii_case(name)
        && tail[2] == "releases"
        && tail[3] == "download"
        && tail[5] == file;
    let tag = tail[4];
    if matches && is_safe_file_name(tag) {
        Ok(tag.to_owned())
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn allow_list() {
        assert!(is_allowed(&url("https://github.com/a/b"), false));
        assert!(is_allowed(
            &url("https://release-assets.githubusercontent.com/x"),
            false
        ));
        assert!(is_allowed(
            &url("https://objects.githubusercontent.com/x"),
            false
        ));
        assert!(!is_allowed(&url("http://github.com/a/b"), false));
        assert!(!is_allowed(&url("https://evil.com/github.com"), false));
        assert!(!is_allowed(&url("https://github.com.evil.com/"), false));
        assert!(!is_allowed(
            &url("https://githubusercontent.com.evil/"),
            false
        ));
        assert!(!is_allowed(&url("http://127.0.0.1:1234/"), false));
        assert!(is_allowed(&url("http://127.0.0.1:1234/"), true));
        assert!(is_allowed(&url("http://[::1]:1234/"), true));
        assert!(!is_allowed(&url("http://10.0.0.1/"), true));
        assert!(!is_allowed(&url("file:///etc/passwd"), true));
    }

    #[test]
    fn base_url_must_be_allowed() {
        assert!(ReleaseClient::with_base_url(url("https://example.com/")).is_err());
        assert!(ReleaseClient::with_base_url(url("http://127.0.0.1:9/")).is_ok());
        assert!(ReleaseClient::new().is_ok());
    }

    #[test]
    fn tag_from_redirect() {
        let u = url("https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/SHA2-256SUMS");
        assert_eq!(
            tag_from_download_url(&u, "yt-dlp/yt-dlp", "SHA2-256SUMS").unwrap(),
            "2026.12.12"
        );
        let u = url(
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/checksums.sha256",
        );
        assert_eq!(
            tag_from_download_url(&u, "yt-dlp/FFmpeg-Builds", "checksums.sha256").unwrap(),
            "latest"
        );
    }

    #[test]
    fn tag_from_redirect_rejects_mismatches() {
        let cases = [
            "https://github.com/other/repo/releases/download/1.0/SHA2-256SUMS",
            "https://github.com/yt-dlp/yt-dlp/releases/download/1.0/other-file",
            "https://github.com/yt-dlp/yt-dlp/releases/tag/1.0/SHA2-256SUMS",
            "https://github.com/yt-dlp/yt-dlp/releases/download/%2E%2E/SHA2-256SUMS",
            "https://github.com/login",
        ];
        for c in cases {
            assert!(
                tag_from_download_url(&url(c), "yt-dlp/yt-dlp", "SHA2-256SUMS").is_err(),
                "{c}"
            );
        }
    }

    #[test]
    fn asset_url_rejects_traversal() {
        let c = ReleaseClient::new().unwrap();
        assert_eq!(
            c.asset_url("yt-dlp/yt-dlp", "2026.12.12", "yt-dlp_linux")
                .unwrap()
                .as_str(),
            "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux"
        );
        assert!(c.asset_url("yt-dlp/yt-dlp", "..", "x").is_err());
        assert!(c.asset_url("yt-dlp/yt-dlp", "1", "../x").is_err());
        assert!(c.asset_url("../yt-dlp", "1", "x").is_err());
    }
}
