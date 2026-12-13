<!--
  Quality + Format pickers (PRD story 5, DL-4). Format lists MP4/MKV for video
  and M4A/MP3 for audio only. Custom dropdowns (Select) so the open list keeps
  the app's shape and colours.
-->
<script lang="ts">
  import Select from "./Select.svelte";
  import { QUALITIES, formatsFor } from "./choice";
  import type { AudioFormat, Choice, Container, Quality } from "./engine";

  let {
    value,
    onchange,
  }: {
    value: Choice;
    onchange: (next: Choice) => void;
  } = $props();

  const formats = $derived(formatsFor(value.quality));
  const format = $derived(
    value.quality === "audio" ? value.audioFormat : value.container,
  );

  function setFormat(v: string) {
    onchange(
      value.quality === "audio"
        ? { ...value, audioFormat: v as AudioFormat }
        : { ...value, container: v as Container },
    );
  }
</script>

<Select
  label="Quality"
  value={value.quality}
  options={QUALITIES}
  onchange={(q: Quality) => onchange({ ...value, quality: q })}
/>
<Select
  label="Format"
  value={format as string}
  options={formats}
  onchange={setFormat}
/>
