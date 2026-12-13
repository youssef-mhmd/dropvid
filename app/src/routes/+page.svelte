<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import ChoicePicker from "$lib/ChoicePicker.svelte";
  import DownloadCard from "$lib/DownloadCard.svelte";
  import DragInspector from "$lib/DragInspector.svelte";
  import DropZone from "$lib/DropZone.svelte";
  import FirstRun from "$lib/FirstRun.svelte";
  import Icon from "$lib/Icon.svelte";
  import SettingsPanel from "$lib/SettingsPanel.svelte";
  import TitleBar from "$lib/TitleBar.svelte";
  import {
    BACKLOG_MAX,
    add,
    addWithBacklog,
    announcement,
    apply,
    newItem,
    newPending,
    fileName,
    remove,
    setChoice,
    type Item,
  } from "$lib/downloads";
  import {
    appInfo,
    cancelDownload,
    choiceOf,
    engineStatus,
    engineUpdate,
    getSettings,
    onDownloadEvent,
    onEngineEvent,
    openFile,
    openLogs,
    pickDownloadDir,
    showInFolder,
    startDownload,
    updateSettings,
    type AppInfo,
    type Choice,
    type DownloadEvent,
    type Settings,
    type SettingsView,
    type SupportedLink,
  } from "$lib/engine";
  import {
    footer,
    initialEngine,
    reduce,
    reportSummary,
  } from "$lib/engineStatus";

  let info = $state<AppInfo | null>(null);
  let engine = $state(initialEngine);
  /** "checking" until engine_status answers; "setup" while installing (EN-7). */
  let mode = $state<"checking" | "setup" | "ready">("checking");
  let setupError = $state<string | null>(null);
  let settings = $state<SettingsView | null>(null);
  let showSettings = $state(false);
  let checking = $state(false);
  let checkMessage = $state("");
  let items = $state<Item[]>([]);
  let backlog: DownloadEvent[] = [];
  /** Pending items (auto-start off) get negative ids. */
  let nextPendingId = -1;
  let errorText = $state<string | null>(null);
  let announce = $state("");
  const foot = $derived(footer(engine));
  const os = $derived(info?.os ?? null);
  const finished = $derived(
    items.filter((i) => i.state !== "active" && i.state !== "pending").length,
  );
  const folderName = $derived(
    settings?.effective_download_dir
      ? fileName(settings.effective_download_dir)
      : "Downloads",
  );
  const unlisten: (() => void)[] = [];

  function onDownload(e: DownloadEvent) {
    if (!items.some((i) => i.id === e.id)) {
      backlog = [...backlog, e].slice(-BACKLOG_MAX);
      return;
    }
    items = apply(items, e);
    if (e.type === "done" || e.type === "error" || e.type === "cancelled") {
      const item = items.find((i) => i.id === e.id);
      if (item) announce = announcement(item) ?? "";
    }
  }

  onMount(async () => {
    try {
      info = await appInfo();
    } catch {
      // Not running inside Tauri (e.g. plain `vite dev`): just show the drop zone.
      mode = "ready";
      return;
    }
    unlisten.push(await onEngineEvent((e) => (engine = reduce(engine, e))));
    unlisten.push(await onDownloadEvent(onDownload));
    settings = await getSettings();
    const status = await engineStatus();
    engine = { ...engine, status };
    if (status.ready) mode = "ready";
    else await install();
  });

  onDestroy(() => unlisten.forEach((u) => u()));

  /** First run: fetch yt-dlp and FFmpeg (EN-7). */
  async function install() {
    mode = "setup";
    setupError = null;
    try {
      await engineUpdate();
      const status = await engineStatus();
      engine = { ...engine, status, activity: null };
      if (status.ready) mode = "ready";
      else setupError = "Couldn't install the engine — check your connection";
    } catch (err) {
      engine = { ...engine, activity: null };
      setupError = String(err);
    }
  }

  async function save(next: Settings) {
    try {
      settings = await updateSettings(next);
    } catch (err) {
      errorText = String(err);
    }
  }

  async function pickDir() {
    if (!settings) return;
    try {
      const dir = await pickDownloadDir();
      if (dir) await save({ ...settings, download_dir: dir });
    } catch (err) {
      errorText = String(err);
    }
  }

  /** "Check now" in Settings (EN-8). */
  async function checkNow() {
    checking = true;
    checkMessage = "";
    try {
      checkMessage = reportSummary(await engineUpdate());
    } catch (err) {
      checkMessage = String(err);
    } finally {
      checking = false;
    }
  }

  function saveChoice(c: Choice) {
    if (!settings) return;
    void save({
      ...settings,
      quality: c.quality,
      container: c.container,
      audio_format: c.audioFormat,
    });
  }

  /** Queues a download; `choice` overrides the saved defaults. */
  async function start(url: string, choice?: Choice) {
    errorText = null;
    try {
      const started = await startDownload(url, choice);
      const next = addWithBacklog(
        items,
        newItem(started.id, started.url),
        backlog,
      );
      items = next.items;
      backlog = next.backlog;
      announce = "Download started";
    } catch (err) {
      errorText = String(err);
      announce = errorText;
    }
  }

  function onlink(link: SupportedLink) {
    if (settings && !settings.auto_start) {
      // DL-2: auto-start off — choose quality on the card first.
      items = add(
        items,
        newPending(nextPendingId--, link.url, choiceOf(settings)),
      );
      announce = "Link added. Choose quality, then Start.";
      return;
    }
    void start(link.url);
  }

  function clearFinished() {
    items = items.filter((i) => i.state === "active" || i.state === "pending");
  }

  function report(action: Promise<void>) {
    action.catch((err) => {
      errorText = String(err);
    });
  }
</script>

<div class="window">
  <TitleBar
    {os}
    settingsOpen={showSettings}
    showSettings={mode === "ready" && settings !== null}
    onsettings={() => (showSettings = !showSettings)}
  />

  <main class="app">
    {#if mode === "setup"}
      <FirstRun
        activity={engine.activity}
        error={setupError}
        onretry={install}
      />
    {:else if mode === "ready" && showSettings && settings}
      <SettingsPanel
        {settings}
        {engine}
        {checking}
        {checkMessage}
        onchange={save}
        onpickdir={pickDir}
        oncheck={checkNow}
        onopenlogs={() => report(openLogs())}
        onclose={() => (showSettings = false)}
      />
    {:else if mode === "ready"}
      <DropZone
        {onlink}
        compact={items.length > 0}
        pasteKey={os === "macos" ? "⌘V" : "Ctrl+V"}
      />

      {#if settings}
        <div class="toolbar">
          <span class="lead">Save as</span>
          <ChoicePicker
            value={choiceOf(settings)}
            onchange={saveChoice}
            compact
          />
          <span class="lead">in</span>
          <button
            class="chip"
            onclick={pickDir}
            title={settings.effective_download_dir ?? "Choose a folder"}
            aria-label="Download folder: {folderName}. Change"
          >
            <Icon name="folder" size={14} />
            <span class="chip-text">{folderName}</span>
          </button>
        </div>
      {/if}

      {#if errorText}
        <p class="error" role="alert">
          <Icon name="alert" size={14} />
          <span>{errorText}</span>
          <button
            class="error-close"
            aria-label="Dismiss"
            onclick={() => (errorText = null)}
          >
            <Icon name="x" size={12} />
          </button>
        </p>
      {/if}

      {#if items.length > 0}
        <section class="downloads" aria-labelledby="downloads-title">
          <div class="list-head">
            <h2 id="downloads-title">
              Downloads <span class="count">{items.length}</span>
            </h2>
            {#if finished > 0}
              <button class="ghost" onclick={clearFinished}>
                <Icon name="clear" size={14} /> Clear finished
              </button>
            {/if}
          </div>
          <ul class="list">
            {#each items as item (item.id)}
              <DownloadCard
                {item}
                oncancel={() => report(cancelDownload(item.id))}
                onopen={() => report(openFile(item.id))}
                onreveal={() => report(showInFolder(item.id))}
                ondismiss={() => (items = remove(items, item.id))}
                onretry={() => {
                  items = remove(items, item.id);
                  void start(item.url);
                }}
                onstart={() => {
                  items = remove(items, item.id);
                  void start(item.url, item.choice ?? undefined);
                }}
                onchoice={(c) => (items = setChoice(items, item.id, c))}
              />
            {/each}
          </ul>
        </section>
      {/if}
    {:else}
      <div class="loading" aria-busy="true"></div>
    {/if}
  </main>

  <footer class="statusbar">
    {#if foot.text}
      <span class="engine" data-tone={foot.tone}>
        <span class="dot" aria-hidden="true"></span>
        <span class="engine-text">{foot.text}</span>
      </span>
    {/if}
    <span class="version">{info ? `v${info.app}` : ""}</span>
  </footer>
</div>

<div class="sr-only" role="status" aria-live="polite">{announce}</div>

<DragInspector />

<style>
  /*
   * Design tokens. Semantic names over raw scales; every text/background pair
   * meets WCAG AA (4.5:1 for text) in both themes. The window theme from
   * Settings drives prefers-color-scheme.
   */
  :global(:root) {
    color-scheme: light dark;
    font-family:
      -apple-system, BlinkMacSystemFont, "Segoe UI Variable Text", "Segoe UI",
      system-ui, "Noto Sans", Helvetica, Arial, sans-serif;
    font-size: 100%;
    line-height: 1.45;
    -webkit-font-smoothing: antialiased;
    --font-mono:
      ui-monospace, "Cascadia Mono", SFMono-Regular, "SF Mono", Menlo, Consolas,
      "Liberation Mono", monospace;

    --bg: #f5f5f7;
    --surface: #ffffff;
    --surface-2: #f0f0f3;
    --border: rgb(0 0 0 / 0.09);
    --border-strong: rgb(0 0 0 / 0.16);
    --text-1: #1d1d1f;
    --text-2: #5c5c63;
    --accent: #0b6fd6;
    --accent-hover: #0a63c0;
    --accent-text: #0b65c4;
    --accent-soft: #e8f2fd;
    --accent-line: #8fc1f3;
    --on-accent: #ffffff;
    --success: #1f7a4f;
    --success-soft: #e7f5ed;
    --warning: #9a5b00;
    --warning-soft: #fdf3d8;
    --danger: #c22a2f;
    --danger-soft: #fdecec;
    /* Off switch track: 3:1 against --surface. */
    --switch-off: #8a8a91;
    --dash: rgb(0 0 0 / 0.24);
    --fill-hover: rgb(0 0 0 / 0.05);
    --fill-press: rgb(0 0 0 / 0.09);
    --focus: #0b6fd6;
    --shadow-sm: 0 1px 2px rgb(0 0 0 / 0.05);
    --shadow-md: 0 1px 2px rgb(0 0 0 / 0.04), 0 6px 16px -6px rgb(0 0 0 / 0.1);
    --radius-lg: 14px;
    --radius-md: 10px;
    --radius-sm: 7px;
    --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

    /* Radix scales, still used by the drag inspector. */
    --gray-1: #fcfcfc;
    --gray-2: #f9f9f9;
    --gray-3: #f0f0f0;
    --gray-4: #e8e8e8;
    --gray-6: #d9d9d9;
    --gray-11: #646464;
    --gray-12: #202020;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #161618;
      --surface: #1f1f22;
      --surface-2: #28282c;
      --border: rgb(255 255 255 / 0.08);
      --border-strong: rgb(255 255 255 / 0.15);
      --text-1: #f2f2f5;
      --text-2: #a3a3ab;
      --accent: #2a74c9;
      --accent-hover: #3380d6;
      --accent-text: #79b8ff;
      --accent-soft: rgb(121 184 255 / 0.13);
      --accent-line: rgb(121 184 255 / 0.45);
      --on-accent: #ffffff;
      --success: #4cc98a;
      --success-soft: rgb(76 201 138 / 0.13);
      --warning: #f0bd3e;
      --warning-soft: rgb(240 189 62 / 0.13);
      --danger: #ff8b88;
      --danger-soft: rgb(255 139 136 / 0.13);
      --switch-off: #6c6c74;
      --dash: rgb(255 255 255 / 0.22);
      --fill-hover: rgb(255 255 255 / 0.06);
      --fill-press: rgb(255 255 255 / 0.1);
      --focus: #79b8ff;
      --shadow-sm: 0 1px 2px rgb(0 0 0 / 0.3);
      --shadow-md: 0 1px 2px rgb(0 0 0 / 0.3), 0 8px 20px -8px rgb(0 0 0 / 0.5);
      --gray-1: #111111;
      --gray-2: #191919;
      --gray-3: #222222;
      --gray-4: #2a2a2a;
      --gray-6: #3a3a3a;
      --gray-11: #b4b4b4;
      --gray-12: #eeeeee;
    }
  }
  :global(html, body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: var(--bg);
    color: var(--text-1);
  }
  :global(button) {
    font: inherit;
    color: inherit;
  }
  /* Instant press feedback (apple-design §1). */
  :global(button:active:not(:disabled)) {
    transform: scale(0.97);
  }
  :global(:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  :global(*) {
    scrollbar-width: thin;
    scrollbar-color: var(--border-strong) transparent;
  }

  .window {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .app {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    gap: 12px;
    padding: 4px 16px 12px;
  }
  .loading {
    flex: 1;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: 0.8125rem;
    color: var(--text-2);
  }
  .lead {
    user-select: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 12rem;
    height: 28px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    cursor: default;
    transition: background-color 120ms;
  }
  .chip:hover {
    background: var(--surface-2);
  }
  .chip-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .error {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 8px 8px 8px 12px;
    border-radius: var(--radius-md);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 0.8125rem;
  }
  .error span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .error-close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 6px;
    background: none;
    color: inherit;
  }
  .error-close:hover {
    background: var(--fill-hover);
  }

  .downloads {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    gap: 8px;
  }
  .list-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 28px;
  }
  h2 {
    margin: 0;
    font-size: 0.8125rem;
    font-weight: 600;
    color: var(--text-1);
  }
  .count {
    margin-left: 4px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 0.75rem;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  .ghost {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-2);
    font-size: 0.8125rem;
    cursor: default;
  }
  .ghost:hover {
    background: var(--fill-hover);
    color: var(--text-1);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: 1;
    min-height: 0;
    margin: 0 -4px;
    padding: 0 4px 4px;
    overflow-y: auto;
    list-style: none;
  }

  .statusbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: none;
    height: 30px;
    padding: 0 16px;
    border-top: 1px solid var(--border);
    font-size: 0.75rem;
    color: var(--text-2);
    user-select: none;
  }
  .engine {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    flex: 1;
  }
  .engine-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
  }
  .engine[data-tone="busy"] .dot {
    background: var(--accent);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .engine[data-tone="warn"] .dot {
    background: var(--warning);
  }
  .engine[data-tone="warn"] {
    color: var(--warning);
  }
  .version {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    :global(button:active:not(:disabled)) {
      transform: none;
    }
    .engine[data-tone="busy"] .dot {
      animation: none;
    }
  }
</style>
