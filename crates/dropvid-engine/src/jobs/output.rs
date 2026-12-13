//! Final file names and moving finished files into place (PRD DL-5).

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

const MAX_NAME_BYTES: usize = 200;
const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file name that is valid on Windows, macOS and Linux, so files stay portable.
///
/// Replaces `<>:"/\|?*` and control characters, trims trailing dots/spaces,
/// avoids Windows device names and caps the length at 200 bytes (keeping the
/// extension).
pub fn sanitize_file_name(name: &str) -> String {
    let (stem, ext) = split_ext(name);
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_control()
                    || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    };
    let ext = clean(ext)
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned();
    // No leading dot (hidden file) and no trailing dot/space (invalid on Windows).
    let mut stem = clean(stem)
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned();
    if stem.is_empty() {
        stem = "video".to_owned();
    }
    let upper = stem.to_ascii_uppercase();
    let device = upper.split('.').next().unwrap_or("");
    if WINDOWS_RESERVED.contains(&device) {
        stem.insert(0, '_');
    }

    let ext_len = if ext.is_empty() { 0 } else { ext.len() + 1 };
    let budget = MAX_NAME_BYTES.saturating_sub(ext_len).max(1);
    if stem.len() > budget {
        let mut cut = budget;
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        stem.truncate(cut);
        stem = stem.trim_end_matches(['.', ' ']).to_owned();
    }

    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    }
}

/// `"My Video.mp4"` → (`"My Video"`, `"mp4"`). Extensions are at most 9 characters.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i + 1 < name.len() && name.len() - i <= 10 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

/// `dir/name`, or `dir/stem (1).ext`, `dir/stem (2).ext`… for the first free name.
/// The name is reserved by creating an empty file, so two jobs can't pick the same one.
pub fn reserve_unique(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let (stem, ext) = split_ext(name);
    for n in 0..10_000u32 {
        let candidate = match (n, ext.is_empty()) {
            (0, _) => name.to_owned(),
            (_, true) => format!("{stem} ({n})"),
            (_, false) => format!("{stem} ({n}).{ext}"),
        };
        let path = dir.join(candidate);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "no free file name",
    ))
}

/// Moves a finished file from the job dir to `output_dir` under a sanitized, unique name.
pub fn finalize(file: &Path, output_dir: &Path) -> std::io::Result<PathBuf> {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dest = reserve_unique(output_dir, &sanitize_file_name(&name))?;
    // Replaces the empty placeholder atomically (same volume: job dir is inside output_dir).
    if let Err(e) = std::fs::rename(file, &dest) {
        let _ = std::fs::remove_file(&dest);
        return Err(e);
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        let cases = [
            ("My Video.mp4", "My Video.mp4"),
            ("AC/DC: Live? <2024>.mkv", "AC_DC_ Live_ _2024_.mkv"),
            ("tab\there.mp4", "tab_here.mp4"),
            ("trailing dots....mp4", "trailing dots.mp4"),
            ("  spaced  .m4a", "spaced.m4a"),
            ("CON.mp4", "_CON.mp4"),
            ("con.mp4", "_con.mp4"),
            ("Console.mp4", "Console.mp4"),
            ("日本語のタイトル.mp4", "日本語のタイトル.mp4"),
            ("emoji 🎵 song.mp3", "emoji 🎵 song.mp3"),
            (".mp4", "video.mp4"),
            ("", "video"),
            ("....", "video"),
            ("noext", "noext"),
            ("a.b.c.webm", "a.b.c.webm"),
            (".hidden.mp4", "hidden.mp4"),
        ];
        for (input, want) in cases {
            assert_eq!(sanitize_file_name(input), want, "{input:?}");
        }
    }

    #[test]
    fn caps_length_on_char_boundary() {
        let long = format!("{}.mp4", "é".repeat(300));
        let out = sanitize_file_name(&long);
        assert!(out.len() <= MAX_NAME_BYTES, "{}", out.len());
        assert!(out.ends_with(".mp4"));
        assert!(out.starts_with('é'));
    }

    #[test]
    fn unique_names_get_suffixes() {
        let tmp = tempfile::tempdir().unwrap();
        let a = reserve_unique(tmp.path(), "Video.mp4").unwrap();
        let b = reserve_unique(tmp.path(), "Video.mp4").unwrap();
        let c = reserve_unique(tmp.path(), "Video.mp4").unwrap();
        assert_eq!(a.file_name().unwrap(), "Video.mp4");
        assert_eq!(b.file_name().unwrap(), "Video (1).mp4");
        assert_eq!(c.file_name().unwrap(), "Video (2).mp4");
        let d = reserve_unique(tmp.path(), "noext").unwrap();
        let e = reserve_unique(tmp.path(), "noext").unwrap();
        assert_eq!(d.file_name().unwrap(), "noext");
        assert_eq!(e.file_name().unwrap(), "noext (1)");
    }

    #[test]
    fn finalize_moves_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let job = tmp.path().join(".job");
        std::fs::create_dir(&job).unwrap();
        std::fs::write(tmp.path().join("Clip.mp4"), b"existing").unwrap();
        let src = job.join("Clip.mp4");
        std::fs::write(&src, b"new").unwrap();

        let dest = finalize(&src, tmp.path()).unwrap();
        assert_eq!(dest, tmp.path().join("Clip (1).mp4"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert_eq!(
            std::fs::read(tmp.path().join("Clip.mp4")).unwrap(),
            b"existing"
        );
        assert!(!src.exists());
    }
}
