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

## Windows — WebView2 (verified in v0.3 with Chrome; Edge and Firefox not checked)

Real drags on Windows 11 into the dev build (WebView2 runtime 159), recorded with the drag
inspector. Paste (Ctrl+V) of a YouTube URL also works (UI-6); it isn't a drag event, so the
inspector doesn't log it.

| Source browser | Link types | Text-selection types | File types | Notes |
|---|---|---|---|---|
| Chrome | ✅ `text/plain`, `text/uri-list`, `Files` → `link-likely`, "Drop to download". Drop: uri-list = full URL, text/plain = URL without scheme, `files` = 1 | `text/plain`, `text/uri-list` → `link-likely`, "Drop to download". Drop: both = full URL, `files` = 0 (see finding 5) | `Files` only → `file`, "Files aren't supported — drop a link". No `drop` event on release (see finding 4) | Chrome attaches a `.url` shortcut file to link drags, see finding 2 |
| Edge | not checked | not checked | — | Chromium-based; expected to match Chrome |
| Firefox | not checked | not checked | — | |

Findings (WebView2 runtime 159, Windows 11):

1. Events reach the webview with `dragDropEnabled: false`. ✅
2. **A Chrome link drag also carries `Files`.** Chrome attaches an internet-shortcut (`.url`)
   file to link drags, so `types` includes `Files` and the drop has `files` = 1. `classifyDrag`
   checks link types before `Files`, so the drag is still `link-likely`, and `readPayload` reads
   `text/uri-list` first, so the URL wins over the file.
3. Chrome's `text/plain` for a link is the display text without the scheme
   (`youtube.com/watch?v=…`). The full URL is in `text/uri-list`.
4. **A file from Explorer advertises only `Files`**, unlike WebKitGTK, so it's classified as
   `file` while hovering and the warning shows before release. Because the drop zone sets
   `dropEffect = "none"` for files, Windows shows the no-drop cursor and releasing fires only
   `dragleave`, not `drop`: the hover warning is the feedback, then the zone resets.
5. **A dragged text selection that is a URL arrives with `text/uri-list` added**, so it's
   classified `link-likely` ("Drop to download") rather than `text-maybe-link`. The
   `text-maybe-link` state therefore mostly shows for text that isn't a bare URL.

## macOS — WKWebView (not tested: no Mac available for v0.3)

| Source browser | Link types | Text-selection types | File types | Notes |
|---|---|---|---|---|
| Safari | | | | |
| Chrome | | | | |
| Firefox | | | | |

## Raw reports

<!-- Paste "Copy report" output here, one block per OS/browser. -->

### Windows 11, WebView2 159: link dragged from Chrome

```
userAgent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0
platform: Win32
{"event":"dragenter","types":["text/plain","text/uri-list","Files"]}
{"event":"dragover","types":["text/plain","text/uri-list","Files"]}
{"event":"dragenter","types":["text/plain","text/uri-list","Files"]}
{"event":"dragleave","types":["text/plain","text/uri-list","Files"]}
{"event":"drop","types":["text/plain","text/uri-list","Files"],"data":{"text/plain":"youtube.com/watch?v=_2xQog4EBzg","text/uri-list":"https://www.youtube.com/watch?v=_2xQog4EBzg","Files":""},"files":1}
```

### Windows 11, WebView2 159: file dragged from Explorer (released over the window)

```
userAgent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0
platform: Win32
{"event":"dragenter","types":["Files"]}
{"event":"dragover","types":["Files"]}
{"event":"dragenter","types":["Files"]}
{"event":"dragleave","types":["Files"]}
{"event":"dragenter","types":["Files"]}
{"event":"dragleave","types":["Files"]}
{"event":"dragenter","types":["Files"]}
{"event":"dragleave","types":["Files"]}
{"event":"dragleave","types":["Files"]}
```

### Windows 11, WebView2 159: selected URL text dragged

```
userAgent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0
platform: Win32
{"event":"dragenter","types":["text/plain","text/uri-list"]}
{"event":"dragenter","types":["text/plain","text/uri-list"]}
{"event":"dragleave","types":["text/plain","text/uri-list"]}
{"event":"dragenter","types":["text/plain","text/uri-list"]}
{"event":"dragleave","types":["text/plain","text/uri-list"]}
{"event":"drop","types":["text/plain","text/uri-list"],"data":{"text/plain":"https://www.youtube.com/watch?v=_2xQog4EBzg","text/uri-list":"https://www.youtube.com/watch?v=_2xQog4EBzg"},"files":0}
```
