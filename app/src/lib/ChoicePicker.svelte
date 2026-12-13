<!--
  Quality + Format selects (PRD story 5, DL-4). Format lists MP4/MKV for video
  and M4A/MP3 for audio only. Used in the toolbar, on pending cards and in
  Settings.
-->
<script lang="ts">
  import { QUALITIES, formatsFor } from "./choice";
  import type { Choice } from "./engine";

  let { value, onchange }: { value: Choice; onchange: (next: Choice) => void } =
    $props();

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

<label>
  Quality
  <select value={value.quality} onchange={setQuality}>
    {#each QUALITIES as q (q.value)}
      <option value={q.value}>{q.label}</option>
    {/each}
  </select>
</label>
<label>
  Format
  <select value={format} onchange={setFormat}>
    {#each formats as f (f.value)}
      <option value={f.value}>{f.label}</option>
    {/each}
  </select>
</label>

<style>
  label {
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
  select:focus-visible {
    outline: 2px solid var(--blue-8);
    outline-offset: 1px;
  }
</style>
