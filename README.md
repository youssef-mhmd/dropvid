# DropVid

Drag a video link onto the window, get the video. DropVid sees the drag coming, tells you whether it can use it before you let go, and downloads it with its own engine: managed copies of [yt-dlp](https://github.com/yt-dlp/yt-dlp) and FFmpeg that are checked for updates before every download.

v1 supports YouTube. Built with Rust and [Tauri v2](https://tauri.app) + SvelteKit.

> **Status:** early development — see [`docs/MILESTONES.md`](docs/MILESTONES.md).

## Development

Prerequisites: Rust (stable, ≥ 1.89), Node.js 22, and the [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS.

```bash
cd app && npm install                  # frontend deps
cd app && npm run tauri dev            # run the app with hot reload
cargo test --workspace                 # Rust tests
cargo run -p dropvid-cli -- paths      # engine CLI
```

`app/build/` must exist before `cargo build`/`clippy` on the app crate, so run `npm run build` in `app/` once first.

## Docs

- [Product requirements](docs/PRD.md)
- [Milestones](docs/MILESTONES.md)

## Legal

You are responsible for having the right to download any content you use DropVid with.

## Credits

- Drop-zone look and "magnetic" pull are inspired by the [Magnetic Drop Zone](https://www.dqnamo.com/lab/magnetic-drop-zone) study by dqnamo. DropVid's version is a separate Svelte implementation for links.
- Icons: [Phosphor Icons](https://phosphoricons.com) (MIT, © Phosphor Icons).
- Colours: [Radix Colors](https://www.radix-ui.com/colors) scales (MIT, © WorkOS).
