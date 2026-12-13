//! Parsing checksum files: `sha256sum` style (`SHA2-256SUMS`, `checksums.sha256`,
//! Deno's `*.sha256sum` on macOS/Linux) and PowerShell `Get-FileHash` lists (Deno's
//! `*.sha256sum` on Windows).

use std::collections::HashMap;

/// Maps file name → lowercase hex SHA-256.
///
/// Accepts `<hex>  <name>` and `<hex> *<name>` (binary mode). Lines that aren't a
/// 64-char hex digest followed by a name are ignored.
pub fn parse(text: &str) -> HashMap<String, String> {
    let mut sums = parse_sha256sum(text);
    sums.extend(parse_get_file_hash(text));
    sums
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_sha256sum(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (hash, rest) = line.split_once(char::is_whitespace)?;
            let name = rest.trim_start().trim_start_matches('*').trim();
            (is_sha256(hash) && !name.is_empty())
                .then(|| (name.to_owned(), hash.to_ascii_lowercase()))
        })
        .collect()
}

/// `Get-FileHash | Format-List` output: `Algorithm : SHA256`, `Hash : <HEX>`,
/// `Path : C:\…\<name>` records separated by blank lines. The name is the last
/// component of `Path`.
fn parse_get_file_hash(text: &str) -> HashMap<String, String> {
    let mut sums = HashMap::new();
    let (mut algorithm, mut hash, mut name) = (None, None, None);
    for line in text.lines().chain(std::iter::once("")) {
        let line = line.trim();
        if line.is_empty() {
            if let (Some("SHA256"), Some(h), Some(n)) = (algorithm, hash.take(), name.take()) {
                sums.insert(n, h);
            }
            (algorithm, hash, name) = (None, None, None);
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Algorithm" => algorithm = Some(value),
            "Hash" if is_sha256(value) => hash = Some(value.to_ascii_lowercase()),
            "Path" => {
                name = value
                    .rsplit(['\\', '/'])
                    .next()
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned);
            }
            _ => {}
        }
    }
    sums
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

    #[test]
    fn parses_deno_sha256sum_files() {
        let unix = "09a92f9c78ae8f6215631156dd5585f038aa81f9e20d185d6f8a7dcfe925e17f  deno-aarch64-apple-darwin.zip\n";
        assert_eq!(
            parse(unix)["deno-aarch64-apple-darwin.zip"],
            "09a92f9c78ae8f6215631156dd5585f038aa81f9e20d185d6f8a7dcfe925e17f"
        );
        let windows = "\r\nAlgorithm : SHA256\r\nHash      : EFDEB5D780FABA02B4AF2DDDAAAE6B360C188F97F0E43774DF56E0240B7AEADE\r\nPath      : C:\\a\\deno\\deno\\target\\release\\deno-x86_64-pc-windows-msvc.zip\r\n\r\n";
        let sums = parse(windows);
        assert_eq!(sums.len(), 1);
        assert_eq!(
            sums["deno-x86_64-pc-windows-msvc.zip"],
            "efdeb5d780faba02b4af2dddaaae6b360c188f97f0e43774df56e0240b7aeade"
        );
    }

    #[test]
    fn get_file_hash_needs_sha256_and_a_path() {
        let h = "A".repeat(64);
        assert!(parse(&format!("Algorithm : MD5\nHash : {h}\nPath : x\\a.zip\n")).is_empty());
        assert!(parse(&format!("Algorithm : SHA256\nHash : {h}\n")).is_empty());
        assert!(parse("Algorithm : SHA256\nHash : abc\nPath : a.zip\n").is_empty());
    }
}
