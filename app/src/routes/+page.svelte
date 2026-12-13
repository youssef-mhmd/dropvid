<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import DownloadCard from "$lib/DownloadCard.svelte";
  import DragInspector from "$lib/DragInspector.svelte";
  import DropZone from "$lib/DropZone.svelte";
  import FirstRun from "$lib/FirstRun.svelte";
  import {
    BACKLOG_MAX,
    addWithBacklog,
    announcement,
    apply,
    newItem,
    remove,
    type Item,
  } from "$lib/downloads";
  import {
    appInfo,
    cancelDownload,
    engineStatus,
    engineUpdate,
    onDownloadEvent,
    onEngineEvent,
    openFile,
    showInFolder,
    startDownload,
    type AppInfo,
    type DownloadEvent,
    type Choice,
    type SupportedLink,
  } from "$lib/engine";
  import { footer, initialEngine, reduce } from "$lib/engineStatus";
  import { QUALITIES, formatsFor, loadChoice, saveChoice } from "$lib/choice";

  let info = $state<AppInfo | null>(null);
  let engine = $state(initialEngine);
  /** "checking" until engine_status answers; "setup" while installing (EN-7). */
  let mode = $state<"checking" | "setup" | "ready">("checking");
  let setupError = $state<string | null>(null);
  let items = $state<Item[]>([]);
  let backlog: DownloadEvent[] = [];
  let startError = $state<string | null>(null);
  let announce = $state("");
  let choice = $state<Choice>(loadChoice());
  const formats = $derived(formatsFor(choice.quality));
  const foot = $derived(footer(engine));
  const unlisten: (() => void)[] = [];

  $effect(() => {
    saveChoice(choice);
  });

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

  async function start(url: string) {
    startError = null;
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
      startError = String(err);
      announce = startError;
    }
  }

  function onlink(link: SupportedLink) {
    void start(link.url);
  }

  function report(action: Promise<void>) {
    action.catch((err) => {
      startError = String(err);
    });
  }
</script>

<main class="app">
  {#if mode === "setup"}
    <FirstRun activity={engine.activity} error={setupError} onretry={install} />
  {:else if mode === "ready"}
    <DropZone {onlink} compact={items.length > 0} />

    <div class="toolbar">
      <label>
        Quality
        <select bind:value={choice.quality}>
          {#each QUALITIES as q (q.value)}
            <option value={q.value}>{q.label}</option>
          {/each}
        </select>
      </label>
      <label>
        Format
        {#if choice.quality === "audio"}
          <select bind:value={choice.audioFormat}>
            {#each formats as f (f.value)}
              <option value={f.value}>{f.label}</option>
            {/each}
          </select>
        {:else}
          <select bind:value={choice.container}>
            {#each formats as f (f.value)}
              <option value={f.value}>{f.label}</option>
            {/each}
          </select>
        {/if}
      </label>
      {#if startError}
        <p class="error" role="alert">{startError}</p>
      {/if}
    </div>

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
  .toolbar label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  select {
    padding: 2px 4px;
    border: 1px solid var(--gray-6);
    border-radius: 6px;
    background: var(--gray-1);
    color: var(--gray-12);
    font: inherit;
  }
  .error {
    margin: 0;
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
    justify-content: space-between;
    gap: 12px;
    font-family: var(--font-mono);
    font-size: 0.65rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--gray-11);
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
