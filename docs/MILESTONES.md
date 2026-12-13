# DropVid — Milestones

Derived from [`PRD.md`](./PRD.md). Each milestone ends in something that runs and can be checked. Requirement IDs (e.g. `EN-3`) point back to the PRD.

**Milestones are versions.** Each milestone is a version `v0.N`; the last one is `v1.0`. On GitHub each has a [milestone](https://github.com/youssef-mhmd/dropvid/milestones) of the same name, and when it lands it gets a tag and a [release](https://github.com/youssef-mhmd/dropvid/releases) `v0.N`, with the app and crate versions set to `0.N.0`. A release whose "done when" isn't checked on every OS yet is marked pre-release.

| Version | Milestone | Outcome |
|---|-----------|---------|
| v0.0 ✅ | Project skeleton | Workspace builds, CI green on 3 OSes |
| v0.1 ✅ | Engine: tool manager & updater | Engine installs/updates yt-dlp + FFmpeg from GitHub, verified |
| v0.2 ✅ | Engine: YouTube provider & download jobs | `dropvid-cli <url>` downloads a video with progress |
| v0.3 ✅ | UI: drop zone & link-intent detection | Drag states work in the Tauri window on all OSes |
| v0.4 ✅ pre-release | UI ↔ engine integration | Drop a link → video on disk, with progress in the UI |
| v0.5 ✅ pre-release | Queue, settings, error handling | Multi-download, cancel, settings persisted, friendly errors |
| v0.7 ✅ pre-release | Redesign, playlists & channels, self-update | New desktop UI, browse and pick from playlists/channels, DropVid updates itself from signed GitHub releases |
| v1.0 | Hardening & release | Signed installers, perf targets met, docs |

---

## v0.0 — Project skeleton ✅

**Goal:** an empty but correctly structured project that builds everywhere.

- [x] Cargo workspace: `crates/dropvid-engine` (lib), `crates/dropvid-cli` (bin), `app/src-tauri` (Tauri v2).
- [x] Decide frontend framework (D2 → SvelteKit in SPA mode, TypeScript) and scaffold it in `app/src`.
- [x] `rustfmt.toml`, `clippy.toml` + workspace lints (`unwrap_used`/`expect_used` warn, `-D warnings` in CI), `.editorconfig`, `.gitignore`, `.gitattributes`.
- [x] GitHub Actions: `fmt --check`, `clippy`, `test` on Windows, macOS, Linux; frontend Prettier check + `svelte-check` + build.
- [x] Logging with `tracing` to a daily-rotated file, 7 files kept (NF-7).

**Done when:** `cargo test --workspace` and the Tauri dev window open on all three OSes in CI/locally.

> Verified locally on Linux (tests, clippy, app window under Xvfb). macOS and Windows are covered by the CI matrix.

## v0.1 — Engine: tool manager & updater ✅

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

## v0.2 — Engine: YouTube provider & download jobs ✅

**Goal:** download a YouTube video from the CLI (EN-9, EN-10, DL-1, DL-3…DL-5).

- [x] `Provider` trait + `YouTubeProvider`: youtube.com, m./music./www., youtube-nocookie.com, youtu.be, `/shorts/`, `/embed/`, `/live/<id>`, `/watch?v=`; playlist / channel / channel-live / non-video pages classified as unsupported kinds. Video URLs are canonicalised to `watch?v=<id>` (playlist and tracking params dropped).
- [x] URL extraction from arbitrary dropped text (`text/uri-list`, `text/x-moz-url`, prose, bare `www.`).
- [x] Metadata (title, duration, thumbnail, live status…) via `--print` in the **same** yt-dlp run as the download — one YouTube extraction per job instead of two.
- [x] Job runner: `tokio::process`, explicit args (`--ignore-config`, `--ffmpeg-location`, `--newline`, `--progress-template`, `--no-playlist`, `--no-update`, `--` before URL).
- [x] Progress parser → `Progress { stage, percent, bytes, speed, eta }`, throttled to 10 Hz; stdout and stderr both parsed (post-processing progress is on stderr).
- [x] Quality presets → format selectors (best / 1080p / 720p / audio-only m4a or mp3); MP4 merge with MKV fallback (`--merge-output-format mp4/mkv`) (DL-4).
- [x] File-name sanitizing (portable across OSes) + ` (n)` collision suffixes, names reserved atomically (DL-5).
- [x] Cancellation: kill the process tree, delete the job folder with all partial files (DL-6).
- [x] Every download calls the updater first (EN-2) — binary paths only come from the update check's lease.
- [x] Live / upcoming streams refused once info arrives.
- [x] Tests: URL classification tables, URL extraction, progress-line fixtures captured from real yt-dlp, args, filename sanitizing, collisions; job tests with a fake yt-dlp (events, suffixes, fallbacks, error reporting, live refusal, process-tree kill on cancel, throttling, path-escape refusal); `#[ignore]` e2e test with the real yt-dlp + FFmpeg merging a local HLS stream; `#[ignore]` real YouTube test (`DROPVID_TEST_YOUTUBE_URL`).
- [x] `dropvid-cli check <text>` and `dropvid-cli download <text> [--quality] [--audio-format] [--mkv] [--out]`, Ctrl+C cancels.

**Done when:** `dropvid-cli download <youtube-url> --quality 720p` prints progress and produces a playable MP4; a playlist URL is refused with a clear message.

> Verified with the real yt-dlp 2026.12.12 + FFmpeg on Linux against a local HLS stream (separate video/audio → merged file with both streams, MP3 extraction, 720p preset, collision suffix, clean output folder). **Not yet verified against YouTube itself**: the development environment blocks youtube.com. Run `DROPVID_TEST_YOUTUBE_URL=<url> cargo test -p dropvid-engine --test e2e -- --ignored` or the CLI on a normal machine to close this out. Playlist refusal is verified.
>
> **Real YouTube verified on Windows 11 in v0.4** (yt-dlp 2026.12.12, through the app).

## v0.3 — UI: drop zone & link-intent detection ✅ (Linux, Windows; macOS not tested)

**Goal:** the core UX, with a stubbed backend (UI-1…UI-8).

- [x] **Spike first (R3):** HTML5 drag events reach the webview with `dragDropEnabled: false` on WebKitGTK; types recorded in [`spikes/drag-drop.md`](spikes/drag-drop.md). Built-in drag inspector (Ctrl+Shift+D) for recording the rest.
- [x] Spike on WebView2 (Windows): link, text and file drags from Chrome and Explorer recorded in `spikes/drag-drop.md`. Edge/Firefox not checked.
  - macOS (WKWebView) **not tested**: no Mac was available. Check it before v1.0.
- [x] Drag classifier: `link-likely | text-maybe-link | file | unknown` from types only (UI-2) — `app/src/lib/drag/intent.ts`.
- [x] Visual states for each class + reset on `dragleave`/Esc/stale drag (UI-3, UI-7) — `DropZone.svelte`, `drag/dropzone.ts`.
- [x] Drop + paste handlers extract the payload and call the real `validate_url` command (the engine, not a stub) (UI-4, UI-6) — `drag/payload.ts`.
- [x] Result messages for `supported | unsupported-site | unsupported-kind | not-a-link`, ~3 s (UI-5).
- [x] ARIA live region + icon/text per state, not color alone (UI-8).
- [x] Unit tests for the classifier, payload extraction and state views (vitest, `npm test`).

**Done when:** on all three OSes, dragging a YouTube link from a browser shows "Drop to download" before release, dragging a file shows the file warning, and dropping triggers the right toast.

> Verified on Linux: vitest (25), a Playwright run against the built UI with a mocked backend (24 checks, including dark mode and next-frame feedback), and the real Tauri app under Xvfb with real X11 drags. Link and text drops show the canonical YouTube URL; file drops show the file warning; paste and Esc work. On WebKitGTK a *file* hover shows "Drop to download", because the webview hides file types (see spike). 
>
> Verified on Windows 11 (WebView2 159) with real drags from Chrome and Explorer: link and selected-URL drags show "Drop to download" and drop as "YouTube video"; a file shows "Files aren't supported" while hovering and can't be dropped (no-drop cursor); paste works. Chrome link drags also carry `Files` (a `.url` shortcut) — handled, with regression tests. macOS not tested.

## v0.4 — UI ↔ engine integration ✅ (Windows; Linux/macOS app runs pending)

**Goal:** end-to-end happy path in the app.

- [x] Tauri commands: `validate_url`, `start_download`, `cancel_download`, `engine_status`, `engine_update`, plus `open_file` / `show_in_folder` (by job id, so the UI can only open files DropVid made) — `app/src-tauri/src/{downloads,updates}.rs`.
- [x] Tauri events: `download://progress`, `download://info`, `download://done`, `download://error`, `download://cancelled`, `engine://status` (update activity + the report of every check). Shapes pinned by Rust unit tests and mirrored in `app/src/lib/engine.ts`.
- [x] First-run install screen (EN-7) — `FirstRun.svelte`, with retry.
- [x] Download card (title, thumbnail, duration) → stage + progress bar with size/speed/ETA → done with "Open file" / "Show in folder"; failure message with "Details"; cancel; retry (DL-1, DL-3, DL-7, DL-8) — `DownloadCard.svelte`, `downloads.ts`.
  - Quality and Format pickers sit under the drop zone and apply to the next drop: Best / 1080p / 720p / Audio only, and MP4 / MKV (video) or M4A / MP3 (audio). Since v0.5 they edit the saved defaults in the settings file — `ChoicePicker.svelte`, `choice.ts`.
- [x] Footer engine status incl. "Updating…" and "Offline — using …" notices — `engineStatus.ts`.
- [x] Running downloads are cancelled on app exit, with up to 3 s to kill processes and clean up (early part of NF-3).

**Done when:** fresh install → app installs engine → drop a YouTube link → MP4 in Downloads, with live progress, on all three OSes.

> Verified on Windows 11 (2026-12-13): with no engine installed, the setup screen installed yt-dlp 2026.12.12 and FFmpeg N-129943; a dropped YouTube link then downloaded to Downloads. The first run with "Best" gave an **MKV** (AV1 + Opus). Since then "Best" with format MP4 sorts `res,fps,ext:mp4:m4a`, so among the top resolution it takes MP4-compatible streams: the same video now comes out as MP4 with the same AV1 2560×1440 stream and AAC audio (checked with ffprobe). Format MKV keeps taking any codec. Open file, Show in folder and Cancel work (checked by the maintainer). Linux and macOS app runs still to do — hence pre-release. Released together with v0.5 as version `0.5.0`.

## v0.5 — Queue, settings, error handling ✅ (Windows; Linux/macOS app runs pending)

- [x] Download queue with configurable concurrency (default 2, 1–4, changeable while running) and per-item cancel (DL-6) — `jobs/queue.rs`. FIFO in request order; jobs queue *before* their update check, so a job that waited still checks GitHub; a queued job shows "Waiting for a free slot…"; cancelling it just leaves the line.
- [x] Settings screen + persistence (§6.5), including installed tool versions and "Check now" (EN-8) — `settings.rs` (engine: `config/settings.json`, atomic, corrupt → defaults), `app/src-tauri/src/settings.rs`, `SettingsPanel.svelte`. Download folder (native picker), default quality/format, downloads at once, auto-start (off → pending card with its own quality/format and Start, DL-2), theme, "Open logs" (NF-7).
- [x] yt-dlp error → friendly message mapping with "Details" raw log (DL-7) — `jobs/errors.rs`: private, region, age-restricted, members-only, bot check, copyright, removed, premiere, format, 429, disk full, network, extractor breakage; unknown errors keep the message without the `[extractor] id:` prefix.
- [x] Graceful app exit: running and queued jobs are cancelled, with up to 3 s to kill processes and delete job folders (NF-3) — done in v0.4, covers the queue.
- [x] Integration tests for queue ordering, cancel mid-download, update-during-queue — `tests/jobs.rs` (fake yt-dlp, Unix; green on Linux and macOS CI) plus cross-platform unit tests in `queue.rs`. The macOS run caught a real bug: jobs joined the queue from their spawned task, so order followed task scheduling; fixed by joining in `Engine::download`.

**Done when:** 5 links dropped in a row download 2 at a time, one can be cancelled cleanly, a private video shows "Video is private", and settings survive a restart.

> Covered by automated tests (queue order and limits, cancel while queued and mid-download, "Video is private", settings round-trip; green on all three OSes in CI) and checked by hand in the app on Windows 11 by the maintainer: five links at once (2 run, 3 wait), cancel, a private video, theme switching, the folder picker, settings after a restart. Linux and macOS app runs still to do — hence pre-release. Version `0.5.0`.

> Changed after v0.5: downloads at once is fixed at 5 and is no longer a setting (DL-6); audio-only downloads have their own folder (falls back to the video folder); quality presets add 4K, 1440p, 480p and 360p. The Save-as pickers moved to the page header.

> Also added after v0.5: playlists and channels (DL-9, DL-10). Dropping one opens a browser (`CollectionBrowser.svelte`, engine `collections.rs`, `dropvid-cli list`) that loads 30 videos at a time; picked videos join the queue in order, optionally in a folder named after the playlist or channel. Channel tabs: Videos, Shorts, Past streams. Listing checked against real YouTube on Windows (channel tabs, Shorts, a 182-video playlist to its end); the app flow was checked with mocked data. The UI font is now Geist (bundled).

> Then: channels list titles only (no thumbnails); unavailable videos (private, deleted, members-only, sign-in only, live, upcoming) are hidden and counted; small icons across the UI; DropVid updates itself from its GitHub releases (EN-11: Tauri updater, signed `latest.json` from `.github/workflows/release.yml`, "Restart to update" in the sidebar and Settings). Self-update needs the `TAURI_SIGNING_PRIVATE_KEY` repo secret and a release marked latest before it can be tried end to end (`docs/RELEASING.md`).

> All of the above shipped as **v0.7** (version `0.7.0`, tag `v0.7`): the first release built and signed by `release.yml`. Older GitHub releases (v0.0–v0.3) were removed when v0.7 was published; their tags remain. There is no separate v0.6.

## v1.0 — Hardening & release

- [ ] Measure and meet NF-2 (cold start < 1 s, idle < 80 MB, drag feedback < 50 ms).
- [ ] Audit: no `unwrap`/`expect` on input/network paths; `cargo deny`/`cargo audit` clean (NF-3, NF-4).
- [ ] Installer < 15 MB (NF-6); code signing for Windows and macOS notarization.
- [x] Release workflow building installers for all targets on tag (`release.yml`, since v0.7).
- [ ] README, user-facing legal notice (R6), CHANGELOG.

**Done when:** v1.0.0 tagged, signed installers published, manual QA checklist passed on all three OSes.
