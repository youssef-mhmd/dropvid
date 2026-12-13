<!--
  The window's title bar. Windows: the native frame is off (tauri.windows.conf.json),
  so this draws the drag region and the caption buttons with the system's own
  Segoe Fluent Icons glyphs, sized and coloured like native ones. macOS: the
  traffic lights sit over this bar (titleBarStyle Overlay), so it leaves room for
  them. Linux keeps its native frame; this is just a header row there.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./Icon.svelte";

  let {
    os,
    settingsOpen,
    onsettings,
    showSettings = true,
  }: {
    os: string | null;
    settingsOpen: boolean;
    onsettings: () => void;
    showSettings?: boolean;
  } = $props();

  const custom = $derived(os === "windows");
  const drag = $derived(os === "windows" || os === "macos");
  let maximized = $state(false);
  let unlisten: (() => void) | undefined;

  onMount(async () => {
    if (os !== "windows") return;
    try {
      const win = getCurrentWindow();
      maximized = await win.isMaximized();
      unlisten = await win.onResized(async () => {
        maximized = await win.isMaximized();
      });
    } catch {
      // Not inside Tauri.
    }
  });
  onDestroy(() => unlisten?.());

  const win = () => getCurrentWindow();
</script>

<header
  class="titlebar"
  data-os={os}
  data-tauri-drag-region={drag || undefined}
>
  <div class="brand" data-tauri-drag-region={drag || undefined}>
    {#if os !== "linux"}
      <span class="mark" aria-hidden="true">
        <Icon name="download" size={14} />
      </span>
      <span class="name" data-tauri-drag-region={drag || undefined}>
        DropVid
      </span>
    {/if}
  </div>

  {#if showSettings}
    <button
      class="tool"
      aria-label={settingsOpen ? "Close settings" : "Settings"}
      title={settingsOpen ? "Close settings" : "Settings"}
      aria-pressed={settingsOpen}
      onclick={onsettings}
    >
      <Icon name="gear" size={16} />
    </button>
  {/if}

  {#if custom}
    <div class="caption">
      <button
        class="cap"
        aria-label="Minimize"
        title="Minimize"
        onclick={() => void win().minimize()}
      >
        &#xE921;
      </button>
      <button
        class="cap"
        aria-label={maximized ? "Restore" : "Maximize"}
        title={maximized ? "Restore" : "Maximize"}
        onclick={() => void win().toggleMaximize()}
      >
        {@html maximized ? "&#xE923;" : "&#xE922;"}
      </button>
      <button
        class="cap close"
        aria-label="Close"
        title="Close"
        onclick={() => void win().close()}
      >
        &#xE8BB;
      </button>
    </div>
  {/if}
</header>

<style>
  .titlebar {
    display: flex;
    align-items: center;
    flex: none;
    height: 40px;
    padding-left: 14px;
    user-select: none;
    -webkit-user-select: none;
  }
  /* Room for the traffic lights. */
  .titlebar[data-os="macos"] {
    padding-left: 80px;
  }
  .titlebar[data-os="linux"] {
    height: 36px;
    padding-right: 8px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  .mark {
    /* Clicks fall through to the drag region. */
    pointer-events: none;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--accent);
    color: var(--on-accent);
  }
  .name {
    font-size: 0.8125rem;
    font-weight: 600;
    letter-spacing: -0.005em;
    color: var(--text-1);
  }

  .tool {
    display: grid;
    place-items: center;
    width: 32px;
    height: 28px;
    margin-right: 4px;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--text-2);
    cursor: default;
  }
  .tool:hover {
    background: var(--fill-hover);
    color: var(--text-1);
  }
  .tool:active {
    background: var(--fill-press);
  }
  .tool[aria-pressed="true"] {
    background: var(--fill-press);
    color: var(--text-1);
  }

  /* Native-sized Windows caption buttons. */
  .caption {
    display: flex;
    align-self: stretch;
  }
  .cap {
    width: 46px;
    border: none;
    background: none;
    color: var(--text-1);
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets", sans-serif;
    font-size: 10px;
    cursor: default;
  }
  .cap:hover {
    background: var(--fill-hover);
  }
  .cap:active {
    background: var(--fill-press);
  }
  .cap.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .cap.close:active {
    background: #c84031;
    color: #fff;
  }
  .cap:focus-visible,
  .tool:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
</style>
