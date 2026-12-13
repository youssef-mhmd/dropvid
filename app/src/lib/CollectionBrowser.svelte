<!--
  Browse a playlist or channel and pick videos to download (PRD DL-9, DL-10).
  Pages load as you scroll. Click a video to pick it, Shift-click to pick a
  range; picked videos show a tangerine ring *and* a check (not colour alone).
  The bar at the bottom queues them in list order with one quality and format.
-->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import ChoicePicker from "./ChoicePicker.svelte";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  import {
    PAGE_SIZE,
    TABS,
    addPage,
    allState,
    downloadLabel,
    emptyListing,
    formatViews,
    inOrder,
    pickable,
    selectAll,
    selectRange,
    subtitle,
    toggle,
    type Listing,
  } from "./collection";
  import { formatDuration } from "./downloads";
  import {
    listCollection,
    type ChannelTab,
    type Choice,
    type CollectionInfo,
    type CollectionLink,
    type StartChoice,
  } from "./engine";

  let {
    link,
    defaults,
    added,
    ondownload,
    oninfo,
    onclose,
  }: {
    link: CollectionLink;
    /** Quality and format to start from (the saved defaults). */
    defaults: Choice;
    /** Links already in the download list. */
    added: ReadonlySet<string>;
    /** Queues `urls` in order; resolves to how many were added. */
    ondownload: (urls: string[], choice: StartChoice) => Promise<number>;
    oninfo?: (info: CollectionInfo) => void;
    onclose: () => void;
  } = $props();

  const isChannel = $derived(link.kind === "channel");
  let tab = $state<ChannelTab>(untrack(() => link.tab ?? "videos"));
  let listing = $state<Listing>(emptyListing);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let selected = $state<Set<string>>(new Set());
  let choice = $state<Choice>(untrack(() => ({ ...defaults })));
  let intoFolder = $state(true);
  let sending = $state(false);
  let note = $state("");
  let scroller: HTMLElement | undefined = $state();
  let sentinel: HTMLElement | undefined = $state();
  /** Shift-click ranges start here. */
  let anchor: string | null = null;
  /** Bumped on tab change so late pages of the old tab are dropped. */
  let generation = 0;

  const info = $derived(listing.info);
  const entries = $derived(listing.entries);
  const title = $derived(info?.title ?? (isChannel ? "Channel" : "Playlist"));
  const all = $derived(allState(selected, entries, added));
  const picked = $derived(selected.size);
  const shorts = $derived(isChannel && tab === "shorts");
  const done = $derived(!listing.hasMore && !loading && !error);

  async function load() {
    if (loading || !listing.hasMore) return;
    const gen = generation;
    loading = true;
    error = null;
    try {
      const page = await listCollection(link.url, {
        tab: isChannel ? tab : null,
        start: listing.next,
        count: PAGE_SIZE,
      });
      if (gen !== generation) return;
      listing = addPage(listing, page);
      oninfo?.(page.info);
    } catch (err) {
      if (gen !== generation) return;
      error = err instanceof Error ? err.message : String(err);
    } finally {
      if (gen === generation) loading = false;
    }
    // A short page can leave the end of the list on screen: keep going.
    requestAnimationFrame(() => {
      if (gen === generation && !error && nearEnd()) void load();
    });
  }

  function nearEnd(): boolean {
    if (!scroller || !sentinel || scroller.offsetParent === null) return false;
    const view = scroller.getBoundingClientRect();
    return sentinel.getBoundingClientRect().top < view.bottom + 800;
  }

  function switchTab(next: ChannelTab) {
    if (next === tab) return;
    tab = next;
    generation++;
    listing = emptyListing;
    selected = new Set();
    anchor = null;
    loading = false;
    error = null;
    scroller?.scrollTo({ top: 0 });
    void load();
  }

  onMount(() => {
    void load();
  });

  $effect(() => {
    if (!scroller || !sentinel) return;
    const io = new IntersectionObserver(
      (seen) => {
        if (seen.some((s) => s.isIntersecting) && !error) void load();
      },
      { root: scroller, rootMargin: "0px 0px 800px 0px" },
    );
    io.observe(sentinel);
    return () => io.disconnect();
  });

  function pick(e: MouseEvent, url: string) {
    if (e.shiftKey && anchor && anchor !== url) {
      selected = selectRange(
        selected,
        entries,
        anchor,
        url,
        selected.has(anchor),
      );
    } else {
      selected = toggle(selected, url);
    }
    anchor = url;
  }

  function toggleAll() {
    selected = all === "all" ? new Set() : selectAll(entries, added);
    anchor = null;
  }

  async function download() {
    if (picked === 0 || sending) return;
    sending = true;
    const urls = inOrder(selected, entries);
    const n = await ondownload(urls, {
      ...choice,
      subfolder: intoFolder ? (info?.title ?? null) : null,
    });
    sending = false;
    selected = new Set();
    anchor = null;
    note =
      n === urls.length
        ? `Added ${n} ${n === 1 ? "video" : "videos"} to Downloads`
        : `Added ${n} of ${urls.length} videos — see Downloads for details`;
  }

  function meta(url: string, views: number | null, channel: string | null) {
    const parts = [formatViews(views)];
    if (!isChannel && channel) parts.push(channel);
    if (added.has(url)) parts.unshift("In Downloads");
    return parts.filter(Boolean).join(" · ");
  }
</script>

<div class="browse">
  <header class="head">
    <div class="hero">
      <div class="cover" data-kind={link.kind}>
        {#if info?.thumbnail}
          <img src={info.thumbnail} alt="" referrerpolicy="no-referrer" />
        {:else}
          <Icon name={isChannel ? "channel" : "playlist"} size={28} />
        {/if}
      </div>
      <div class="heading">
        <p class="eyebrow">
          {isChannel ? "Channel" : "Playlist"} · {link.provider_name}
        </p>
        <h1 class:placeholder={!info}>{title}</h1>
        <p class="sub">
          {info
            ? subtitle(info, entries.length)
            : "Loading the list of videos…"}
        </p>
      </div>
      <button class="icon-btn" onclick={onclose} aria-label="Close {title}">
        <Icon name="x" size={18} />
      </button>
    </div>

    {#if isChannel}
      <div class="tabs">
        <Segmented
          label="Channel lists"
          name="channel-tab"
          value={tab}
          options={TABS}
          onchange={switchTab}
        />
      </div>
    {/if}

    <div class="toolbar">
      <button
        class="check-all"
        role="checkbox"
        aria-checked={all === "all"
          ? "true"
          : all === "some"
            ? "mixed"
            : "false"}
        disabled={entries.length === 0}
        onclick={toggleAll}
      >
        <span class="box" data-state={all} aria-hidden="true">
          {#if all === "all"}<Icon
              name="checkmark"
              size={14}
            />{:else if all === "some"}<Icon name="minus" size={14} />{/if}
        </span>
        Select all{listing.hasMore && entries.length > 0 ? " loaded" : ""}
      </button>
      <span class="hint">Shift-click to pick a range</span>
      <label class="folder-opt">
        <input type="checkbox" bind:checked={intoFolder} />
        <span>Save in a folder named after the {link.kind}</span>
      </label>
    </div>
  </header>

  <div class="scroll" bind:this={scroller}>
    {#if entries.length > 0}
      <ul class="grid" class:shorts aria-label="Videos in {title}">
        {#each entries as e (e.url)}
          {@const on = selected.has(e.url)}
          <li>
            <button
              class="card"
              class:on
              class:added={added.has(e.url)}
              role="checkbox"
              aria-checked={on}
              disabled={!pickable(e)}
              title={e.title ?? e.url}
              onclick={(ev) => pick(ev, e.url)}
            >
              <span class="thumb">
                {#if e.thumbnail}
                  <img
                    src={e.thumbnail}
                    alt=""
                    loading="lazy"
                    referrerpolicy="no-referrer"
                  />
                {:else}
                  <Icon name="film" size={24} />
                {/if}
                <span class="box" aria-hidden="true">
                  {#if on}<Icon name="checkmark" size={14} />{/if}
                </span>
                {#if e.live}
                  <span class="badge">Live or upcoming</span>
                {:else if e.duration}
                  <span class="badge">{formatDuration(e.duration)}</span>
                {/if}
              </span>
              <span class="name">{e.title ?? "Untitled video"}</span>
              {#if meta(e.url, e.view_count, e.channel)}
                <span class="meta">{meta(e.url, e.view_count, e.channel)}</span>
              {/if}
            </button>
          </li>
        {/each}
        {#if loading}
          {#each { length: 6 } as _, i (i)}
            <li class="skeleton" aria-hidden="true">
              <span class="thumb"></span>
              <span class="line"></span>
              <span class="line short"></span>
            </li>
          {/each}
        {/if}
      </ul>
    {:else if loading}
      <ul class="grid" class:shorts aria-busy="true" aria-label="Loading">
        {#each { length: 12 } as _, i (i)}
          <li class="skeleton" aria-hidden="true">
            <span class="thumb"></span>
            <span class="line"></span>
            <span class="line short"></span>
          </li>
        {/each}
      </ul>
    {:else if done}
      <p class="empty">
        {isChannel
          ? `This channel has no ${TABS.find((t) => t.value === tab)?.label.toLowerCase()}.`
          : "This playlist is empty."}
      </p>
    {/if}

    {#if error}
      <div class="error" role="alert">
        <Icon name="alert" size={16} />
        <span>{error}</span>
        <button class="btn" onclick={() => void load()}>
          <Icon name="retry" size={15} /> Try again
        </button>
      </div>
    {/if}
    {#if done && entries.length > 0}
      <p class="end">
        That's all {entries.length}
        {entries.length === 1 ? "video" : "videos"}.
      </p>
    {/if}
    <div class="sentinel" bind:this={sentinel}></div>
  </div>

  <footer class="bar" class:active={picked > 0}>
    <div class="status" aria-live="polite">
      {#if picked > 0}
        <strong>{picked} selected</strong>
        <button class="link" onclick={() => (selected = new Set())}>
          Clear
        </button>
      {:else if note}
        <Icon name="check" size={16} />
        <span>{note}</span>
      {:else}
        <span>Pick the videos you want</span>
      {/if}
    </div>
    <div class="actions">
      <span class="lead">Save as</span>
      <ChoicePicker value={choice} onchange={(c) => (choice = c)} />
      <button
        class="btn primary"
        disabled={picked === 0 || sending}
        onclick={download}
      >
        <Icon name={sending ? "spinner" : "download"} size={16} />
        {downloadLabel(picked)}
      </button>
    </div>
  </footer>
</div>

<style>
  /* Same centred column as the downloads page (--page-max). */
  .browse {
    --gutter: max(var(--page-pad-x), calc((100% - var(--page-max)) / 2));
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }
  .head {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: var(--page-pad-y) var(--gutter) 12px;
  }
  .hero {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .cover {
    display: grid;
    flex: none;
    place-items: center;
    width: 64px;
    height: 64px;
    overflow: hidden;
    border-radius: 14px;
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .cover[data-kind="channel"] {
    border-radius: 50%;
  }
  .cover[data-kind="playlist"] {
    width: 112px;
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .heading {
    flex: 1;
    min-width: 0;
  }
  .eyebrow {
    margin: 0 0 2px;
    color: var(--accent-text);
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }
  h1 {
    margin: 0;
    overflow: hidden;
    font-size: 1.625rem;
    font-weight: 650;
    line-height: 1.2;
    letter-spacing: -0.02em;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  h1.placeholder {
    color: var(--text-2);
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-2);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  .icon-btn {
    display: grid;
    flex: none;
    place-items: center;
    align-self: flex-start;
    width: 34px;
    height: 34px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-2);
  }
  .icon-btn:hover {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .tabs {
    display: flex;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    font-size: 0.8125rem;
    color: var(--text-2);
  }
  .check-all {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 10px 0 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-1);
    font-size: 0.8125rem;
    font-weight: 500;
  }
  .check-all:hover:not(:disabled) {
    background: var(--accent-soft);
  }
  .check-all:disabled {
    opacity: 0.5;
  }
  .check-all .box {
    position: static;
    opacity: 1;
    border-color: var(--border-strong);
    background: var(--surface);
  }
  .check-all .box[data-state="all"],
  .check-all .box[data-state="some"] {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
  .hint {
    user-select: none;
  }
  .folder-opt {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    color: var(--text-1);
  }
  .folder-opt input {
    width: 16px;
    height: 16px;
    margin: 0;
  }

  .scroll {
    container: browse / inline-size;
    flex: 1;
    min-height: 0;
    padding: 4px var(--gutter) 24px;
    overflow-y: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(208px, 1fr));
    gap: 20px 16px;
    margin: 0;
    padding: 4px 0 0;
    list-style: none;
  }
  .grid.shorts {
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 0;
    border: none;
    background: none;
    color: var(--text-1);
    text-align: left;
    cursor: default;
  }
  /* The ring is on the thumbnail; the whole card would read as a wobble. */
  .card:active:not(:disabled) {
    transform: none;
  }
  .card:active:not(:disabled) .thumb {
    transform: scale(0.98);
  }
  .card:focus-visible {
    outline: none;
  }
  .card:focus-visible .thumb {
    outline: 2px solid var(--focus);
    outline-offset: 3px;
  }
  .card:disabled {
    opacity: 0.55;
  }

  .thumb {
    position: relative;
    display: grid;
    place-items: center;
    aspect-ratio: 16 / 9;
    margin-bottom: 4px;
    overflow: hidden;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--text-2);
    box-shadow: 0 0 0 0 var(--accent);
    transition:
      box-shadow 160ms var(--ease-out),
      transform 100ms ease-out;
  }
  .shorts .thumb {
    aspect-ratio: 9 / 16;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .card.on .thumb {
    box-shadow: 0 0 0 3px var(--accent);
  }

  .box {
    position: absolute;
    top: 8px;
    left: 8px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    box-sizing: border-box;
    border: 2px solid #fff;
    border-radius: 7px;
    background: rgb(0 0 0 / 0.35);
    color: var(--on-accent);
    opacity: 0;
    transition:
      opacity 120ms,
      background-color 120ms;
  }
  .card:hover .box,
  .card:focus-visible .box,
  .grid:has(.card.on) .box,
  .card.on .box {
    opacity: 1;
  }
  .card.on .box {
    border-color: var(--accent);
    background: var(--accent);
  }
  .card:disabled .box {
    display: none;
  }
  .badge {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 0 6px;
    border-radius: 5px;
    background: rgb(0 0 0 / 0.75);
    color: #fff;
    font-size: 0.6875rem;
    font-weight: 500;
    line-height: 1.6;
    font-variant-numeric: tabular-nums;
  }
  .name {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    font-size: 0.875rem;
    font-weight: 550;
    line-height: 1.35;
  }
  .meta {
    overflow: hidden;
    color: var(--text-2);
    font-size: 0.75rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card.added .meta {
    color: var(--success);
  }

  .skeleton {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .skeleton .thumb,
  .skeleton .line {
    background: var(--surface-2);
    animation: shimmer 1.4s ease-in-out infinite;
  }
  .skeleton .line {
    height: 12px;
    border-radius: 6px;
  }
  .skeleton .line.short {
    width: 55%;
  }
  @keyframes shimmer {
    50% {
      opacity: 0.55;
    }
  }

  .empty,
  .end {
    margin: 24px 0 0;
    color: var(--text-2);
    font-size: 0.875rem;
    text-align: center;
  }
  .empty {
    padding: 48px 16px;
    border: 1px dashed var(--dash);
    border-radius: var(--radius-lg);
  }
  .error {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 16px;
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
  .sentinel {
    height: 1px;
  }

  /* Picked videos are queued from here, in list order. */
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    padding: 12px var(--gutter);
    border-top: 1px solid var(--border);
    background: var(--surface);
    font-size: 0.875rem;
    color: var(--text-2);
  }
  .bar.active {
    background: color-mix(in srgb, var(--accent-soft) 60%, var(--surface));
  }
  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .status strong {
    color: var(--text-1);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .status :global(.icon) {
    color: var(--success);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .lead {
    user-select: none;
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent-text);
    font-size: 0.8125rem;
    cursor: default;
  }
  .link:hover {
    text-decoration: underline;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    font-weight: 500;
    white-space: nowrap;
    cursor: default;
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }
  .btn.primary:hover:not(:disabled) {
    background: var(--accent-hover);
  }
  .btn:disabled {
    opacity: 0.5;
  }

  @media (prefers-reduced-motion: reduce) {
    .thumb,
    .box {
      transition: none;
    }
    .skeleton .thumb,
    .skeleton .line {
      animation: none;
    }
  }
</style>
