//! Parsing `sha256sum`-style checksum files (`SHA2-256SUMS`, `checksums.sha256`).

use std::collections::HashMap;

/// Maps file name → lowercase hex SHA-256.
///
/// Accepts `<hex>  <name>` and `<hex> *<name>` (binary mode). Lines that aren't a
/// 64-char hex digest followed by a name are ignored.
pub fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (hash, rest) = line.split_once(char::is_whitespace)?;
            let name = rest.trim_start().trim_start_matches('*').trim();
            let valid = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
            (valid && !name.is_empty()).then(|| (name.to_owned(), hash.to_ascii_lowercase()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sha256sum_formats() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let text = format!(
            "{a}  yt-dlp\n{b} *yt-dlp.exe\r\n\n# comment\nnothex  x\n{}  short\n",
            "c".repeat(10)
        );
        let sums = parse(&text);
        assert_eq!(sums.len(), 2);
        assert_eq!(sums["yt-dlp"], a);
        assert_eq!(sums["yt-dlp.exe"], "b".repeat(64));
    }

    #[test]
    fn parses_real_ffmpeg_builds_line() {
        let line = "3ddfc7a90b7f0d390610cd574e019df609009aa5e2b21509a2897a08e8c36787  ffmpeg-master-latest-linux64-gpl.tar.xz";
        assert_eq!(
            parse(line)["ffmpeg-master-latest-linux64-gpl.tar.xz"],
            "3ddfc7a90b7f0d390610cd574e019df609009aa5e2b21509a2897a08e8c36787"
        );
    }
}
