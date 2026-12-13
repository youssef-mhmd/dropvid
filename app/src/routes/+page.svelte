<script lang="ts">
  import { onMount } from "svelte";
  import DragInspector from "$lib/DragInspector.svelte";
  import DropZone from "$lib/DropZone.svelte";
  import { appInfo, type AppInfo, type SupportedLink } from "$lib/engine";

  let info = $state<AppInfo | null>(null);

  onMount(async () => {
    try {
      info = await appInfo();
    } catch {
      info = null; // Not running inside Tauri (e.g. plain `vite dev`).
    }
  });

  function onlink(link: SupportedLink) {
    // M4: start the download here.
    console.info("supported link", link.url);
  }
</script>

<main class="app">
  <DropZone {onlink} />

  <footer class="status">
    {#if info}
      DropVid {info.app} · engine {info.engine}
    {:else}
      DropVid
    {/if}
  </footer>
</main>

<DragInspector />

<style>
  :global(:root) {
    color-scheme: light dark;
    font-family:
      system-ui,
      -apple-system,
      "Segoe UI",
      Roboto,
      sans-serif;
    --bg: #f6f6f7;
    --fg: #1c1c1e;
    --fg-soft: #48484a;
    --muted: #6e6e73;
    --border: #c7c7cc;
    --accent: #0a64d8;
    --accent-tint: rgb(10 100 216 / 0.1);
    --neutral-tint: rgb(120 120 128 / 0.08);
    --ok: #1f7a3a;
    --warn: #9a5b00;
    --error: #c4281c;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #1c1c1e;
      --fg: #f2f2f7;
      --fg-soft: #c7c7cc;
      --muted: #98989d;
      --border: #48484a;
      --accent: #5aa2ff;
      --accent-tint: rgb(90 162 255 / 0.14);
      --neutral-tint: rgb(160 160 168 / 0.1);
      --ok: #4cc26e;
      --warn: #e8a33d;
      --error: #ff6b5e;
    }
  }
  :global(html, body) {
    margin: 0;
    height: 100%;
    background: var(--bg);
    color: var(--fg);
  }
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    box-sizing: border-box;
    padding: 16px;
    gap: 12px;
  }
  .status {
    font-size: 0.8rem;
    color: var(--muted);
  }
</style>
