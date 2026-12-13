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
    // v0.4: start the download here.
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
  .status {
    font-family: var(--font-mono);
    font-size: 0.65rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--gray-11);
  }
</style>
