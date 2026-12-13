# CLAUDE.md

Guidance for Claude Code when working in this repository.

## What this is

**DropVid** — a desktop app (Tauri v2 + Rust) that downloads videos when you drag a link onto the window. The UI detects a link-shaped drag *before* it's dropped. Downloads go through `dropvid-engine`, a Rust library that manages its own yt-dlp and FFmpeg and **checks their official GitHub releases for updates before every download**. v1 supports YouTube only.

- Product spec: [`docs/PRD.md`](docs/PRD.md) — requirement IDs (`UI-*`, `DL-*`, `EN-*`, `NF-*`) are referenced in code comments, commits and PRs.
- Roadmap: [`docs/MILESTONES.md`](docs/MILESTONES.md) — work through milestones in order; tick boxes as items land.

## Layout (target)

```
crates/dropvid-engine/   Rust lib, no Tauri dependency
  src/providers/         Provider trait + YouTubeProvider
  src/updater/           GitHub release check, download, SHA-256 verify, atomic swap
  src/tools/             manifest.json, binary paths, per-OS asset names
  src/jobs/              queue, yt-dlp process spawning, progress parsing, cancel
crates/dropvid-cli/      thin CLI over the engine, for testing without the UI
app/                     Tauri v2 app (src-tauri/ + ui/)
docs/                    PRD, milestones
```

## Commands

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dropvid-cli -- download <url>     # engine without the UI
cd app && npm run tauri dev                    # run the app
```

Update this section when the real scripts exist.

## Rules

### Engine
- The engine must stay UI-agnostic: no Tauri types in `dropvid-engine`. The app talks to it through commands/events in `app/src-tauri`.
- **Every download calls the updater first.** Don't add a code path that spawns yt-dlp without it. Update checks are **fail-open**: offline/rate-limited → continue with installed binaries and report it; only "not installed at all" is fatal.
- Only use the managed binaries in the app data dir. Never fall back to yt-dlp/FFmpeg on `PATH`.
- Only download binaries from the allow-listed repos in PRD §6.4, over HTTPS, and **verify SHA-256 before making anything executable**. Replace binaries atomically; never while a job is using them.
- Spawn yt-dlp with `--no-update` (DropVid owns updates), `--ffmpeg-location <managed>`, `--no-playlist`, and put `--` before the URL. Pass args as a vector — never through a shell.
- New sites = a new `Provider` implementation. Don't hard-code YouTube checks outside `providers/youtube.rs`.

### Rust style
- Async with `tokio`; HTTP with `reqwest` + `rustls`; errors with `thiserror` in the lib (`anyhow` only in the CLI/app edge); logging with `tracing`.
- No `unwrap()`/`expect()` on anything reachable from user input, network data or process output. Tests may use them.
- `clippy -D warnings` and `rustfmt` must pass before committing.
- Child processes must be killed on cancel and on app exit; partial files cleaned up.

### UI
- Drag intent is decided from `dataTransfer.types` during `dragenter`/`dragover` (contents aren't readable until `drop`). The engine is the source of truth for "is this URL supported" — the UI doesn't duplicate URL rules.
- Drop-zone states must not rely on color alone and must be announced via an ARIA live region.

### Testing
- Engine logic is unit-tested with fixtures: URL classification tables, yt-dlp progress-line samples, version comparison, checksum failure paths. Mock GitHub with a local HTTP server — tests must not hit the real network.
- Real-network/real-download tests are `#[ignore]` and run manually.

### Privacy & scope
- No telemetry. Network calls are limited to GitHub (updates) and the video site (download).
- v1 non-goals (playlists, cookies/logins, other sites) stay out unless the PRD is updated first.
