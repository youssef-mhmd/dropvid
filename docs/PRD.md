# DropVid — Product Requirements Document

| Field        | Value                         |
|--------------|-------------------------------|
| Status       | Draft v0.1                    |
| Last updated | 2026-12-13                    |
| Owner        | youssef-mhmd                  |
| Scope        | v1.0 (YouTube only)           |

---

## 1. Summary

DropVid is a desktop app for downloading videos by **dragging a link onto the window**. The UI notices a drag *as it enters* the window, works out whether what is being dragged is a link, and tells the user before they let go: "drop to download", "this link isn't supported yet", or "that's not a link".

Downloads run through DropVid's own **engine**, written in Rust, which manages its own copies of **yt-dlp** and **FFmpeg**. Before every download the engine checks the official GitHub releases of both tools and updates them if a newer version exists, so downloads don't break when YouTube changes.

v1 supports YouTube only. The engine is built so that more sites can be turned on later without restructuring.

## 2. Problem

- YouTube changes often. yt-dlp ships fixes quickly, but users with an old copy keep hitting broken downloads and don't know why.
- Command-line tools (yt-dlp + FFmpeg) are powerful but out of reach for most people, and they have to be installed and updated by hand.
- Existing GUI downloaders are slow to start, full of ads, or bundle stale tool versions.

## 3. Goals

| # | Goal | Measure |
|---|------|---------|
| G1 | Download a YouTube video in one gesture | Drag → drop → file on disk with no other required step |
| G2 | Tell the user what will happen **before** they drop | Drop-zone state updates within 50 ms of the drag entering the window |
| G3 | Never download with stale tools | 100% of downloads preceded by an update check (or an explicit, logged "check failed, using cached version") |
| G4 | Fast and reliable | Cold start < 1 s; idle memory < 80 MB; no crash on bad input |
| G5 | Zero manual setup | First launch fetches yt-dlp, FFmpeg and Deno automatically |

### Non-goals (v1)

- Sites other than YouTube (designed for, not enabled).
- Downloading a whole playlist or channel without looking at it: links open a list to pick from (DL-9, DL-10), and live streams stay out.
- Logged-in / members-only / age-restricted content that needs cookies.
- Video editing, trimming, or format conversion beyond what's needed to merge streams.
- Mobile apps or a browser extension.

## 4. Users

- **Casual user**: wants a video saved locally, doesn't know what yt-dlp is. Needs it to "just work".
- **Power user**: knows yt-dlp, wants a faster flow and sane defaults (quality, folder, audio-only) without typing commands.

## 5. User stories

1. As a user, when I start dragging a YouTube link from my browser onto DropVid, I see the window light up and say "Drop to download".
2. As a user, when I drag something that isn't a link (a file, an image, plain text), the window tells me it can't use it, so I don't drop by mistake.
3. As a user, when I drag a link from a site that isn't supported, I'm told so before I drop.
4. As a user, after dropping, I see the video title and thumbnail, then a progress bar with speed and ETA.
5. As a user, I can pick quality (best / 4K / 1440p / 1080p / 720p / 480p / 360p / audio-only) and separate folders for video and audio, and those choices are remembered.
6. As a user, I can paste a link (Ctrl/Cmd+V) instead of dragging.
7. As a user, I can queue several downloads and cancel any of them.
8. As a user, if the tools are being updated, I see "Updating engine…" instead of a silent pause.
9. As a user who is offline or rate-limited by GitHub, my download still proceeds with the tools I already have, and I'm told the update check was skipped.
10. As a user, I can drop a playlist link, see its videos, pick some or all of them, and download them in one go — into a folder named after the playlist if I like.
11. As a user, I can drop a channel link and browse its videos, shorts and past streams page by page, then pick the ones to download.

## 6. Functional requirements

### 6.1 Drop zone and link-intent detection (UI)

| ID | Requirement |
|----|-------------|
| UI-1 | The whole window is a drop target. |
| UI-2 | On `dragenter`/`dragover`, the UI classifies the drag **from its data types alone** (see note below) into: `link-likely` (`text/uri-list` or `text/x-moz-url` present), `text-maybe-link` (`text/plain` only), `file` (`Files` present), `unknown`. |
| UI-3 | Each class has a distinct visual state: link-likely → highlighted "Drop to download"; text-maybe-link → neutral "Drop if it's a link"; file → "Files aren't supported — drop a link"; unknown → muted. |
| UI-4 | On `drop`, the UI reads the payload, extracts the first URL, and sends it to the engine for validation. The engine is the source of truth for "is this supported". |
| UI-5 | Validation result states: `supported` (YouTube video) → start download flow; `collection` (playlist or channel) → open the browser (DL-9, DL-10); `unsupported-site`; `unsupported-kind` (e.g. live stream, home page); `not-a-link`. Each shows a short message for ~3 s. |
| UI-6 | Paste (Ctrl/Cmd+V anywhere in the window) goes through the same validation path as drop. |
| UI-7 | Leaving the window (`dragleave`) or pressing Esc resets the drop zone within one frame. |
| UI-8 | Drop-zone states are announced to screen readers (ARIA live region) and are not conveyed by color alone. |

> **Platform constraint.** Browsers/webviews only expose a drag's *types* during `dragenter`/`dragover`; the actual URL text is readable only on `drop`. So "detect before drop" means *intent* (is it a link-shaped drag?), and "is it a YouTube video?" is decided the instant it's dropped. On some platforms the drop may also arrive as a native window drag-drop event; the Tauri window must be configured so HTML5 drag events reach the webview (`dragDropEnabled: false`) and this must be verified on Windows, macOS and Linux (see Risk R3). Findings per OS are recorded in [`spikes/drag-drop.md`](spikes/drag-drop.md). On WebKitGTK a file drag advertises only `text/uri-list`, so it can't be told apart from a link until the drop.

### 6.2 Download flow

| ID | Requirement |
|----|-------------|
| DL-1 | On a valid link, the engine runs the update check (§6.3), then fetches metadata (title, duration, thumbnail, available formats) and shows a preview card. |
| DL-2 | Download starts automatically with the saved default quality; the user can change quality on the card before it starts (configurable "auto-start" setting, default on). |
| DL-3 | Progress reports: percent, downloaded/total bytes, speed, ETA, and stage (`queued` (waiting for a free slot, DL-6), `checking_updates`, `fetching_info`, `downloading_video`, `downloading_audio`, `downloading` (single combined file), `merging`, `converting` (audio extraction), `processing` (other FFmpeg fix-ups)), then a terminal `done` / `failed` / `cancelled`. Updates at most 10×/s to the UI. |
| DL-4 | Separate video/audio streams are merged with the managed FFmpeg into MP4 (H.264/AAC where available) or MKV when MP4 isn't possible without re-encoding. Audio-only outputs M4A (or MP3 via FFmpeg if chosen). |
| DL-5 | Output file names come from the video title, sanitized so they're valid on Windows, macOS and Linux; collisions get ` (1)`, ` (2)`… suffixes. Each job downloads into its own hidden `.dropvid-*` folder inside the output folder; only the finished file is moved out. |
| DL-6 | Queue: up to 5 concurrent downloads (fixed, not a setting); the rest wait. Each item can be cancelled; cancelling kills yt-dlp and the FFmpeg processes it started (Unix: process group; Windows: `taskkill /T`) and deletes the job's folder with all partial files. |
| DL-7 | Errors from yt-dlp are mapped to plain messages (e.g. "Video is private", "Video unavailable in your region", "Network error — retry?"), with the raw log available behind a "Details" toggle. |
| DL-8 | Finished items offer "Open file" and "Show in folder". |
| DL-9 | Playlists: a playlist link (`/playlist?list=…`, or `watch?list=…` without a video) opens a browser listing its videos 30 at a time as the user scrolls (thumbnail, title, duration, views). The user picks videos (click, Shift-click for a range, "Select all" for the loaded ones) and downloads them with one quality/format; they join the queue (DL-6) in list order, by default inside a folder named after the playlist. A video link that carries `list=` stays a single video. Videos that can't be downloaded — private, deleted, members-only, sign-in only, live now or upcoming — are hidden, and the browser says how many. |
| DL-10 | Channels: a channel link (`/@handle`, `/channel/…`, `/c/…`, `/user/…`, with or without a tab) opens the same browser with tabs for Videos, Shorts and Past streams, as a titles-only list (title, duration, views; no thumbnails) so long channels scan quickly. Shorts are downloaded as normal videos. Live and upcoming streams are hidden. Listing a page runs the update check first (fail-open, EN-2) but doesn't take a download slot. |

### 6.3 Engine and tool updates

The engine is a Rust library crate (`dropvid-engine`) that the app calls. It owns the yt-dlp, FFmpeg and Deno binaries; it never relies on copies on the user's `PATH`.

| ID | Requirement |
|----|-------------|
| EN-1 | Binaries live in the app data directory, one directory per installed version: `<data_dir>/bin/<tool>/<version-dir>/{yt-dlp,ffmpeg,ffprobe}[.exe]`. `bin/manifest.json` records, per tool, version, release tag, repo, source URL + SHA-256 of each asset, and install time. |
| EN-2 | **Before every download**, the engine checks the latest release of each tool on GitHub (sources in §6.4). A tool is updated when the SHA-256 published for this platform's asset differs from the installed one — no version-string comparison. The binary paths are only obtainable from this check (`Updater::ensure_ready`). |
| EN-3 | If changed: download to a staging dir while hashing → verify SHA-256 against the release's checksum file → unpack only the needed executables → `chmod +x` (Unix) → move into a new version dir → atomically rewrite the manifest → delete unused old versions. A failed verification aborts the update and keeps the old binary. |
| EN-4 | Update checks use plain `github.com` release URLs, not the REST API: `GET /<repo>/releases/latest/download/<checksums>` redirects to `/<repo>/releases/download/<tag>/…`, which gives the latest tag; the checksum file and assets are then fetched from that tag. This costs two small requests per tool and no API quota. Requests send `User-Agent: DropVid/<version>` and no personal data. |
| EN-5 | **Fail-open:** if the check fails (offline, timeout > 5 s, HTTP 403/429 rate limit), the download continues with the installed version and the UI shows a non-blocking notice. If no binary is installed at all, the download fails with a clear "Couldn't install the engine — check your connection" message. |
| EN-6 | Concurrent downloads share one update check: if a check/update is in progress, other downloads wait for it and reuse its result. Updates install side-by-side in a new version dir; a running job holds a lease on the version it started with, and old versions are deleted only when no lease holds them. |
| EN-7 | First launch runs the install automatically with a visible progress screen. |
| EN-8 | Settings show installed versions of yt-dlp, FFmpeg and Deno and a "Check now" button. |
| EN-9 | The engine spawns yt-dlp with explicit arguments (`--ignore-config`, `--no-update`, `--no-playlist`, `--ffmpeg-location` pointing at the managed FFmpeg, `--newline`, `--print` for video info and the final path, `--progress-template` for download and post-processing progress, `--` before the URL) and parses its stdout **and stderr** line by line (yt-dlp prints post-processing progress on stderr). yt-dlp's own self-updater is disabled so DropVid is the only thing that updates it. Live and upcoming streams are refused as soon as the video info arrives. Listing a playlist or channel (DL-9, DL-10) runs yt-dlp with `--ignore-config --no-update --flat-playlist --dump-single-json --playlist-items <from>:<to>` and `--` before the URL; it downloads nothing. |
| EN-10 | The site check is a pluggable `Provider` trait (`matches(url)`, `classify(url) -> {Video, Playlist, Channel, Live, …}`, `ytdlp_args(...)`). v1 ships only `YouTubeProvider` (youtube.com, www/m/music subdomains, youtu.be, /shorts/). Adding a site = adding a provider. |
| EN-11 | **DropVid updates itself.** On start (after 10 s) and every 6 h, release builds check `latest.json` on the latest (non-pre-release) GitHub release of DropVid's own repo, with Tauri's updater. A newer version is downloaded in the background and its signature checked against the public key built into the app; the user then restarts from the sidebar or Settings ("Restart to update"), which stops running downloads first (NF-3). Settings: "Update DropVid automatically" (default on) and "Check for updates". Installers and `latest.json` are built and signed by `.github/workflows/release.yml` on a version tag (`docs/RELEASING.md`). Failures are quiet for automatic checks and shown for manual ones. |

### 6.4 Update sources

| Tool | Platforms | Repo | Release | Checksums |
|------|-----------|------|---------|-----------|
| yt-dlp | all | `yt-dlp/yt-dlp` | latest | `SHA2-256SUMS` in the release |
| FFmpeg | Windows, Linux | `yt-dlp/FFmpeg-Builds` | latest (rolling tag `latest`, master builds) | `checksums.sha256` in the release |
| FFmpeg | macOS | `eugeneware/ffmpeg-static` | **pinned** tag `b6.1.1` (FFmpeg 6.1.1) | **pinned** SHA-256s in the engine source |
| Deno | all | `denoland/deno` | latest | `<asset>.sha256sum` in the release (`sha256sum` format; PowerShell `Get-FileHash` format on Windows) |

yt-dlp assets: `yt-dlp.exe` / `yt-dlp_arm64.exe` (Windows), `yt-dlp_macos` (macOS, universal), `yt-dlp_linux` / `yt-dlp_linux_aarch64` (Linux).
FFmpeg assets: `ffmpeg-master-latest-{win64,winarm64}-gpl.zip`, `ffmpeg-master-latest-{linux64,linuxarm64}-gpl.tar.xz`, `{ffmpeg,ffprobe}-darwin-{x64,arm64}.gz`.
Deno assets: `deno-{x86_64,aarch64}-{pc-windows-msvc,apple-darwin,unknown-linux-gnu}.zip`.

> **Deno (added in v0.7.1).** yt-dlp needs a JavaScript runtime to solve YouTube's challenges; without one most formats are missing and downloads fail with HTTP 403. Deno is the runtime yt-dlp enables by default. yt-dlp is run with `--no-js-runtimes --js-runtimes deno:<managed path>`, so a Deno (or Node, Bun…) on `PATH` is never used.

> **FFmpeg sources (decision D1, decided in v0.1).** The official `FFmpeg/FFmpeg` repo publishes no binaries. `yt-dlp/FFmpeg-Builds` is maintained by the yt-dlp team and includes the patches yt-dlp relies on, but has no macOS builds. The macOS source (`eugeneware/ffmpeg-static`) publishes no checksum files, so its SHA-256s are pinned in the engine and macOS FFmpeg only changes with a DropVid release — it is never installed unverified. Its pinned build is FFmpeg 6.1.1; this is fine for merging streams, which is all DropVid uses FFmpeg for. Revisit if a macOS source with published checksums appears.
>
> All downloads must stay on HTTPS to `github.com` or `*.githubusercontent.com`, including redirects.

## 6.5 Settings

Video folder (default: OS Downloads folder), audio folder (default: same as the video folder; audio-only downloads go here), default quality (best / 2160p / 1440p / 1080p / 720p / 480p / 360p / audio-only), container preference (MP4/MKV), audio-only format (M4A/MP3), auto-start on drop, theme (system/light/dark). The number of concurrent downloads is fixed at 5 (DL-6). Stored as a TOML/JSON file in the app config directory.

## 7. Non-functional requirements

| ID | Requirement |
|----|-------------|
| NF-1 | **Platforms:** Windows 10+, macOS 12+ (Intel & Apple Silicon), Linux x86_64 (and aarch64 where yt-dlp/FFmpeg builds exist). |
| NF-2 | **Performance:** cold start < 1 s on a mid-range machine; idle RAM < 80 MB; drop-zone state change < 50 ms. |
| NF-3 | **Reliability:** no `unwrap()`/`expect()` on any path reachable from user input or network data; every child process is killed on app exit or cancel; partial files cleaned up. |
| NF-4 | **Security:** only HTTPS; only downloads from the allow-listed GitHub repos; SHA-256 verified before any binary is made executable; URL passed to yt-dlp as a separate argument (never through a shell); `--` before the URL so it can't be read as an option. |
| NF-5 | **Privacy:** no telemetry in v1. The only network calls are GitHub (engine and app updates) and the video site (listing, thumbnails, download). |
| NF-6 | **Package size:** installer < 15 MB (tools are fetched on first run, not bundled). |
| NF-7 | **Logs:** rotating log file in the app data dir, readable from Settings → "Open logs". |

## 8. Architecture

```
┌──────────────────────── Tauri app (dropvid-app) ────────────────────────┐
│  Webview UI (TypeScript)                                                │
│   • drop zone + intent detection  • queue view  • settings              │
│            │  invoke() commands           ▲ events (progress, status)   │
│            ▼                              │                             │
│  Tauri command layer (Rust)  ──────────────┘                            │
└────────────┬────────────────────────────────────────────────────────────┘
             ▼
┌──────────────────────── dropvid-engine (Rust lib) ──────────────────────┐
│  providers/   Provider trait, YouTubeProvider (URL → supported? kind?)  │
│  updater/     GitHub release check, download, SHA-256 verify, swap     │
│  tools/       manifest, binary paths, version probing                   │
│  jobs/        queue, spawn yt-dlp (tokio::process), progress parsing,   │
│               cancellation, cleanup                                     │
│  errors       thiserror types mapped to user-facing messages            │
└──────────────┬───────────────────────────────┬──────────────────────────┘
               ▼                               ▼
        yt-dlp (managed)  ──uses──▶   ffmpeg / ffprobe (managed)
```

**Tech choices**

- **App shell:** Tauri v2 — Rust backend, small binaries, native webview.
- **Engine:** Rust, `tokio` (async runtime + process spawning), `reqwest` with `rustls` (HTTPS), `serde`/`serde_json`, `sha2`, `thiserror`, `tracing`, `semver`/date-version compare, `url`.
- **Frontend:** TypeScript + SvelteKit (SPA mode via adapter-static; decision D2). No heavy UI kit.
- **Workspace layout:** Cargo workspace with `crates/dropvid-engine` (no Tauri dependency, testable on its own), `crates/dropvid-cli` (engine without the UI) and `app/` (`app/src-tauri` Rust shell + `app/src` SvelteKit UI).

## 9. UX notes

- Single window, ~480×560 default. Empty state is one big drop target: an icon and "Drop a YouTube link here (or paste)".
- While a drag is over the window, the whole window becomes the drop zone (border + tint + message), so it's obvious from across the screen.
- The download list sits below the drop zone and grows as items are added.
- Engine status lives in a small footer: "Engine up to date · yt-dlp 2026.12.01" / "Updating yt-dlp…" / "Offline — using yt-dlp 2026.11.20".

## 10. Risks

| ID | Risk | Mitigation |
|----|------|------------|
| R1 | GitHub API unauthenticated limit (60 req/h per IP) hit by heavy users or shared IPs, since checks run before *every* download. | **Resolved in v0.1:** the REST API isn't used at all (EN-4); one shared check across concurrent jobs (EN-6); fail-open on 403/429 (EN-5). |
| R2 | No official FFmpeg binaries (see D1). | yt-dlp/FFmpeg-Builds with published checksums on Windows/Linux; pinned, checksum-verified build on macOS (§6.4). |
| R3 | Drag-and-drop behaves differently per OS webview (WebView2, WKWebView, WebKitGTK); some don't expose `text/uri-list` during dragover. | Prototype detection on all three in v0.3 before building the rest of the UI; fall back to treating any `text/plain` drag as "maybe a link". |
| R4 | macOS Gatekeeper / Windows SmartScreen block downloaded binaries. | Remove quarantine attribute after verification on macOS; document SmartScreen behavior; sign the app itself in v1.0. |
| R5 | YouTube breaks yt-dlp between releases. | That's the reason for update-before-download; surface "update available but not yet released" errors clearly. |
| R6 | Legal / Terms of Service of video platforms. | Include a notice that users are responsible for having the right to download content; no DRM circumvention; no features aimed at bypassing access controls. |

## 11. Open decisions

| ID | Decision | Recommendation |
|----|----------|----------------|
| D1 | FFmpeg binary source | **Decided (v0.1):** yt-dlp/FFmpeg-Builds (Win/Linux), pinned eugeneware/ffmpeg-static b6.1.1 (macOS) — see §6.4 |
| D2 | Frontend framework | **Decided (v0.0):** SvelteKit in SPA mode (adapter-static), TypeScript |
| D3 | Bundle tools in installer vs. fetch on first run | Fetch on first run (keeps installer small, always current) |
| D4 | Version-compare strategy | **Decided (v0.1):** no version comparison — update when the published SHA-256 differs from the installed one (EN-2). Versions shown to users come from running `yt-dlp --version` / `ffmpeg -version`. |

## 12. Future (post-v1)

More sites via new providers, channel playlists tab, subtitles, cookies-from-browser for logged-in content, clipboard watcher ("you copied a YouTube link — download?"), browser extension, system tray mode, CLI.
