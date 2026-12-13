<p align="center">
  <img src="brand/logo/dropvid-horizontal.svg" alt="DropVid" width="320">
</p>

<p align="center">
  <strong>Drag a video link onto the window. Get the video.</strong><br>
  A small desktop app for Windows, macOS and Linux that downloads YouTube videos,
  playlists and channels — no command line, no setup.
</p>

<p align="center">
  <a href="https://github.com/youssef-mhmd/dropvid/releases">Download</a> ·
  <a href="#features">Features</a> ·
  <a href="#how-to-use-it">How to use it</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#development">Development</a>
</p>

---

## What is DropVid?

DropVid is a drag-and-drop video downloader. Drag a YouTube link from your
browser onto the window, or press <kbd>Ctrl</kbd>+<kbd>V</kbd>, and the file lands
in your Downloads folder.

The window reacts **while you drag**: it tells you whether it can use the link
before you let go. Behind it is a small engine that manages its own copies of
[yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org).
It installs them on first launch and checks GitHub for updates before every
download, so the tools stay current without you thinking about them.

## Features

| | |
|---|---|
| **Drop or paste** | Drag a link from any browser, or paste it. The drop zone says "Drop to download", "Files aren't supported", and so on, before you drop. |
| **Videos** | Best, 4K, 1440p, 1080p, 720p, 480p, 360p or audio only. MP4 or MKV for video, M4A or MP3 for audio. |
| **Playlists** | Drop a playlist link to see its videos with thumbnails. Pick some or all (click, Shift-click for a range), then download them in order, into a folder named after the playlist if you like. |
| **Channels** | Drop a channel link to browse its Videos, Shorts and Past streams as a quick list of titles, loading more as you scroll. |
| **Hides what won't work** | Private, deleted, members-only, sign-in only, live and upcoming videos are left out of lists, and DropVid tells you how many it hid. |
| **Queue** | Up to 5 downloads run at once; the rest wait their turn. Cancel any of them; partial files are cleaned up. |
| **Separate folders** | One folder for videos and another for audio. |
| **Always up to date** | yt-dlp, FFmpeg and Deno are checked before every download. DropVid itself updates from its GitHub releases, and you choose when to restart. |
| **Desktop-native** | Light and dark themes, keyboard friendly, screen-reader announcements, no browser extension needed. |

## Install

1. Open the [Releases page](https://github.com/youssef-mhmd/dropvid/releases).
2. Download the file for your system:
   - **Windows:** `DropVid_…_x64-setup.exe` (or the `.msi`)
   - **macOS:** `DropVid_…_universal.dmg` (Apple silicon and Intel)
   - **Linux:** `DropVid_…_amd64.AppImage` (updates itself), or the `.deb` / `.rpm`
3. Open DropVid. The first launch downloads yt-dlp, FFmpeg and Deno, which takes a
   few seconds.

> macOS builds aren't notarized yet. The first time, right-click the app and
> choose **Open**.

## How to use it

1. **Drop a link.** Drag a YouTube link from your browser's address bar or a
   page onto DropVid, or copy it and press <kbd>Ctrl</kbd>+<kbd>V</kbd>
   (<kbd>⌘</kbd>+<kbd>V</kbd> on a Mac).
2. **Choose how to save it.** The **Save as** pickers at the top set the quality
   and format for new links, and the folder button next to them picks where
   files go.
3. **Playlists and channels** open a browser instead of downloading straight
   away. Pick the videos you want and press **Download**.
4. **When a download finishes**, use **Open** or **Show in folder**. If one
   fails, **Show details** has the full log and **Retry** tries again.

Settings has the video and audio folders, default quality, "Start downloads
right away", theme, app updates, and the engine versions with **Check now**.

## How it works

```
 drag / paste ──▶ DropVid window ──▶ dropvid-engine ──▶ yt-dlp + FFmpeg ──▶ your folder
                  (Svelte UI)        (Rust)             (managed copies,
                                                         updated from GitHub)
```

- **Before every download**, the engine asks GitHub whether yt-dlp or FFmpeg has
  a new release. New versions are downloaded only from their official
  repositories and **verified with SHA-256 before they're used**. If you're
  offline, it carries on with the copies it has and tells you.
- **Each download** runs in its own hidden folder next to the final file, and
  only the finished file is moved out. Cancelling removes everything else.
- **DropVid's own updates** come from this repository's releases and are
  signed. The app checks the signature before installing anything.

## Privacy

No accounts, no telemetry, no analytics. DropVid only connects to:

- **GitHub**, to update yt-dlp, FFmpeg, Deno and DropVid itself;
- **the video site**, to list and download what you asked for.

Fonts and icons are bundled with the app. Settings and logs stay on your
computer, and the logs are one click away in Settings.

## Not supported (yet)

Sites other than YouTube, live streams, and anything that needs you to be
signed in (members-only or age-restricted videos).

## Development

Built with Rust, [Tauri v2](https://tauri.app) and SvelteKit (Svelte 5,
TypeScript).

**Prerequisites:** Rust (stable, ≥ 1.89), Node.js 22, and the
[Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS.

```bash
cd app && npm install && npm run build     # once: the app crate needs app/build/
cd app && npm run tauri dev                # run the app with hot reload

cargo test --workspace                     # Rust tests
cd app && npm test                         # UI tests (vitest)
cd app && npm run lint && npm run check    # Prettier + svelte-check

cargo run -p dropvid-cli -- download <url> -q 720p   # the engine without the UI
cargo run -p dropvid-cli -- list <playlist-or-channel>
```

### Project layout

| Path | What's there |
|---|---|
| `crates/dropvid-engine` | The engine: tool updates, link checks, download queue, playlist/channel listing. No UI code. |
| `crates/dropvid-cli` | A thin command line over the engine, for testing. |
| `app/src` | The SvelteKit interface. |
| `app/src-tauri` | The desktop shell: commands and events between the interface and the engine, and app updates. |
| `docs/` | [Product requirements](docs/PRD.md), [milestones](docs/MILESTONES.md), [releasing](docs/RELEASING.md). |
| `brand/` | Logo, app icons, colours and usage rules ([brand guide](brand/README.md)). |

Contributor rules are in [`CLAUDE.md`](CLAUDE.md).

## Legal

You are responsible for having the right to download any content you use
DropVid with. DropVid is not affiliated with YouTube or Google.

## Credits

- yt-dlp, FFmpeg and Deno do the heavy lifting; DropVid downloads them from
  their official GitHub releases ([yt-dlp/yt-dlp](https://github.com/yt-dlp/yt-dlp),
  [yt-dlp/FFmpeg-Builds](https://github.com/yt-dlp/FFmpeg-Builds),
  [denoland/deno](https://github.com/denoland/deno)).
- The drop zone's "magnetic" pull is inspired by the
  [Magnetic Drop Zone](https://www.dqnamo.com/lab/magnetic-drop-zone) study by
  dqnamo. DropVid's version is a separate Svelte implementation for links.
- Icons: [Kubai Icons](https://icons.kubai.design/) line set (MIT, © Kubai087 and
  the Kubai Icons contributors); licence in `app/src/lib/icons/LICENSE`.
- Font: [Geist and Geist Mono](https://vercel.com/font) (SIL Open Font License
  1.1, © Vercel), bundled from `@fontsource-variable/geist` and
  `@fontsource-variable/geist-mono`.
- Windows caption buttons use the system's Segoe Fluent Icons font.
- The drag inspector uses a few [Radix Colors](https://www.radix-ui.com/colors)
  grays (MIT, © WorkOS).
