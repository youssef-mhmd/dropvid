//! Shared test helpers: a mock github.com serving fake yt-dlp / FFmpeg / Deno releases.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;

use dropvid_engine::platform::{Arch, Os, Platform};
use dropvid_engine::updater::ReleaseClient;
use sha2::{Digest, Sha256};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const LINUX: Platform = Platform::new(Os::Linux, Arch::X86_64);
pub const YTDLP_REPO: &str = "yt-dlp/yt-dlp";
pub const YTDLP_SUMS: &str = "SHA2-256SUMS";
pub const YTDLP_ASSET: &str = "yt-dlp_linux";
pub const FF_REPO: &str = "yt-dlp/FFmpeg-Builds";
pub const FF_SUMS: &str = "checksums.sha256";
pub const FF_ASSET: &str = "ffmpeg-master-latest-linux64-gpl.tar.xz";
pub const DENO_REPO: &str = "denoland/deno";
pub const DENO_ASSET: &str = "deno-x86_64-unknown-linux-gnu.zip";
pub const DENO_SUMS: &str = "deno-x86_64-unknown-linux-gnu.zip.sha256sum";

pub fn sha256(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn fake_ytdlp(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho {version}\n").into_bytes()
}

pub fn fake_ffmpeg_tar_xz(version: &str) -> Vec<u8> {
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

pub fn fake_deno_zip(version: &str) -> Vec<u8> {
    let script =
        format!("#!/bin/sh\necho 'deno {version} (stable, release, x86_64-unknown-linux-gnu)'\n");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("deno", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(script.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

/// A mock github.com serving one release per repo.
pub struct Upstream {
    pub server: MockServer,
}

impl Upstream {
    pub async fn start() -> Self {
        Self {
            server: MockServer::start().await,
        }
    }

    pub fn client(&self) -> ReleaseClient {
        ReleaseClient::with_base_url(self.server.uri().parse().unwrap()).unwrap()
    }

    /// Publishes a release. `listed_sha` overrides the checksum written in the sums file.
    pub async fn release(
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

    pub async fn ytdlp(&self, tag: &str) {
        self.ytdlp_with(tag, fake_ytdlp(tag)).await;
    }

    /// Publishes a yt-dlp release whose binary is `script`.
    pub async fn ytdlp_with(&self, tag: &str, script: Vec<u8>) {
        self.release(YTDLP_REPO, tag, YTDLP_SUMS, YTDLP_ASSET, script, None)
            .await;
    }

    pub async fn ffmpeg(&self, build: &str) {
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

    pub async fn deno(&self, version: &str) {
        self.release(
            DENO_REPO,
            &format!("v{version}"),
            DENO_SUMS,
            DENO_ASSET,
            fake_deno_zip(version),
            None,
        )
        .await;
    }

    pub async fn reset(&self) {
        self.server.reset().await;
    }
}

/// A loopback URL nothing listens on.
pub fn dead_client() -> ReleaseClient {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    ReleaseClient::with_base_url(format!("http://127.0.0.1:{port}/").parse().unwrap()).unwrap()
}
