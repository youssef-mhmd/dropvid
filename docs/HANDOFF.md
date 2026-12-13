# Handoff — state of DropVid (2026-12-13)

For the next agent picking up this repo. Read `CLAUDE.md` (rules), `docs/PRD.md` (requirements) and
`docs/MILESTONES.md` (roadmap) first; this file is the short "where are we" on top of them.

## Branch and versions

- All work is on branch **`main`** (the repo's default).
- Milestones are versions: v0.0 … v0.5, v0.7, then v1.0 (rule in `CLAUDE.md`). GitHub has a milestone per
  version; v0.0–v0.2 are closed, v0.3–v1.0 open.
- Code version is `0.7.1` (v0.7 plus managed Deno, which YouTube now needs; tag `v0.7.1`). GitHub's release **v0.7** was the first marked Latest (installers built by `release.yml`); the
  older releases were deleted, their tags v0.0–v0.3 kept. Installed apps update only from the release marked latest:
  `release.yml` publishes new versions as pre-releases, and they reach users once the maintainer marks them latest.

## What's done

- **v0.0** skeleton: Cargo workspace (`crates/dropvid-engine`, `crates/dropvid-cli`, `app/src-tauri`),
  SvelteKit SPA in `app/src`, CI on Windows/macOS/Linux (fmt, clippy -D warnings, tests, Prettier,
  svelte-check, vitest, build).
- **v0.1** engine updater: yt-dlp + FFmpeg installed from their GitHub releases, SHA-256 verified,
  side-by-side version dirs with leases, fail-open checks before every download. Release checks use the
  `releases/latest/download/…` redirect, never the REST API. Verified against real GitHub.
- **v0.2** YouTube provider + download jobs: `Engine::validate(text)` and
  `Engine::download(url, options) -> JobHandle` (progress events, cancel kills the process tree, per-job
  `.dropvid-*` work folder). CLI: `cargo run -p dropvid-cli -- download <url>`. A real YouTube
  download was verified on Windows 11 through the app in v0.4.
- **v0.3** drop zone (`app/src/lib/DropZone.svelte`, `app/src/lib/drag/*`): drag intent from
  `dataTransfer.types` only, validation through the real engine via the `validate_url` Tauri command,
  paste support, Esc reset, ARIA live region. Restyled after dqnamo's "Magnetic Drop Zone" study
  (re-implemented, not copied; credits in README): Phosphor icons + Radix colour scales (both MIT).
  Ctrl+Shift+D opens a drag inspector for recording what a webview exposes.

## v0.3 drag check (done 2026-12-13)

Recorded in `docs/spikes/drag-drop.md`: Linux (WebKitGTK) and Windows (WebView2, drags from Chrome
and Explorer) verified; Edge/Firefox not checked; macOS **not tested** (no Mac). The maintainer flips
the v0.3 release out of pre-release.

## v0.4 + v0.5 (done on Windows, version 0.5.0)

v0.4 (UI ↔ engine: commands/events, first-run install, download cards, footer) and v0.5 (queue,
settings, friendly errors) are verified on Windows 11 by the maintainer and in CI on all three OSes.
Details and file pointers: `docs/MILESTONES.md`.

Left:
- Maintainer: tag `v0.5` and publish it as a pre-release (covers v0.4 too).
- Run the app on Linux and macOS (drop a link, queue, settings); then flip the release out of
  pre-release.
- Next: v1.0 — hardening & release (`docs/MILESTONES.md` § v1.0).

## After v0.5 (on the branch, not released yet)

- UI: header Save-as pickers, rounded dropdowns, fixed 5 downloads at once, separate audio folder,
  more quality presets, Geist font, small icons throughout.
- Playlists and channels (DL-9, DL-10): engine `collections.rs`, app `browse.rs`,
  `CollectionBrowser.svelte`; `dropvid-cli list <url>` to try listing against real YouTube.
- DropVid updates itself (EN-11): `app/src-tauri/src/app_update.rs`, `.github/workflows/release.yml`,
  `docs/RELEASING.md`. Before it can work end to end the maintainer must add the
  `TAURI_SIGNING_PRIVATE_KEY` secret, tag a release and mark it latest.

## Gotchas learned so far

- `tests/jobs.rs` is Unix-only (fake yt-dlp is a shell script) and doesn't compile on Windows: changes to it
  are first checked by CI. Pushing again cancels the running CI for this branch.

- WebView2: a Chrome link drag also carries `Files` (a `.url` shortcut) — link types must win over
  `Files`. A file-only drag gets `dropEffect = "none"`, so no `drop` event fires for it.

- WebKitGTK: `dragleave` fires with `relatedTarget === null` on moves inside the page (use the depth
  counter); file drags expose only `text/uri-list` and an empty payload on drop (treated as files); with
  Ctrl held `e.key` is a control character (use `e.code`).
- yt-dlp prints post-processing progress on **stderr**; parse both pipes.
- A job can emit events before `start_download` returns its id; the page buffers them (`addWithBacklog`).
- In containers, killed children can linger as zombies; liveness checks in tests treat `Z` as dead.
- `@tauri-apps/*` npm packages must stay on the same major.minor as the `tauri` crates.
- `tauri build` needs `app/build/` first (`cd app && npm run build`).
