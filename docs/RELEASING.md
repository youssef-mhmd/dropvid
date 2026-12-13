# Releasing DropVid

DropVid updates itself from its GitHub releases (PRD EN-11). This is how a
release gets the files it needs.

## One-time setup: the updater signing key

Installed apps only accept updates signed with the key whose public half is in
`app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).

- The private key is **not** in the repo. The maintainer keeps it (generated with
  `npx tauri signer generate --ci -w ~/.tauri/dropvid-updater.key`).
- Add it to the repository secrets as `TAURI_SIGNING_PRIVATE_KEY` (the file's
  contents). If the key has a password, add `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
  too; the current key has none.

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/dropvid-updater.key
```

**Back the key up.** If it's lost, apps already installed can never update again
and users have to reinstall by hand. If it leaks, replace it: new key pair, new
`pubkey` in `tauri.conf.json`, release, and users of older versions reinstall.

## Each release

1. Land the milestone, set the version in `Cargo.toml`, `app/package.json` and
   `app/src-tauri/tauri.conf.json` (CLAUDE.md).
2. Tag and push: `git tag v0.N && git push origin v0.N`.
3. `.github/workflows/release.yml` builds Windows (NSIS + MSI), macOS (universal
   `.dmg` + `.app.tar.gz`) and Linux (AppImage, `.deb`, `.rpm`), signs the
   updater files and uploads everything plus `latest.json` to the release as a
   **pre-release**. Re-run it for an existing tag from the Actions tab
   (`workflow_dispatch`, input `tag`).
4. Check the installers on each OS.
5. Mark the release as the latest release (not a pre-release). Only then do
   installed apps see it: they read
   `releases/latest/download/latest.json`, which skips pre-releases.

## Notes

- `npm run tauri build` on your machine needs `TAURI_SIGNING_PRIVATE_KEY` in the
  environment, because `createUpdaterArtifacts` is on; without it the bundle
  step fails after compiling. `npm run tauri dev` and `cargo build` don't need it.
- Debug builds don't check for updates automatically; "Check for updates" in
  Settings still works.
- On Linux only the AppImage updates itself; `.deb`/`.rpm` installs update
  through the package manager (or a new download).
- macOS builds are not notarized yet, so Gatekeeper warns on first open.
