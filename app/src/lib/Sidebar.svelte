<!--
  Left navigation: views of the download list, Settings, and the engine status
  (PRD EN-6) at the bottom. Selection is shown by a fill, an accent marker and
  aria-current, not by color alone (UI-8).
-->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Icon as IconName } from "./drag/dropzone";
  import type { Filter } from "./downloads";
  import type { CollectionKind } from "./engine";
  import type { Footer } from "./engineStatus";

  let {
    page,
    counts,
    foot,
    version,
    browse = null,
    update = null,
    onfilter,
    onsettings,
    onbrowse,
    oninstall,
  }: {
    /** The filter on show, "settings", or "browse". */
    page: Filter | "settings" | "browse";
    counts: Record<Filter, number>;
    foot: Footer;
    version: string | null;
    /** The playlist or channel being browsed (DL-9, DL-10). */
    browse?: { kind: CollectionKind; title: string | null } | null;
    onfilter: (f: Filter) => void;
    onsettings: () => void;
    onbrowse?: () => void;
    /** A DropVid update waiting for a restart (EN-11). */
    update?: { version: string; active: number } | null;
    oninstall?: () => void;
  } = $props();

  const VIEWS: { value: Filter; label: string; icon: IconName }[] = [
    { value: "all", label: "All downloads", icon: "all" },
    { value: "active", label: "In progress", icon: "active" },
    { value: "done", label: "Completed", icon: "check" },
    { value: "failed", label: "Failed", icon: "alert" },
  ];
</script>

<nav class="sidebar" aria-label="DropVid">
  <ul>
    {#each VIEWS as v (v.value)}
      <li>
        <button
          class="nav"
          class:on={page === v.value}
          aria-current={page === v.value ? "page" : undefined}
          onclick={() => onfilter(v.value)}
        >
          <Icon name={v.icon} size={18} />
          <span class="label">{v.label}</span>
          {#if counts[v.value] > 0}
            <span class="count">{counts[v.value]}</span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>

  {#if browse}
    <p class="section">Browsing</p>
    <button
      class="nav"
      class:on={page === "browse"}
      aria-current={page === "browse" ? "page" : undefined}
      onclick={() => onbrowse?.()}
    >
      <Icon
        name={browse.kind === "channel" ? "channel" : "playlist"}
        size={18}
      />
      <span class="label">
        {browse.title ?? (browse.kind === "channel" ? "Channel" : "Playlist")}
      </span>
    </button>
  {/if}

  <div class="bottom">
    {#if update}
      <div class="update" role="status">
        <p class="update-title">
          <Icon name="update" size={16} /> DropVid {update.version} is ready
        </p>
        {#if update.active > 0}
          <p class="update-note">
            Restarting stops {update.active}
            {update.active === 1 ? "download" : "downloads"}.
          </p>
        {/if}
        <button class="update-btn" onclick={() => oninstall?.()}>
          Restart to update
        </button>
      </div>
    {/if}
    <button
      class="nav"
      class:on={page === "settings"}
      aria-current={page === "settings" ? "page" : undefined}
      onclick={onsettings}
    >
      <Icon name="gear" size={18} />
      <span class="label">Settings</span>
    </button>

    <div class="engine" data-tone={foot.tone}>
      <span class="dot" aria-hidden="true"></span>
      <span class="engine-text">
        {foot.text || "Engine"}
        {#if version}<span class="version">DropVid {version}</span>{/if}
      </span>
    </div>
  </div>
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    flex: none;
    width: 228px;
    box-sizing: border-box;
    padding: 4px 10px 12px;
    user-select: none;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .update {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border: 1px solid var(--accent-line);
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    font-size: 0.8125rem;
  }
  .update p {
    margin: 0;
  }
  .update-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
  }
  .update-title :global(.icon) {
    color: var(--accent-text);
  }
  .update-note {
    color: var(--text-2);
    font-size: 0.75rem;
  }
  .update-btn {
    height: 30px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 0.8125rem;
    font-weight: 600;
    cursor: default;
  }
  .update-btn:hover {
    background: var(--accent-hover);
  }
  .section {
    margin: 18px 0 6px;
    padding: 0 12px;
    color: var(--text-2);
    font-size: 0.6875rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .bottom {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: auto;
  }

  .nav {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 38px;
    padding: 0 10px 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-1);
    font-size: 0.875rem;
    text-align: left;
    cursor: default;
    transition: background-color 120ms;
  }
  .nav :global(.icon) {
    color: var(--text-2);
  }
  .nav:hover {
    background: var(--fill-hover);
  }
  .nav.on {
    background: var(--accent-soft);
    font-weight: 600;
  }
  .nav.on :global(.icon) {
    color: var(--accent-text);
  }
  .nav.on .count {
    background: var(--accent);
    color: var(--on-accent);
  }
  /* Accent marker on the selected item, as in Windows 11 navigation. */
  .nav.on::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 3px;
    height: 16px;
    margin-top: -8px;
    border-radius: 3px;
    background: var(--accent);
  }
  /* Keep the press scale off nav rows: they're wide, it reads as a wobble. */
  .nav:active {
    transform: none;
  }
  .nav:focus-visible {
    outline-offset: -2px;
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    min-width: 20px;
    padding: 0 6px;
    box-sizing: border-box;
    border-radius: 999px;
    background: var(--fill-press);
    color: var(--text-2);
    font-size: 0.75rem;
    font-weight: 500;
    line-height: 20px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .engine {
    display: flex;
    gap: 9px;
    padding: 10px 12px 0;
    border-top: 1px solid var(--border);
    font-size: 0.75rem;
    line-height: 1.4;
    color: var(--text-2);
  }
  .engine-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .version {
    font-variant-numeric: tabular-nums;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    margin-top: 5px;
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
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .engine[data-tone="busy"] .dot {
      animation: none;
    }
  }
</style>
