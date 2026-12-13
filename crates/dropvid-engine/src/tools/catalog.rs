//! Where each tool comes from, per platform (PRD §6.4, decision D1).
//!
//! | Tool   | Windows / Linux                         | macOS                                  |
//! |--------|-----------------------------------------|----------------------------------------|
//! | yt-dlp | `yt-dlp/yt-dlp` latest + `SHA2-256SUMS` | same                                   |
//! | FFmpeg | `yt-dlp/FFmpeg-Builds` latest + `checksums.sha256` | `eugeneware/ffmpeg-static`, pinned tag + pinned SHA-256 |
//! | Deno   | `denoland/deno` latest + `<asset>.sha256sum` | same                                   |
//!
//! yt-dlp needs a JavaScript runtime to solve YouTube's challenges; without one
//! most formats are missing and downloads fail with HTTP 403. Deno is the
//! runtime yt-dlp enables by default.
//! The official `FFmpeg/FFmpeg` repo publishes no binaries. `yt-dlp/FFmpeg-Builds`
//! has no macOS builds, and the macOS source publishes no checksums, so its
//! SHA-256s are pinned here and change only with a DropVid release.

use crate::platform::{Arch, Os, Platform};
use crate::tools::ToolId;
use crate::{Error, Result};

/// How a release is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Release {
    /// The repo's latest release. SHA-256s come from `checksums_file` in that release.
    Latest { checksums_file: String },
    /// A fixed tag. SHA-256s are pinned in each [`AssetSpec`].
    Pinned { tag: String },
}

/// How a downloaded asset is packaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Archive {
    /// The asset is the executable itself.
    None,
    /// A single gzip-compressed executable.
    Gzip,
    Zip,
    TarXz,
}

/// A file to take out of an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSpec {
    /// For zip/tar: the entry whose path ends with these `/`-separated components
    /// (e.g. `bin/ffmpeg`). Ignored for [`Archive::None`] and [`Archive::Gzip`].
    pub archive_path: String,
    /// File name inside the tool's install directory.
    pub dest: String,
}

/// A release asset to download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetSpec {
    pub name: String,
    pub archive: Archive,
    pub files: Vec<FileSpec>,
    /// Set for [`Release::Pinned`] sources.
    pub pinned_sha256: Option<String>,
}

/// Everything needed to install one tool on one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSource {
    pub tool: ToolId,
    /// `owner/name` on github.com.
    pub repo: String,
    pub release: Release,
    pub assets: Vec<AssetSpec>,
    /// The file run to probe the installed version (`--version` / `-version`).
    pub main_file: String,
}

impl ToolSource {
    /// All files the install directory must contain.
    pub fn dest_files(&self) -> impl Iterator<Item = &str> {
        self.assets
            .iter()
            .flat_map(|a| a.files.iter().map(|f| f.dest.as_str()))
    }
}

/// macOS FFmpeg build (FFmpeg 6.1.1) from `eugeneware/ffmpeg-static`, tag `b6.1.1`.
const MACOS_FFMPEG_TAG: &str = "b6.1.1";
const MACOS_FFMPEG_SHA256: [(&str, &str); 4] = [
    (
        "ffmpeg-darwin-arm64.gz",
        "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa",
    ),
    (
        "ffprobe-darwin-arm64.gz",
        "d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be",
    ),
    (
        "ffmpeg-darwin-x64.gz",
        "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106",
    ),
    (
        "ffprobe-darwin-x64.gz",
        "d4da574d6e2e197bd259b47d69cf262df9e312af24ad960444f6d806d3d4c186",
    ),
];

/// The sources for every managed tool on `platform`, in install order.
pub fn catalog(platform: Platform) -> Result<Vec<ToolSource>> {
    Ok(vec![yt_dlp(platform), ffmpeg(platform)?, deno(platform)])
}

fn yt_dlp(p: Platform) -> ToolSource {
    let asset = match (p.os, p.arch) {
        (Os::Windows, Arch::X86_64) => "yt-dlp.exe",
        (Os::Windows, Arch::Aarch64) => "yt-dlp_arm64.exe",
        (Os::MacOs, _) => "yt-dlp_macos", // universal binary
        (Os::Linux, Arch::X86_64) => "yt-dlp_linux",
        (Os::Linux, Arch::Aarch64) => "yt-dlp_linux_aarch64",
    };
    let exe = p.exe("yt-dlp");
    ToolSource {
        tool: ToolId::YtDlp,
        repo: "yt-dlp/yt-dlp".into(),
        release: Release::Latest {
            checksums_file: "SHA2-256SUMS".into(),
        },
        assets: vec![AssetSpec {
            name: asset.into(),
            archive: Archive::None,
            files: vec![FileSpec {
                archive_path: String::new(),
                dest: exe.clone(),
            }],
            pinned_sha256: None,
        }],
        main_file: exe,
    }
}

fn deno(p: Platform) -> ToolSource {
    let target = match (p.os, p.arch) {
        (Os::Windows, Arch::X86_64) => "x86_64-pc-windows-msvc",
        (Os::Windows, Arch::Aarch64) => "aarch64-pc-windows-msvc",
        (Os::MacOs, Arch::X86_64) => "x86_64-apple-darwin",
        (Os::MacOs, Arch::Aarch64) => "aarch64-apple-darwin",
        (Os::Linux, Arch::X86_64) => "x86_64-unknown-linux-gnu",
        (Os::Linux, Arch::Aarch64) => "aarch64-unknown-linux-gnu",
    };
    let asset = format!("deno-{target}.zip");
    let exe = p.exe("deno");
    ToolSource {
        tool: ToolId::Deno,
        repo: "denoland/deno".into(),
        release: Release::Latest {
            // Deno publishes one checksum file per asset.
            checksums_file: format!("{asset}.sha256sum"),
        },
        assets: vec![AssetSpec {
            name: asset,
            archive: Archive::Zip,
            files: vec![FileSpec {
                archive_path: exe.clone(),
                dest: exe.clone(),
            }],
            pinned_sha256: None,
        }],
        main_file: exe,
    }
}

fn ffmpeg(p: Platform) -> Result<ToolSource> {
    let ffmpeg = p.exe("ffmpeg");
    let ffprobe = p.exe("ffprobe");

    let (asset, archive) = match (p.os, p.arch) {
        (Os::Windows, Arch::X86_64) => ("ffmpeg-master-latest-win64-gpl.zip", Archive::Zip),
        (Os::Windows, Arch::Aarch64) => ("ffmpeg-master-latest-winarm64-gpl.zip", Archive::Zip),
        (Os::Linux, Arch::X86_64) => ("ffmpeg-master-latest-linux64-gpl.tar.xz", Archive::TarXz),
        (Os::Linux, Arch::Aarch64) => {
            ("ffmpeg-master-latest-linuxarm64-gpl.tar.xz", Archive::TarXz)
        }
        (Os::MacOs, arch) => return macos_ffmpeg(arch, ffmpeg, ffprobe),
    };
    Ok(ToolSource {
        tool: ToolId::Ffmpeg,
        repo: "yt-dlp/FFmpeg-Builds".into(),
        release: Release::Latest {
            checksums_file: "checksums.sha256".into(),
        },
        assets: vec![AssetSpec {
            name: asset.into(),
            archive,
            files: vec![
                FileSpec {
                    archive_path: format!("bin/{ffmpeg}"),
                    dest: ffmpeg.clone(),
                },
                FileSpec {
                    archive_path: format!("bin/{ffprobe}"),
                    dest: ffprobe,
                },
            ],
            pinned_sha256: None,
        }],
        main_file: ffmpeg,
    })
}

fn macos_ffmpeg(arch: Arch, ffmpeg: String, ffprobe: String) -> Result<ToolSource> {
    let arch = match arch {
        Arch::X86_64 => "x64",
        Arch::Aarch64 => "arm64",
    };
    let asset = |stem: &str, dest: &str| -> Result<AssetSpec> {
        let name = format!("{stem}-darwin-{arch}.gz");
        let sha = MACOS_FFMPEG_SHA256
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, sha)| (*sha).to_owned())
            .ok_or_else(|| Error::ChecksumMissing {
                asset: name.clone(),
            })?;
        Ok(AssetSpec {
            name,
            archive: Archive::Gzip,
            files: vec![FileSpec {
                archive_path: String::new(),
                dest: dest.to_owned(),
            }],
            pinned_sha256: Some(sha),
        })
    };
    Ok(ToolSource {
        tool: ToolId::Ffmpeg,
        repo: "eugeneware/ffmpeg-static".into(),
        release: Release::Pinned {
            tag: MACOS_FFMPEG_TAG.into(),
        },
        assets: vec![asset("ffmpeg", &ffmpeg)?, asset("ffprobe", &ffprobe)?],
        main_file: ffmpeg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Platform; 6] = [
        Platform::new(Os::Windows, Arch::X86_64),
        Platform::new(Os::Windows, Arch::Aarch64),
        Platform::new(Os::MacOs, Arch::X86_64),
        Platform::new(Os::MacOs, Arch::Aarch64),
        Platform::new(Os::Linux, Arch::X86_64),
        Platform::new(Os::Linux, Arch::Aarch64),
    ];

    #[test]
    fn every_platform_has_every_tool() {
        for p in ALL {
            let sources = catalog(p).unwrap();
            assert_eq!(
                sources.iter().map(|s| s.tool).collect::<Vec<_>>(),
                ToolId::ALL
            );
            for s in &sources {
                assert!(!s.assets.is_empty(), "{p} {}", s.tool);
                assert!(
                    s.dest_files().any(|f| f == s.main_file),
                    "{p} {}: main file not installed",
                    s.tool
                );
                for a in &s.assets {
                    assert!(!a.name.is_empty());
                    match &s.release {
                        Release::Pinned { .. } => {
                            let sha = a.pinned_sha256.as_deref().unwrap();
                            assert_eq!(sha.len(), 64);
                            assert!(sha.bytes().all(|b| b.is_ascii_hexdigit()));
                        }
                        Release::Latest { .. } => assert!(a.pinned_sha256.is_none()),
                    }
                }
            }
        }
    }

    #[test]
    fn ffmpeg_ships_ffprobe_everywhere() {
        for p in ALL {
            let ff = catalog(p).unwrap().remove(1);
            let files: Vec<_> = ff.dest_files().collect();
            assert!(files.contains(&p.exe("ffmpeg").as_str()), "{p}");
            assert!(files.contains(&p.exe("ffprobe").as_str()), "{p}");
        }
    }

    #[test]
    fn windows_executables_have_exe_suffix() {
        let p = Platform::new(Os::Windows, Arch::X86_64);
        for s in catalog(p).unwrap() {
            assert!(s.dest_files().all(|f| f.ends_with(".exe")));
        }
    }
}
