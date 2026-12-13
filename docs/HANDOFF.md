# Handoff — state of DropVid (2026-12-13)

For the next agent picking up this repo. Read `CLAUDE.md` (rules), `docs/PRD.md` (requirements) and
`docs/MILESTONES.md` (roadmap) first; this file is the short "where are we" on top of them.

## Branch and versions

- All work is on branch **`claude/pensive-planck-f2gxha`** (the repo's default; there is no `main`).
- Milestones are versions: v0.0 … v0.5, then v1.0 (rule in `CLAUDE.md`). GitHub has a milestone per
  version; v0.0–v0.2 are closed, v0.3–v1.0 open.
- Tags and releases v0.0–v0.3 exist on GitHub; **v0.3 is a pre-release**. Code version is `0.3.0`.

## What's done

- **v0.0** skeleton: Cargo workspace (`crates/dropvid-engine`, `crates/dropvid-cli`, `app/src-tauri`),
  SvelteKit SPA in `app/src`, CI on Windows/macOS/Linux (fmt, clippy -D warnings, tests, Prettier,
  svelte-check, vitest, build).
- **v0.1** engine updater: yt-dlp + FFmpeg installed from their GitHub releases, SHA-256 verified,
  side-by-side version dirs with leases, fail-open checks before every download. Release checks use the
  `releases/latest/download/…` redirect, never the REST API. Verified against real GitHub.
- **v0.2** YouTube provider + download jobs: `Engine::validate(text)` and
  `Engine::download(url, options) -> JobHandle` (progress events, cancel kills the process tree, per-job
  `.dropvid-*` work folder). CLI: `cargo run -p dropvid-cli -- download <url>`. The e2e test with real
  yt-dlp/FFmpeg passes on a local HLS stream; **a real YouTube download has not been verified yet** (the
  cloud sandbox blocks youtube.com) — try `cargo run -p dropvid-cli -- download <youtube-url> --out <dir>`
  locally.
- **v0.3** drop zone (`app/src/lib/DropZone.svelte`, `app/src/lib/drag/*`): drag intent from
  `dataTransfer.types` only, validation through the real engine via the `validate_url` Tauri command,
  paste support, Esc reset, ARIA live region. Restyled after dqnamo's "Magnetic Drop Zone" study
  (re-implemented, not copied; credits in README): Phosphor icons + Radix colour scales (both MIT).
  Ctrl+Shift+D opens a drag inspector for recording what a webview exposes.

## Open in v0.3 (why it's still a pre-release)

Per-OS drag check, recorded in `docs/spikes/drag-drop.md`:
- Linux (WebKitGTK): fully verified with real drags.
- Windows (WebView2) + Chrome: link hover shows "Drop to download" ✅ (maintainer). Still to check:
  link drop → "YouTube video", text drag → "Drop if it's a link", file drag → "Files aren't supported",
  and Edge/Firefox.
- macOS (WKWebView): not tested. If no Mac is available, mark it "not tested" and release v0.3 on
  Windows + Linux.

When these are done: tick the box in `docs/MILESTONES.md`, close the v0.3 GitHub milestone, and the
maintainer flips the v0.3 release out of pre-release.

## Next: v0.4 — UI ↔ engine integration

See `docs/MILESTONES.md` § v0.4. Starting points:
- `app/src-tauri/src/lib.rs` has `app_info` and `validate_url`; add `start_download`,
  `cancel_download`, `engine_status`, `engine_update` and the `download://*` / `engine://status` events.
  The engine is already managed as Tauri state.
- `app/src/routes/+page.svelte` → `onlink()` is where a supported link should start a download (it only
  logs now).
- Keep the engine free of Tauri types; map engine events to Tauri events in `app/src-tauri`.
- At the end: set version `0.4.0` (Cargo.toml, app/package.json, app/src-tauri/tauri.conf.json), and the
  maintainer tags `v0.4` and publishes the release.

## Gotchas learned so far

- WebKitGTK: `dragleave` fires with `relatedTarget === null` on moves inside the page (use the depth
  counter); file drags expose only `text/uri-list` and an empty payload on drop (treated as files); with
  Ctrl held `e.key` is a control character (use `e.code`).
- yt-dlp prints post-processing progress on **stderr**; parse both pipes.
- In containers, killed children can linger as zombies; liveness checks in tests treat `Z` as dead.
- `@tauri-apps/*` npm packages must stay on the same major.minor as the `tauri` crates.
- `tauri build` needs `app/build/` first (`cd app && npm run build`).
