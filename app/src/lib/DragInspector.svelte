<!--
  Developer tool for the v0.3 drag-and-drop check (PRD R3). Toggle with
  Ctrl+Shift+D. Newest events first. Logs what each drag event exposes on this OS's webview so the
  results can be recorded in docs/spikes/drag-drop.md. Never prevents defaults,
  so it doesn't change how the drop zone behaves.
-->
<script lang="ts">
  type Entry = {
    event: string;
    types: string[];
    data?: Record<string, string>;
    files?: number;
  };

  let open = $state(false);
  let entries = $state<Entry[]>([]);
  let copied = $state(false);
  let lastOverTypes = "";

  function record(e: DragEvent) {
    if (!open) return;
    const types = Array.from(e.dataTransfer?.types ?? []);
    if (e.type === "dragover") {
      // dragover fires continuously; log only when the types change.
      const key = types.join(",");
      if (key === lastOverTypes) return;
      lastOverTypes = key;
    }
    const entry: Entry = { event: e.type, types };
    if (e.type === "drop" && e.dataTransfer) {
      entry.data = {};
      for (const t of types) {
        try {
          entry.data[t] = e.dataTransfer.getData(t).slice(0, 300);
        } catch (err) {
          entry.data[t] = `<getData threw: ${String(err)}>`;
        }
      }
      entry.files = e.dataTransfer.files?.length ?? 0;
      lastOverTypes = "";
    }
    entries = [...entries.slice(-40), entry];
  }

  function onKeyDown(e: KeyboardEvent) {
    // `code`, not `key`: with Ctrl held some webviews report a control character as `key`.
    if (e.code === "KeyD" && e.shiftKey && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      open = !open;
    }
  }

  function report(): string {
    return [
      `userAgent: ${navigator.userAgent}`,
      `platform: ${navigator.platform}`,
      ...entries.map((x) => JSON.stringify(x)),
    ].join("\n");
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(report());
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      copied = false;
    }
  }
</script>

<svelte:window
  ondragenter={record}
  ondragover={record}
  ondragleave={record}
  ondrop={record}
  onkeydown={onKeyDown}
/>

{#if open}
  <aside class="inspector" aria-label="Drag inspector">
    <header>
      <strong>Drag inspector</strong>
      <span>
        <button onclick={copy}>{copied ? "Copied" : "Copy report"}</button>
        <button onclick={() => (entries = [])}>Clear</button>
        <button onclick={() => (open = false)}>Close</button>
      </span>
    </header>
    <pre>{entries.length
        ? [...entries]
            .reverse()
            .map((x) => JSON.stringify(x))
            .join("\n")
        : "Drag something over the window…"}</pre>
  </aside>
{/if}

<style>
  .inspector {
    position: fixed;
    inset: auto 8px 8px 8px;
    max-height: 45vh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.2);
    font-size: 11px;
    z-index: 10;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  pre {
    margin: 0;
    padding: 8px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-all;
  }
</style>
