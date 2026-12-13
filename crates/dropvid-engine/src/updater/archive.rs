//! Taking executables out of downloaded assets. Blocking; run in `spawn_blocking`.
//!
//! Only the requested files are written, to paths we choose — entry paths from the
//! archive are matched, never used as output paths, so archives can't write outside
//! the install directory.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Component, Path};

use crate::tools::{Archive, AssetSpec, FileSpec};
use crate::{Error, Result};

/// Extracts `asset.files` from the downloaded file at `src` into `out_dir`.
pub fn extract(asset: &AssetSpec, src: &Path, out_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(out_dir).map_err(|e| Error::io(out_dir, e))?;
    match asset.archive {
        Archive::None | Archive::Gzip => {
            let [file] = asset.files.as_slice() else {
                return Err(Error::archive(&asset.name, "expected exactly one file"));
            };
            let input = open(src)?;
            if asset.archive == Archive::Gzip {
                write_out(
                    flate2::read::GzDecoder::new(input),
                    out_dir,
                    file,
                    &asset.name,
                )
            } else {
                write_out(input, out_dir, file, &asset.name)
            }
        }
        Archive::Zip => extract_zip(asset, src, out_dir),
        Archive::TarXz => extract_tar_xz(asset, src, out_dir),
    }
}

fn extract_zip(asset: &AssetSpec, src: &Path, out_dir: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(open(src)?).map_err(|e| Error::archive(&asset.name, e))?;
    let mut found = vec![false; asset.files.len()];
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| Error::archive(&asset.name, e))?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        if let Some(idx) = match_file(&asset.files, &path) {
            write_out(entry, out_dir, &asset.files[idx], &asset.name)?;
            found[idx] = true;
        }
    }
    all_found(asset, &found)
}

fn extract_tar_xz(asset: &AssetSpec, src: &Path, out_dir: &Path) -> Result<()> {
    let xz = lzma_rust2::XzReader::new(open(src)?, true);
    let mut tar = tar::Archive::new(xz);
    let mut found = vec![false; asset.files.len()];
    let entries = tar.entries().map_err(|e| Error::archive(&asset.name, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::archive(&asset.name, e))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| Error::archive(&asset.name, e))?
            .into_owned();
        if let Some(idx) = match_file(&asset.files, &path) {
            write_out(entry, out_dir, &asset.files[idx], &asset.name)?;
            found[idx] = true;
        }
    }
    all_found(asset, &found)
}

/// Index of the file spec whose `archive_path` components are a suffix of `path`'s.
fn match_file(files: &[FileSpec], path: &Path) -> Option<usize> {
    let comps: Vec<&str> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    files.iter().position(|f| {
        let want: Vec<&str> = f
            .archive_path
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        !want.is_empty() && comps.ends_with(&want)
    })
}

fn all_found(asset: &AssetSpec, found: &[bool]) -> Result<()> {
    match asset.files.iter().zip(found).find(|(_, ok)| !**ok) {
        Some((f, _)) => Err(Error::archive(
            &asset.name,
            format!("{} not found in archive", f.archive_path),
        )),
        None => Ok(()),
    }
}

fn open(path: &Path) -> Result<BufReader<File>> {
    File::open(path)
        .map(BufReader::new)
        .map_err(|e| Error::io(path, e))
}

fn write_out(mut reader: impl Read, out_dir: &Path, file: &FileSpec, asset: &str) -> Result<()> {
    if !crate::tools::is_safe_file_name(&file.dest) {
        return Err(Error::archive(
            asset,
            format!("bad file name {}", file.dest),
        ));
    }
    let dest = out_dir.join(&file.dest);
    let mut out = File::create(&dest).map_err(|e| Error::io(&dest, e))?;
    io::copy(&mut reader, &mut out).map_err(|e| Error::archive(asset, e))?;
    out.sync_all().map_err(|e| Error::io(&dest, e))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;

    pub fn tar_xz(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (path, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, path, *data).unwrap();
        }
        let tar = tar.into_inner().unwrap();
        let mut xz =
            lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
        xz.write_all(&tar).unwrap();
        xz.finish().unwrap()
    }

    pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (path, data) in entries {
            w.start_file(*path, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    pub fn gzip(data: &[u8]) -> Vec<u8> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(data).unwrap();
        gz.finish().unwrap()
    }

    fn ffmpeg_asset(archive: Archive) -> AssetSpec {
        AssetSpec {
            name: "ffmpeg-build".into(),
            archive,
            files: vec![
                FileSpec {
                    archive_path: "bin/ffmpeg".into(),
                    dest: "ffmpeg".into(),
                },
                FileSpec {
                    archive_path: "bin/ffprobe".into(),
                    dest: "ffprobe".into(),
                },
            ],
            pinned_sha256: None,
        }
    }

    fn run(asset: &AssetSpec, bytes: &[u8]) -> (tempfile::TempDir, Result<()>) {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("download");
        std::fs::write(&src, bytes).unwrap();
        let res = extract(asset, &src, &tmp.path().join("out"));
        (tmp, res)
    }

    const ENTRIES: &[(&str, &[u8])] = &[
        ("ffmpeg-master/LICENSE.txt", b"license"),
        ("ffmpeg-master/bin/ffmpeg", b"FFMPEG"),
        ("ffmpeg-master/bin/ffplay", b"FFPLAY"),
        ("ffmpeg-master/bin/ffprobe", b"FFPROBE"),
    ];

    #[test]
    fn tar_xz_extracts_requested_files_only() {
        let (tmp, res) = run(&ffmpeg_asset(Archive::TarXz), &tar_xz(ENTRIES));
        res.unwrap();
        let out = tmp.path().join("out");
        assert_eq!(std::fs::read(out.join("ffmpeg")).unwrap(), b"FFMPEG");
        assert_eq!(std::fs::read(out.join("ffprobe")).unwrap(), b"FFPROBE");
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 2);
    }

    #[test]
    fn zip_extracts_requested_files() {
        let (tmp, res) = run(&ffmpeg_asset(Archive::Zip), &zip(ENTRIES));
        res.unwrap();
        assert_eq!(
            std::fs::read(tmp.path().join("out/ffprobe")).unwrap(),
            b"FFPROBE"
        );
    }

    #[test]
    fn missing_entry_is_an_error() {
        let (_tmp, res) = run(
            &ffmpeg_asset(Archive::TarXz),
            &tar_xz(&[("x/bin/ffmpeg", b"F")]),
        );
        assert!(matches!(res, Err(Error::Archive { .. })), "{res:?}");
    }

    #[test]
    fn suffix_match_needs_whole_components() {
        // "notbin/ffmpeg" must not match "bin/ffmpeg".
        let (_tmp, res) = run(
            &ffmpeg_asset(Archive::Zip),
            &zip(&[("x/notbin/ffmpeg", b"F"), ("x/bin/ffprobe", b"P")]),
        );
        assert!(res.is_err());
    }

    #[test]
    fn garbage_archive_is_an_error() {
        let (_tmp, res) = run(&ffmpeg_asset(Archive::TarXz), b"not an archive");
        assert!(res.is_err());
        let (_tmp, res) = run(&ffmpeg_asset(Archive::Zip), b"not an archive");
        assert!(res.is_err());
    }

    #[test]
    fn gzip_and_raw_single_files() {
        let spec = |archive| AssetSpec {
            name: "a".into(),
            archive,
            files: vec![FileSpec {
                archive_path: String::new(),
                dest: "tool".into(),
            }],
            pinned_sha256: None,
        };
        let (tmp, res) = run(&spec(Archive::Gzip), &gzip(b"GZ"));
        res.unwrap();
        assert_eq!(std::fs::read(tmp.path().join("out/tool")).unwrap(), b"GZ");

        let (tmp, res) = run(&spec(Archive::None), b"RAW");
        res.unwrap();
        assert_eq!(std::fs::read(tmp.path().join("out/tool")).unwrap(), b"RAW");
    }
}
