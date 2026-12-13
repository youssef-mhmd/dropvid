<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import ChoicePicker from "$lib/ChoicePicker.svelte";
  import DownloadCard from "$lib/DownloadCard.svelte";
  import DragInspector from "$lib/DragInspector.svelte";
  import DropZone from "$lib/DropZone.svelte";
  import FirstRun from "$lib/FirstRun.svelte";
  import Icon from "$lib/Icon.svelte";
  import SettingsPanel from "$lib/SettingsPanel.svelte";
  import {
    BACKLOG_MAX,
    add,
    addWithBacklog,
    announcement,
    apply,
    newItem,
    newPending,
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

  function report(action: Promise<void>) {
    action.catch((err) => {
      errorText = String(err);
    });
  }
</script>

<main class="app">
  {#if mode === "setup"}
    <FirstRun activity={engine.activity} error={setupError} onretry={install} />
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
    <DropZone {onlink} compact={items.length > 0} />

    {#if settings}
      <div class="toolbar">
        <ChoicePicker value={choiceOf(settings)} onchange={saveChoice} />
      </div>
    {/if}
    {#if errorText}
      <p class="error" role="alert">{errorText}</p>
    {/if}

    {#if items.length > 0}
      <ul class="list" aria-label="Downloads">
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
    {/if}
  {:else}
    <div class="loading" aria-busy="true"></div>
  {/if}

  <footer class="status">
    <span>DropVid{info ? ` ${info.app}` : ""}</span>
    {#if foot.text}
      <span class="engine" data-tone={foot.tone}>{foot.text}</span>
    {/if}
    {#if settings && mode === "ready"}
      <button
        class="gear"
        aria-label="Settings"
        title="Settings"
        aria-pressed={showSettings}
        onclick={() => (showSettings = !showSettings)}
      >
        <Icon name="gear" size={14} />
      </button>
    {/if}
  </footer>
</main>

<div class="sr-only" role="status" aria-live="polite">{announce}</div>

<DragInspector />

<style>
  /* Radix Colors scales (MIT): gray, blue, green, amber, red. */
  :global(:root) {
    color-scheme: light dark;
    font-family:
      -apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica,
      Arial, sans-serif;
    --font-mono:
      ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas,
      "Liberation Mono", monospace;
    --gray-1: #fcfcfc;
    --gray-2: #f9f9f9;
    --gray-3: #f0f0f0;
    --gray-4: #e8e8e8;
    --gray-5: #e0e0e0;
    --gray-6: #d9d9d9;
    --gray-7: #cecece;
    --gray-8: #bbbbbb;
    --gray-10: #838383;
    --gray-11: #646464;
    --gray-12: #202020;
    --blue-2: #f4faff;
    --blue-3: #e6f4fe;
    --blue-6: #acd8fc;
    --blue-7: #8ec8f6;
    --blue-8: #5eb1ef;
    --blue-11: #0d74ce;
    --green-3: #e6f6eb;
    --green-6: #adddc0;
    --green-7: #8eceaa;
    --green-11: #218358;
    --amber-3: #fff7c2;
    --amber-6: #f3d673;
    --amber-7: #e9c162;
    --amber-11: #ab6400;
    --red-3: #feebec;
    --red-6: #fdbdbe;
    --red-7: #f4a9aa;
    --red-11: #ce2c31;
    --glow: rgb(94 177 239 / 0.35);
    --bg: #fcfcfc;
    --border: var(--gray-6);
  }
  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --gray-1: #111111;
      --gray-2: #191919;
      --gray-3: #222222;
      --gray-4: #2a2a2a;
      --gray-5: #313131;
      --gray-6: #3a3a3a;
      --gray-7: #484848;
      --gray-8: #606060;
      --gray-10: #7b7b7b;
      --gray-11: #b4b4b4;
      --gray-12: #eeeeee;
      --blue-2: #111927;
      --blue-3: #0d2847;
      --blue-6: #104d87;
      --blue-7: #205d9e;
      --blue-8: #2870bd;
      --blue-11: #70b8ff;
      --green-3: #132d21;
      --green-6: #20573e;
      --green-7: #28684a;
      --green-11: #3dd68c;
      --amber-3: #302008;
      --amber-6: #5c3d05;
      --amber-7: #714f19;
      --amber-11: #ffca16;
      --red-3: #3b1219;
      --red-6: #6f2328;
      --red-7: #8c333a;
      --red-11: #ff9592;
      --glow: rgb(40 112 189 / 0.35);
      --bg: #111111;
    }
  }
  :global(html, body) {
    margin: 0;
    height: 100%;
    background: var(--bg);
    color: var(--gray-12);
  }
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    box-sizing: border-box;
    padding: 16px;
    gap: 12px;
  }
  .loading {
    flex: 1;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 0.75rem;
    color: var(--gray-11);
  }
  .error {
    margin: 0;
    font-size: 0.75rem;
    color: var(--red-11);
    overflow-wrap: anywhere;
  }
  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 12px;
    font-family: var(--font-mono);
    font-size: 0.65rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--gray-11);
  }
  .status > :first-child {
    margin-right: auto;
  }
  .gear {
    display: inline-flex;
    padding: 2px;
    border: none;
    border-radius: 4px;
    background: none;
    color: var(--gray-11);
    cursor: pointer;
  }
  .gear[aria-pressed="true"] {
    color: var(--blue-11);
  }
  .gear:focus-visible {
    outline: 2px solid var(--blue-8);
  }
  .engine {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .engine[data-tone="warn"] {
    color: var(--amber-11);
  }
  .engine[data-tone="busy"] {
    color: var(--blue-11);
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
</style>
