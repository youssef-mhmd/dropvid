# Spike: HTML5 drag & drop in the Tauri webview (R3)

**Question.** With `dragDropEnabled: false` in `tauri.conf.json`, do HTML5 drag events reach the
webview on each OS? What does `dataTransfer.types` show for each drag source? UI-2 classifies
drags from these types alone.

**How to record a row.** Run the app (`cd app && npm run tauri dev`) and press **Ctrl+Shift+D**
to open the drag inspector. Drag the source over the window and drop it, then use **Copy report**.
The report lists every event's `types`. For the drop it also lists each type's data (first
300 characters) and the `files` count. Paste the key facts into the table and the full report
under "Raw reports".

## Linux — WebKitGTK (verified in v0.3)

The tests used a real X11 drag from a GTK drag source into the debug build under Xvfb.

| Source | Types during `dragover` | On `drop` | Class → result |
|---|---|---|---|
| Link (uri-list + text + html) | `text/plain`, `text/html`, `text/uri-list` | uri-list = URL | `link-likely` → "YouTube video" |
| Plain text containing a link | `text/plain` | text | `text-maybe-link` → "YouTube video" |
| File from a file manager | `text/uri-list`, `text/html` | uri-list = `""`, html = junk, `files` = 0 | `link-likely` → "Files aren't supported" |

Findings, all handled in `app/src/lib/drag/` and `DropZone.svelte`:

1. Events reach the webview with `dragDropEnabled: false`. ✅
2. **A file looks like a link during hover.** WebKitGTK hides file paths, so a file drag
   advertises only `text/uri-list` (no `Files`). The hover state therefore says
   "Drop to download". On drop, `getData` returns `""` and `files` is empty. `readPayload`
   treats an advertised but empty uri-list as files, so the user still gets the file warning.
3. **`dragleave` fires with `relatedTarget === null` on moves inside the window.** Only the
   enter/leave depth counter decides when a drag has left. The 1 s stale timer (`STALE_MS`)
   covers drags that end without a `dragleave`.
4. WebKitGTK adds `text/html` to every link drag.
5. With Ctrl held, `KeyboardEvent.key` is a control character. Shortcuts use `e.code`.

## Windows — WebView2 (in progress)

Confirms that HTML5 drag events reach the webview with `dragDropEnabled: false` on Windows. Still to check: link drop, text drag and file drag, plus Edge and Firefox.


| Source browser | Link types | Text-selection types | File types | Notes |
|---|---|---|---|---|
| Chrome | ✅ "Drop to download" shows while hovering (reported by maintainer; types not recorded) | not checked | not checked | Link drop → "YouTube video" not checked yet |
| Edge | | | | |
| Firefox | | | | |

## macOS — WKWebView (to do)

| Source browser | Link types | Text-selection types | File types | Notes |
|---|---|---|---|---|
| Safari | | | | |
| Chrome | | | | |
| Firefox | | | | |

## Raw reports

<!-- Paste "Copy report" output here, one block per OS/browser. -->
