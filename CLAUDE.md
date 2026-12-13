# CLAUDE.md

Guidance for Claude Code when working in this repository.

## What this is

**DropVid** — a desktop app (Tauri v2 + Rust) that downloads videos when you drag a link onto the window. The UI detects a link-shaped drag *before* it's dropped. Downloads go through `dropvid-engine`, a Rust library that manages its own yt-dlp, FFmpeg and Deno (yt-dlp's JavaScript runtime for YouTube) and **checks their official GitHub releases for updates before every download**. v1 supports YouTube only.

- Product spec: [`docs/PRD.md`](docs/PRD.md) — requirement IDs (`UI-*`, `DL-*`, `EN-*`, `NF-*`) are referenced in code comments, commits and PRs.
- Roadmap: [`docs/MILESTONES.md`](docs/MILESTONES.md) — work through milestones in order; tick boxes as items land.
- Releases: see `docs/RELEASING.md`. The updater private key is never committed; only its public key lives in `tauri.conf.json`.
- Milestones are versions: `v0.0`…`v0.5`, then `v1.0`. Call them by version (not "M3") in docs, comments, commits and PRs. Each has a GitHub milestone of that name; when one lands, set the version to `0.N.0` in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json`, then tag `v0.N` and publish a GitHub release (pre-release until verified on all OSes). Cloud sessions can push the branch and edit GitHub milestones but can't push tags or create releases: the maintainer does that step.

## Layout

```
Cargo.toml               workspace (shared deps, lints, release profile)
crates/dropvid-engine/   Rust lib, no Tauri dependency
  src/paths.rs           data/bin/log/config dirs
  src/logging.rs         tracing → daily-rotated file
  src/error.rs           engine Error type (thiserror)
  src/platform.rs        OS/arch detection
  src/tools/             catalog.rs (asset per platform, D1 sources), manifest.rs, store.rs (version dirs, leases, GC)
  src/updater/           mod.rs (Updater: check → install, single-flight, fail-open), github.rs (release client,
                         URL allow-list), checksums.rs, archive.rs (zip / tar.xz / gz extraction)
  src/engine.rs          Engine: validate(text) + download(url, options) → JobHandle, status(), set_max_concurrent()
  src/settings.rs        Settings (§6.5) → config/settings.json
  src/collections.rs     playlist/channel listing (DL-9, DL-10): one page via yt-dlp --flat-playlist -J
  src/providers/         mod.rs (Provider trait, Registry, URL extraction), youtube.rs (all YouTube URL rules)
  src/jobs/              mod.rs (job runner, events), queue.rs (FIFO slots, DL-6), options.rs (quality → yt-dlp
                         args), progress.rs (output parser), errors.rs (yt-dlp error → plain message, DL-7),
                         output.rs (file names, collisions), process.rs (spawn, kill process tree)
  tests/                 updater.rs + jobs.rs (mock GitHub + fake yt-dlp), e2e.rs (#[ignore], real tools)
crates/dropvid-cli/      thin CLI over the engine, for testing without the UI
app/                     Tauri v2 app
  src/                   SvelteKit UI (SPA, TypeScript, Svelte 5 runes)
    lib/drag/            intent.ts (types → class), payload.ts (drop data → text/files), dropzone.ts (state → view)
    lib/DropZone.svelte  drag/drop/paste handling; lib/DragInspector.svelte (Ctrl+Shift+D) records drag data
    lib/engine.ts        typed wrappers for Tauri commands and events (keep in step with src-tauri)
    lib/downloads.ts     download list state (pure, tested); lib/engineStatus.ts footer/first-run wording
    lib/collection.ts    playlist/channel browser state (pure, tested); lib/CollectionBrowser.svelte its view
    lib/*.svelte         TitleBar, Sidebar, DownloadCard (list row), FirstRun, SettingsPanel, ChoicePicker,
                         Select (rounded dropdown, list portalled to <body>), Segmented (sliding-thumb radio group)
  src-tauri/             Rust shell: downloads.rs, browse.rs, updates.rs (engine), app_update.rs (DropVid itself, EN-11),
                         settings.rs (commands + events), lib.rs (setup)
docs/                    PRD, milestones, RELEASING.md (tags, signed updates), spikes/, HANDOFF.md (current state)
.github/workflows/        ci.yml (checks), release.yml (installers + latest.json on a v* tag)
brand/                   logo masters (build_logo.py → logo/), app-icon/, web/, README.md (colours, usage)
```

## Commands

```bash
cd app && npm install && npm run build         # once: app crate needs app/build/ to compile
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dropvid-cli -- engine status       # installed yt-dlp/FFmpeg/Deno
cargo run -p dropvid-cli -- engine update       # check GitHub + install (real network)
cargo run -p dropvid-cli -- check <url>         # is this link supported?
cargo run -p dropvid-cli -- download <url> -q 720p --out <dir>
cargo run -p dropvid-cli -- list <playlist-or-channel> [--tab shorts] [--start 31] [-n 30]   # real network
cargo test -p dropvid-engine --test updater -- --ignored   # real-GitHub install test
cargo test -p dropvid-engine --test e2e -- --ignored       # real yt-dlp+FFmpeg on a local HLS stream
DROPVID_TEST_YOUTUBE_URL=<url> cargo test -p dropvid-engine --test e2e -- --ignored  # + real YouTube
cd app && npm run tauri dev                    # run the app
cd app && npm run lint && npm run check        # Prettier + svelte-check
cd app && npm test                             # vitest (drag classifier, payload, states)
```

Linux needs the Tauri system packages: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

Keep `@tauri-apps/*` npm packages on the same major.minor as the `tauri*` crates, or `tauri build` refuses to run.

## Rules

### Engine
- The engine must stay UI-agnostic: no Tauri types in `dropvid-engine`. The app talks to it through commands/events in `app/src-tauri`.
- **Every download calls the updater first.** Binary paths come only from `Updater::ensure_ready()` (a `ToolLease`); hold the lease for the whole job and don't build tool paths any other way. Update checks are **fail-open**: offline/rate-limited → continue with installed binaries and report it; only "not installed at all" is fatal.
- Only use the managed binaries in the app data dir. Never fall back to yt-dlp/FFmpeg/Deno on `PATH`.
- Only download binaries from the repos in PRD §6.4 (`tools/catalog.rs`), over HTTPS to github.com / *.githubusercontent.com, and **verify SHA-256 before unpacking or making anything executable**. New versions go in a new version dir; never modify or delete a leased one.
- Release checks use plain github.com URLs (redirect of `releases/latest/download/…`), not the REST API.
- Spawn yt-dlp with `--ignore-config`, `--no-update` (DropVid owns updates), `--ffmpeg-location <managed>`, `--no-js-runtimes --js-runtimes deno:<managed>` (YouTube needs a JS runtime; without one, HTTP 403), `--no-playlist`, and put `--` before the URL (`jobs/options.rs`). Pass args as a vector — never through a shell. Listing a playlist/channel (`collections.rs`) is the one run without `--no-playlist`: it uses `--flat-playlist` and downloads nothing; it still gets yt-dlp from `ensure_ready()`.
- Playlists and channels are browsed, then each picked video is downloaded as its own job. Never hand a playlist or channel URL to a download job.
- yt-dlp prints our `[dropvid:*]` marker lines on **both** stdout (download progress, info, file) and stderr (post-processing); parse both.
- Jobs take their place in the download queue in `Engine::download`, before spawning, so order follows requests. Queued jobs check for updates only when they get a slot.
- Each job works in its own `.dropvid-*` folder inside the output folder; only the finished file leaves it. Never move a file whose reported path is outside that folder.
- New sites = a new `Provider` implementation. Don't hard-code YouTube checks outside `providers/youtube.rs`.

### Rust style
- Async with `tokio`; HTTP with `reqwest` + `rustls`; errors with `thiserror` in the lib (`anyhow` only in the CLI/app edge); logging with `tracing`.
- No `unwrap()`/`expect()` on anything reachable from user input, network data or process output. Tests may use them.
- `clippy -D warnings` and `rustfmt` must pass before committing.
- Child processes must be killed on cancel and on app exit; partial files cleaned up.

### UI
- Drag intent is decided from `dataTransfer.types` during `dragenter`/`dragover` (contents aren't readable until `drop`). The engine is the source of truth for "is this URL supported" — the UI doesn't duplicate URL rules.
- WebKitGTK quirks (see `docs/spikes/drag-drop.md`): `dragleave` has `relatedTarget === null` on internal moves (use the depth counter); file drags show only `text/uri-list` with empty data on drop (treat as files); with Ctrl held, `e.key` is a control char (use `e.code`).
- Drop-zone states must not rely on color alone and must be announced via an ARIA live region.
- Brand colour is tangerine (`--brand`/`--accent`) and is the call-to-action colour. Text on it is ink (`--on-accent`), never white; orange text uses `--accent-text`. See `brand/README.md`.

### Testing
- Engine logic is unit-tested with fixtures: URL classification tables, yt-dlp progress-line samples, version comparison, checksum failure paths. Mock GitHub with a local HTTP server — tests must not hit the real network.
- Real-network/real-download tests are `#[ignore]` and run manually.
- Process-liveness checks in tests must treat zombies (`ps` stat `Z`) as dead: in containers PID 1 may not reap orphans.

### Privacy & scope
- No telemetry. Network calls are limited to GitHub (updates) and the video site (download).
- v1 non-goals (cookies/logins, other sites, live streams) stay out unless the PRD is updated first.
- UI font: Geist and Geist Mono (OFL), bundled through `@fontsource-variable/*` — never load fonts from the network.
