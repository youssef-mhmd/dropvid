# Handoff — state of DropVid (2026-12-13)

For the next agent picking up this repo. Read `CLAUDE.md` (rules), `docs/PRD.md` (requirements) and
`docs/MILESTONES.md` (roadmap) first; this file is the short "where are we" on top of them.

## Branch and versions

- All work is on branch **`claude/pensive-planck-f2gxha`** (the repo's default; there is no `main`).
- Milestones are versions: v0.0 … v0.5, then v1.0 (rule in `CLAUDE.md`). GitHub has a milestone per
  version; v0.0–v0.2 are closed, v0.3–v1.0 open.
- Tags and releases v0.0–v0.3 exist on GitHub; v0.3 is still marked pre-release until the maintainer flips it. Code version is `0.3.0`.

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

## v0.4 — UI ↔ engine integration (in progress)

Done (see `docs/MILESTONES.md` § v0.4):
- Engine: `Engine::status()` (installed versions, no network), `Engine::with_update_events(paths, sink)`,
  `Engine::check_updates()`.
- Shell: `app/src-tauri/src/updates.rs` (`engine_status`, `engine_update`, `engine://status`, update
  byte-progress throttled to 10/s) and `downloads.rs` (`start_download` re-validates, `cancel_download`,
  `open_file` / `show_in_folder` by job id, `download://{progress,info,done,error,cancelled}`, cancel on
  exit). Event JSON is pinned by unit tests; keep `app/src/lib/engine.ts` in step.
- UI: `FirstRun.svelte` (EN-7), `DownloadCard.svelte`, pure state in `downloads.ts` / `engineStatus.ts`
  (vitest), Quality + Format pickers (`choice.ts`, localStorage until v0.5), footer notices.
- Verified on Windows 11: fresh install → setup → YouTube download into Downloads.

Left:
- Check by hand on Windows: Cancel (partials gone), offline notice. (Open file and Show in folder: ✅.)
- Linux and macOS runs; then version `0.4.0` (Cargo.toml, app/package.json, tauri.conf.json), and the
  maintainer tags `v0.4`.

## v0.5 — queue, settings, errors (in progress)

Done (see `docs/MILESTONES.md` § v0.5): download queue (`jobs/queue.rs`, default 2, 1–4), friendly yt-dlp
errors (`jobs/errors.rs`), settings file (`settings.rs`) with a Settings screen (folder picker, defaults,
downloads at once, auto-start → pending cards, theme, versions + Check now, Open logs). CI is green on
Windows, macOS and Linux, including the queue integration tests.

Left:
- Hand checks in the app: five links at once (2 run, 3 wait), cancel one, a private video, theme
  switch (window theme → `prefers-color-scheme`), folder picker, settings after restart.
- v0.4 leftovers: Cancel check on Windows; Linux/macOS app runs.
- Then versions `0.4.0` / `0.5.0` and the maintainer's tags.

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
