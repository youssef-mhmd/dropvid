<!--
  Quality + Format selects (PRD story 5, DL-4). Format lists MP4/MKV for video
  and M4A/MP3 for audio only. Native <select>s styled as pills, so keyboard and
  screen-reader behaviour is the platform's. `compact` hides the visible labels
  (they stay for screen readers) for the toolbar and cards.
-->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { QUALITIES, formatsFor } from "./choice";
  import type { Choice } from "./engine";

  let {
    value,
    onchange,
    compact = false,
  }: {
    value: Choice;
    onchange: (next: Choice) => void;
    compact?: boolean;
  } = $props();

  const formats = $derived(formatsFor(value.quality));
  const format = $derived(
    value.quality === "audio" ? value.audioFormat : value.container,
  );

  function setQuality(e: Event) {
    const quality = (e.currentTarget as HTMLSelectElement)
      .value as Choice["quality"];
    onchange({ ...value, quality });
  }

  function setFormat(e: Event) {
    const v = (e.currentTarget as HTMLSelectElement).value;
    onchange(
      value.quality === "audio"
        ? { ...value, audioFormat: v as Choice["audioFormat"] }
        : { ...value, container: v as Choice["container"] },
    );
  }
</script>

<label class:compact>
  <span class="text">Quality</span>
  <span class="pill">
    <select value={value.quality} onchange={setQuality}>
      {#each QUALITIES as q (q.value)}
        <option value={q.value}>{q.label}</option>
      {/each}
    </select>
    <Icon name="chevron-down" size={12} />
  </span>
</label>
<label class:compact>
  <span class="text">Format</span>
  <span class="pill">
    <select value={format} onchange={setFormat}>
      {#each formats as f (f.value)}
        <option value={f.value}>{f.label}</option>
      {/each}
    </select>
    <Icon name="chevron-down" size={12} />
  </span>
</label>

<style>
  label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
  }
  .compact .text {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }
  .pill {
    position: relative;
    display: inline-flex;
    align-items: center;
    color: var(--text-2);
  }
  .pill :global(.icon) {
    position: absolute;
    right: 9px;
    pointer-events: none;
  }
  select {
    /* Width follows the chosen option, not the longest one. */
    field-sizing: content;
    appearance: none;
    -webkit-appearance: none;
    height: 28px;
    padding: 0 28px 0 11px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font: inherit;
    font-size: 0.8125rem;
    cursor: default;
    transition: background-color 120ms;
  }
  select:hover {
    background: var(--surface-2);
  }
  select:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  option {
    background: var(--surface);
    color: var(--text-1);
  }
</style>
