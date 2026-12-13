# DropVid — Milestones

Derived from [`PRD.md`](./PRD.md). Each milestone ends in something that runs and can be checked. Requirement IDs (e.g. `EN-3`) point back to the PRD.

| # | Milestone | Outcome |
|---|-----------|---------|
| M0 ✅ | Project skeleton | Workspace builds, CI green on 3 OSes |
| M1 ✅ | Engine: tool manager & updater | Engine installs/updates yt-dlp + FFmpeg from GitHub, verified |
| M2 | Engine: YouTube provider & download jobs | `dropvid-cli <url>` downloads a video with progress |
| M3 | UI: drop zone & link-intent detection | Drag states work in the Tauri window on all OSes |
| M4 | UI ↔ engine integration | Drop a link → video on disk, with progress in the UI |
| M5 | Queue, settings, error handling | Multi-download, cancel, settings persisted, friendly errors |
| M6 | Hardening & release v1.0 | Signed installers, perf targets met, docs |

---

## M0 — Project skeleton ✅

**Goal:** an empty but correctly structured project that builds everywhere.

- [x] Cargo workspace: `crates/dropvid-engine` (lib), `crates/dropvid-cli` (bin), `app/src-tauri` (Tauri v2).
- [x] Decide frontend framework (D2 → SvelteKit in SPA mode, TypeScript) and scaffold it in `app/src`.
- [x] `rustfmt.toml`, `clippy.toml` + workspace lints (`unwrap_used`/`expect_used` warn, `-D warnings` in CI), `.editorconfig`, `.gitignore`, `.gitattributes`.
- [x] GitHub Actions: `fmt --check`, `clippy`, `test` on Windows, macOS, Linux; frontend Prettier check + `svelte-check` + build.
- [x] Logging with `tracing` to a daily-rotated file, 7 files kept (NF-7).

**Done when:** `cargo test --workspace` and the Tauri dev window open on all three OSes in CI/locally.

> Verified locally on Linux (tests, clippy, app window under Xvfb). macOS and Windows are covered by the CI matrix.

## M1 — Engine: tool manager & updater ✅

**Goal:** the engine owns yt-dlp and FFmpeg and keeps them current (EN-1…EN-8, §6.4).

- [x] Resolve FFmpeg source (D1), including macOS → yt-dlp/FFmpeg-Builds; pinned + checksum-verified build on macOS.
- [x] `tools` module: tool catalog per platform, `manifest.json` (atomic write, corrupt → reinstall), version dirs.
- [x] `updater` module: release client over plain `github.com` URLs (no REST API, so no rate-limit quota or ETag needed), `User-Agent`, 5 s check timeout, HTTPS + host allow-list enforced on every redirect.
- [x] Download while hashing → SHA-256 verify against `SHA2-256SUMS` / `checksums.sha256` → extract only needed files (zip / tar.xz / gz) → chmod → new version dir → atomic manifest switch (EN-3).
- [x] Fail-open behavior and typed result: `UpToDate | Updated{from,to} | CheckFailed | UpdateFailed`; `ToolMissing` error only when nothing is installed (EN-5).
- [x] Single-flight lock so concurrent callers share one check (EN-6); never delete a version in use (leases + side-by-side installs).
- [x] macOS: clear quarantine attribute after verification (R4) — best effort.
- [x] Version compare (D4) → replaced by SHA-256 comparison; display version read from the binaries.
- [x] Tests: catalog, manifest round-trip/corruption, archive extraction, checksum parsing, URL allow-list, tag parsing; integration tests against a mock GitHub (wiremock): fresh install, new release, in-use version kept, checksum mismatch, offline, 429, single-flight, refused redirect, progress events. One `#[ignore]` test against real GitHub.
- [x] `dropvid-cli engine status` / `engine update` commands.

**Done when:** on a clean machine, `dropvid-cli engine update` installs both tools; running it again reports up to date; a tampered checksum aborts the update and keeps the old binary.

> Verified on Linux x86_64 against real GitHub (yt-dlp 2026.12.12, FFmpeg N-129943). The tamper case is covered by the integration tests. macOS/Windows install paths are covered by unit tests and CI, not yet by a real install.

## M2 — Engine: YouTube provider & download jobs

**Goal:** download a YouTube video from the CLI (EN-9, EN-10, DL-1, DL-3…DL-5).

- [ ] `Provider` trait + `YouTubeProvider`: youtube.com, m./music./www., youtu.be, `/shorts/`, `/watch?v=`; classify playlist / channel / live as unsupported kinds.
- [ ] URL extraction from arbitrary dropped text (first http(s) URL).
- [ ] Metadata fetch (`yt-dlp -J`) → typed struct (title, duration, thumbnail, formats).
- [ ] Job runner: `tokio::process`, explicit args (`--ffmpeg-location`, `--newline`, `--progress-template`, `--no-playlist`, `--no-update`, `--` before URL).
- [ ] Progress parser → `ProgressEvent { stage, percent, bytes, speed, eta }`, throttled to 10 Hz.
- [ ] Quality presets → format selectors (best / 1080p / 720p / audio-only); MP4 merge with MKV fallback (DL-4).
- [ ] File-name sanitizing + collision suffixes (DL-5).
- [ ] Cancellation: kill process tree, delete `.part` files (DL-6).
- [ ] Every download calls the updater first (EN-2).
- [ ] Tests: URL classification table, progress-line parsing fixtures, filename sanitizing per OS.

**Done when:** `dropvid-cli download <youtube-url> --quality 720p` prints progress and produces a playable MP4; a playlist URL is refused with a clear message.

## M3 — UI: drop zone & link-intent detection

**Goal:** the core UX, with a stubbed backend (UI-1…UI-8).

- [ ] **Spike first (R3):** confirm HTML5 drag events reach the webview with `dragDropEnabled: false` on WebView2, WKWebView and WebKitGTK; record what `dataTransfer.types` each exposes for links dragged from Chrome, Firefox, Safari, Edge.
- [ ] Drag classifier: `link-likely | text-maybe-link | file | unknown` from types only (UI-2).
- [ ] Visual states for each class + reset on `dragleave`/Esc (UI-3, UI-7).
- [ ] Drop + paste handlers extract the URL and call a `validate_url` command (stubbed) (UI-4, UI-6).
- [ ] Result toasts for `supported | unsupported-site | unsupported-kind | not-a-link` (UI-5).
- [ ] ARIA live region + non-color cues (UI-8).
- [ ] Unit tests for the classifier and URL extraction.

**Done when:** on all three OSes, dragging a YouTube link from a browser shows "Drop to download" before release, dragging a file shows the file warning, and dropping triggers the right toast.

## M4 — UI ↔ engine integration

**Goal:** end-to-end happy path in the app.

- [ ] Tauri commands: `validate_url`, `start_download`, `cancel_download`, `engine_status`, `engine_update`.
- [ ] Tauri events: `download://progress`, `download://done`, `download://error`, `engine://status`.
- [ ] First-run install screen (EN-7).
- [ ] Preview card (title, thumbnail, duration, quality picker) → progress bar → done with "Open file" / "Show in folder" (DL-1, DL-2, DL-8).
- [ ] Footer engine status incl. "Updating…" and "Offline — using cached" notices.

**Done when:** fresh install → app installs engine → drop a YouTube link → MP4 in Downloads, with live progress, on all three OSes.

## M5 — Queue, settings, error handling

- [ ] Download queue with configurable concurrency (default 2) and per-item cancel (DL-6).
- [ ] Settings screen + persistence (§6.5), including installed tool versions and "Check now" (EN-8).
- [ ] yt-dlp error → friendly message mapping with "Details" raw log (DL-7).
- [ ] Graceful app exit: kill children, clean partials (NF-3).
- [ ] Integration tests for queue ordering, cancel mid-download, update-during-queue.

**Done when:** 5 links dropped in a row download 2 at a time, one can be cancelled cleanly, a private video shows "Video is private", and settings survive a restart.

## M6 — Hardening & release v1.0

- [ ] Measure and meet NF-2 (cold start < 1 s, idle < 80 MB, drag feedback < 50 ms).
- [ ] Audit: no `unwrap`/`expect` on input/network paths; `cargo deny`/`cargo audit` clean (NF-3, NF-4).
- [ ] Installer < 15 MB (NF-6); code signing for Windows and macOS notarization.
- [ ] Release workflow building installers for all targets on tag.
- [ ] README, user-facing legal notice (R6), CHANGELOG.

**Done when:** v1.0.0 tagged, signed installers published, manual QA checklist passed on all three OSes.
