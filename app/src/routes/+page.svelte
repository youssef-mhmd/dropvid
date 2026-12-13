<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type AppInfo = { app: string; engine: string };

  let info = $state<AppInfo | null>(null);

  onMount(async () => {
    try {
      info = await invoke<AppInfo>("app_info");
    } catch {
      info = null; // Not running inside Tauri (e.g. plain `vite dev`).
    }
  });
</script>

<main class="app">
  <!-- M3 turns this into the real drop zone with link-intent detection (PRD §6.1). -->
  <section class="dropzone" aria-label="Drop zone">
    <p class="title">Drop a YouTube link here</p>
    <p class="hint">or paste it with Ctrl/Cmd + V</p>
  </section>

  <footer class="status">
    {#if info}
      DropVid {info.app} · engine {info.engine}
    {:else}
      DropVid
    {/if}
  </footer>
</main>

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
    --muted: #6e6e73;
    --border: #c7c7cc;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #1c1c1e;
      --fg: #f2f2f7;
      --muted: #98989d;
      --border: #48484a;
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
  .dropzone {
    flex: 1;
    display: grid;
    place-content: center;
    text-align: center;
    border: 2px dashed var(--border);
    border-radius: 16px;
  }
  .title {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
  }
  .hint {
    margin: 8px 0 0;
    color: var(--muted);
  }
  .status {
    font-size: 0.8rem;
    color: var(--muted);
  }
</style>
