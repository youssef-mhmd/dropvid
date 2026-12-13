<script lang="ts">
  import "@fontsource-variable/geist";
  import "@fontsource-variable/geist-mono";
  import { onDestroy, onMount } from "svelte";
  import ChoicePicker from "$lib/ChoicePicker.svelte";
  import CollectionBrowser from "$lib/CollectionBrowser.svelte";
  import DownloadCard from "$lib/DownloadCard.svelte";
  import DragInspector from "$lib/DragInspector.svelte";
  import DropZone from "$lib/DropZone.svelte";
  import FirstRun from "$lib/FirstRun.svelte";
  import Icon from "$lib/Icon.svelte";
  import SettingsPanel from "$lib/SettingsPanel.svelte";
  import Sidebar from "$lib/Sidebar.svelte";
  import TitleBar from "$lib/TitleBar.svelte";
  import {
    BACKLOG_MAX,
    add,
    addWithBacklog,
    announcement,
    apply,
    counts,
    matches,
    newItem,
    newPending,
    fileName,
    remove,
    setChoice,
    type Filter,
    type Item,
  } from "$lib/downloads";
  import {
    appInfo,
    appUpdateCheck,
    appUpdateInstall,
    appUpdateStatus,
    cancelDownload,
    choiceOf,
    engineStatus,
    engineUpdate,
    getSettings,
    onDownloadEvent,
    onAppUpdate,
    onEngineEvent,
    openFile,
    openLogs,
    pickDownloadDir,
    showInFolder,
    startDownload,
    updateSettings,
    type AppInfo,
    type AppUpdateStatus,
    type Choice,
    type CollectionLink,
    type StartChoice,
    type DownloadEvent,
    type FolderKind,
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
  let view = $state<"downloads" | "settings" | "browse">("downloads");
  /** The playlist or channel being browsed (DL-9, DL-10). */
  let browsing = $state<{ link: CollectionLink; title: string | null } | null>(
    null,
  );
  let filter = $state<Filter>("all");
  let checking = $state(false);
  let checkMessage = $state("");
  /** DropVid's own update (EN-11). */
  let appUpdate = $state<AppUpdateStatus | null>(null);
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
  const tally = $derived(counts(items));
  const visible = $derived(items.filter((i) => matches(i, filter)));
  const ready = $derived(mode === "ready" && settings !== null);
  const summary = $derived.by(() => {
    if (items.length === 0) return "Nothing downloaded yet";
    const parts = [`${tally.all} ${tally.all === 1 ? "video" : "videos"}`];
    if (tally.active > 0) parts.push(`${tally.active} in progress`);
    if (tally.failed > 0) parts.push(`${tally.failed} failed`);
    return parts.join(" · ");
  });
  /** New downloads of the saved quality go to this folder. */
  const folderKind = $derived<FolderKind>(
    settings?.quality === "audio" ? "audio" : "video",
  );
  const folderPath = $derived(
    folderKind === "audio"
      ? (settings?.effective_audio_dir ?? null)
      : (settings?.effective_download_dir ?? null),
  );
  const folderName = $derived(folderPath ? fileName(folderPath) : "Downloads");
  /** Links already in the list, marked in the playlist/channel browser. */
  const added = $derived(new Set(items.map((i) => i.url)));
  const unlisten: (() => void)[] = [];

  const TITLES: Record<Filter, string> = {
    all: "Downloads",
    active: "In progress",
    done: "Completed",
    failed: "Failed",
  };
  const EMPTY: Record<Filter, string> = {
    all: "",
    active: "Nothing is downloading right now.",
    done: "No finished downloads yet.",
    failed: "No failed downloads.",
  };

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
    unlisten.push(await onAppUpdate((s) => (appUpdate = s)));
    appUpdate = await appUpdateStatus();
    settings = await getSettings();
    const status = await engineStatus();
    engine = { ...engine, status };
    if (status.ready) mode = "ready";
    else await install();
  });

  onDestroy(() => unlisten.forEach((u) => u()));

  /** First run: fetch yt-dlp, FFmpeg and Deno (EN-7). */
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

  async function pickDir(kind: FolderKind) {
    if (!settings) return;
    try {
      const dir = await pickDownloadDir(kind);
      if (!dir) return;
      await save(
        kind === "audio"
          ? { ...settings, audio_dir: dir }
          : { ...settings, download_dir: dir },
      );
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

  /** "Check for updates" in Settings. */
  async function checkApp() {
    try {
      appUpdate = await appUpdateCheck();
    } catch (err) {
      errorText = String(err);
    }
  }

  /** Installs the downloaded update; DropVid restarts. */
  async function installApp() {
    try {
      await appUpdateInstall();
    } catch (err) {
      errorText = String(err);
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

  /**
   * Queues a download; `choice` overrides the saved defaults. Resolves to
   * whether it was queued.
   */
  async function start(
    url: string,
    choice?: StartChoice,
    quiet = false,
  ): Promise<boolean> {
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
      if (!quiet) announce = "Download started";
      return true;
    } catch (err) {
      errorText = String(err);
      announce = errorText;
      return false;
    }
  }

  /** Videos picked in a playlist or channel, queued in list order. */
  async function startMany(urls: string[], choice: StartChoice) {
    let ok = 0;
    for (const url of urls) if (await start(url, choice, true)) ok++;
    if (filter === "done" || filter === "failed") filter = "all";
    announce = `Added ${ok} ${ok === 1 ? "video" : "videos"} to Downloads`;
    return ok;
  }

  function oncollection(link: CollectionLink) {
    browsing = { link, title: null };
    view = "browse";
  }

  function onlink(link: SupportedLink) {
    // Keep the new item in view.
    if (filter === "done" || filter === "failed") filter = "all";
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

<div class="window" data-os={os}>
  <TitleBar {os} />

  <div class="body">
    {#if ready}
      <Sidebar
        page={view === "downloads" ? filter : view}
        counts={tally}
        {foot}
        version={info?.app ?? null}
        browse={browsing
          ? { kind: browsing.link.kind, title: browsing.title }
          : null}
        onfilter={(f) => {
          filter = f;
          view = "downloads";
        }}
        onsettings={() => (view = "settings")}
        onbrowse={() => (view = "browse")}
        update={appUpdate?.state === "ready"
          ? { version: appUpdate.version, active: tally.active }
          : null}
        oninstall={installApp}
      />
    {/if}

    <main class="content" data-framed={ready || null}>
      {#if mode === "setup"}
        <div class="setup-page">
          <FirstRun
            activity={engine.activity}
            error={setupError}
            onretry={install}
          />
        </div>
      {:else if mode === "ready" && view === "settings" && settings}
        <SettingsPanel
          {settings}
          {engine}
          {checking}
          {checkMessage}
          onchange={save}
          onpickdir={pickDir}
          oncheck={checkNow}
          onopenlogs={() => report(openLogs())}
          {appUpdate}
          onappcheck={checkApp}
          onappinstall={installApp}
          onclose={() => (view = "downloads")}
        />
      {:else if mode === "ready" && view === "downloads"}
        <div class="page" class:hero={items.length === 0}>
          <header class="page-head">
            <div class="heading">
              <h1>{TITLES[filter]}</h1>
              <p class="sub">{summary}</p>
            </div>
            {#if settings}
              <div class="defaults" role="group" aria-label="New downloads">
                <span class="lead">Save as</span>
                <ChoicePicker
                  value={choiceOf(settings)}
                  onchange={saveChoice}
                />
                <span class="lead">to</span>
                <button
                  class="chip"
                  onclick={() => pickDir(folderKind)}
                  title={folderPath ?? "Choose a folder"}
                  aria-label="{folderKind === 'audio'
                    ? 'Audio'
                    : 'Video'} folder: {folderName}. Change"
                >
                  <Icon name="folder" size={16} />
                  <span class="chip-text">{folderName}</span>
                </button>
              </div>
            {/if}
          </header>

          <DropZone
            {onlink}
            {oncollection}
            compact={items.length > 0}
            pasteKey={os === "macos" ? "⌘V" : "Ctrl+V"}
          />

          {#if errorText}
            <p class="error" role="alert">
              <Icon name="alert" size={16} />
              <span>{errorText}</span>
              <button
                class="error-close"
                aria-label="Dismiss"
                onclick={() => (errorText = null)}
              >
                <Icon name="x" size={14} />
              </button>
            </p>
          {/if}

          {#if items.length > 0}
            <section class="list-wrap" aria-label={TITLES[filter]}>
              {#if finished > 0}
                <div class="list-head">
                  <button class="ghost" onclick={clearFinished}>
                    <Icon name="clear" size={16} /> Clear finished
                  </button>
                </div>
              {/if}
              {#if visible.length > 0}
                <ul class="list">
                  {#each visible as item (item.id)}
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
              {:else}
                <p class="empty">{EMPTY[filter]}</p>
              {/if}
            </section>
          {/if}
        </div>
      {:else if mode !== "ready"}
        <div class="loading" aria-busy="true"></div>
      {/if}

      <!-- Kept alive while browsing, so pages and picks survive a look at Downloads. -->
      {#if mode === "ready" && browsing && settings}
        <div class="browse-host" class:shown={view === "browse"}>
          {#key browsing.link.url}
            <CollectionBrowser
              link={browsing.link}
              defaults={choiceOf(settings)}
              {added}
              ondownload={startMany}
              oninfo={(i) => {
                if (browsing) browsing = { ...browsing, title: i.title };
              }}
              onclose={() => {
                browsing = null;
                view = "downloads";
              }}
            />
          {/key}
        </div>
      {/if}
    </main>
  </div>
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
    /* Geist (OFL, bundled: no font requests at runtime), then the system font. */
    font-family:
      "Geist Variable",
      -apple-system,
      BlinkMacSystemFont,
      "Segoe UI Variable Text",
      "Segoe UI",
      system-ui,
      sans-serif;
    font-size: 100%;
    line-height: 1.45;
    font-optical-sizing: auto;
    -webkit-font-smoothing: antialiased;
    --font-mono:
      "Geist Mono Variable", ui-monospace, "Cascadia Mono", SFMono-Regular,
      Menlo, Consolas, monospace;

    /* Window chrome (title bar, sidebar), page, and cards on the page. */
    --chrome: #ebecef;
    --bg: #f7f7f9;
    --surface: #ffffff;
    --surface-2: #f0f0f3;
    --border: rgb(0 0 0 / 0.09);
    --border-strong: rgb(0 0 0 / 0.16);
    --text-1: #1d1d1f;
    --text-2: #5c5c63;
    /*
     * Brand: tangerine (brand/README.md). It is also the call-to-action colour:
     * primary buttons, selection, drag states, progress. Ink text on it
     * (6.7:1); text-size orange uses --accent-text (5.4:1 on white).
     */
    --brand: #ff7a1a;
    --accent: #ff7a1a;
    --accent-hover: #f26b0d;
    --accent-text: #b4480b;
    --accent-soft: #fff1e6;
    --accent-line: #ffb98a;
    --on-accent: #17171a;
    --success: #1f7a4f;
    --success-soft: #e7f5ed;
    --warning: #8a6300;
    --warning-soft: #fdf3d8;
    --danger: #c22a2f;
    --danger-soft: #fdecec;
    /* Off switch track: 3:1 against --surface. */
    --switch-off: #8a8a91;
    --dash: rgb(0 0 0 / 0.24);
    --fill-hover: rgb(0 0 0 / 0.05);
    --fill-press: rgb(0 0 0 / 0.09);
    --focus: #b4480b;
    --shadow-sm: 0 1px 2px rgb(0 0 0 / 0.05);
    --shadow-md: 0 1px 2px rgb(0 0 0 / 0.04), 0 6px 16px -6px rgb(0 0 0 / 0.1);
    --radius-lg: 14px;
    --radius-md: 10px;
    --radius-sm: 7px;
    --ease-out: cubic-bezier(0.23, 1, 0.32, 1);
    /* One centred column for every page; grows with the window up to a max. */
    --page-max: 1080px;
    --page-pad-x: clamp(24px, 3vw, 48px);
    --page-pad-y: clamp(20px, 3.2vh, 36px);
    accent-color: var(--accent);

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
      --chrome: #141416;
      --bg: #1b1b1e;
      --surface: #232327;
      --surface-2: #2c2c31;
      --border: rgb(255 255 255 / 0.08);
      --border-strong: rgb(255 255 255 / 0.15);
      --text-1: #f2f2f5;
      --text-2: #a3a3ab;
      --brand: #ff8a33;
      --accent: #ff8a33;
      --accent-hover: #ff9b4d;
      --accent-text: #ffa366;
      --accent-soft: rgb(255 138 51 / 0.14);
      --accent-line: rgb(255 138 51 / 0.5);
      --on-accent: #17171a;
      --success: #4cc98a;
      --success-soft: rgb(76 201 138 / 0.13);
      --warning: #ebcb52;
      --warning-soft: rgb(235 203 82 / 0.13);
      --danger: #ff8b88;
      --danger-soft: rgb(255 139 136 / 0.13);
      --switch-off: #6c6c74;
      --dash: rgb(255 255 255 / 0.22);
      --fill-hover: rgb(255 255 255 / 0.06);
      --fill-press: rgb(255 255 255 / 0.1);
      --focus: #ffa366;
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
    background: var(--chrome);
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
  :global(::selection) {
    background: color-mix(in srgb, var(--accent) 32%, transparent);
  }
  :global(*) {
    scrollbar-width: thin;
    scrollbar-color: var(--border-strong) transparent;
  }

  .window {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--chrome);
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .window[data-os="linux"] .body {
    padding-top: 8px;
  }
  /* The page sits on its own layer, inset from the window chrome. */
  .content {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    background: var(--bg);
  }
  .content[data-framed] {
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
    border-top-left-radius: 12px;
  }
  .loading {
    flex: 1;
  }
  .browse-host {
    display: none;
    flex: 1;
    min-height: 0;
  }
  .browse-host.shown {
    display: flex;
  }
  .setup-page {
    display: flex;
    flex: 1;
    padding: 8px 24px 24px;
  }

  /*
   * Full-width page; its parts sit in a centred column (--page-max). The list
   * pads instead of margins so its scrollbar stays at the window edge.
   */
  .page {
    --gutter: max(var(--page-pad-x), calc((100% - var(--page-max)) / 2));
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    gap: 16px;
    padding-top: var(--page-pad-y);
  }
  .page > :global(:not(.list-wrap)) {
    margin-inline: var(--gutter);
  }
  .page.hero {
    padding-bottom: var(--page-pad-y);
  }
  .page-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 24px;
  }
  .heading {
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: 1.625rem;
    font-weight: 650;
    line-height: 1.2;
    letter-spacing: -0.02em;
  }
  .sub {
    margin: 4px 0 0;
    font-size: 0.875rem;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .ghost {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-2);
    font-size: 0.875rem;
    cursor: default;
  }
  .ghost:hover {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  /* Save-as defaults for new links, top right of the page. */
  .defaults {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 0.875rem;
    color: var(--text-2);
  }
  .lead {
    user-select: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 14rem;
    height: 30px;
    padding: 0 12px 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 999px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    font-weight: 500;
    cursor: default;
    transition:
      background-color 120ms,
      border-color 120ms;
  }
  .chip :global(.icon) {
    color: var(--accent-text);
  }
  .chip:hover {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .chip-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .error {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    padding: 10px 10px 10px 14px;
    border-radius: var(--radius-md);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 0.875rem;
  }
  .error span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .error-close {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: none;
    color: inherit;
  }
  .error-close:hover {
    background: var(--fill-hover);
  }

  /* Scrolls edge to edge; rows switch layout by this width (DownloadCard). */
  .list-wrap {
    container: list / inline-size;
    flex: 1;
    min-height: 0;
    padding: 0 var(--gutter) var(--page-pad-y);
    overflow-y: auto;
  }
  .list-head {
    display: flex;
    justify-content: flex-end;
    margin: -8px 0 6px;
  }
  .list {
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
  }
  .list > :global(li + li) {
    border-top: 1px solid var(--border);
  }
  .empty {
    margin: 0;
    padding: 48px 16px;
    border: 1px dashed var(--dash);
    border-radius: var(--radius-lg);
    color: var(--text-2);
    font-size: 0.875rem;
    text-align: center;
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
  }
</style>
