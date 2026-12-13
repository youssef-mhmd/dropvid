<!--
  The whole window is the drop target (PRD UI-1). Drag intent comes from the
  drag's types while hovering (UI-2/3); the engine validates on drop or paste
  (UI-4/5/6). Esc or leaving the window resets (UI-7). Every state has its own
  icon, text and border style, and is announced to screen readers (UI-8).
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import Icon from "./Icon.svelte";
  import { validateUrl, type SupportedLink } from "./engine";
  import {
    RESULT_MS,
    STALE_MS,
    resultFor,
    view,
    type Phase,
  } from "./drag/dropzone";
  import { acceptsDrop, classifyDrag } from "./drag/intent";
  import { readPayload } from "./drag/payload";

  let { onlink }: { onlink?: (link: SupportedLink) => void } = $props();

  let phase = $state<Phase>({ name: "idle" });
  const v = $derived(view(phase));
  const intent = $derived(phase.name === "dragging" ? phase.intent : null);
  const tone = $derived(phase.name === "result" ? phase.tone : null);

  // dragenter/dragleave fire for every child element; count to know when the
  // drag really leaves the window.
  let depth = 0;
  let resultTimer: ReturnType<typeof setTimeout> | undefined;
  // Safety net if a webview loses a dragleave: dragover keeps firing (at least
  // every ~350 ms per spec) while a drag is over the window; when it stops, the
  // drag is gone.
  let staleTimer: ReturnType<typeof setTimeout> | undefined;
  // Ignore results of a check that was superseded by a newer drop/paste.
  let checkId = 0;

  function reset() {
    depth = 0;
    clearTimeout(staleTimer);
    clearTimeout(resultTimer);
    phase = { name: "idle" };
  }

  function showResult(next: Extract<Phase, { name: "result" }>) {
    clearTimeout(resultTimer);
    phase = next;
    resultTimer = setTimeout(() => {
      if (phase.name === "result") phase = { name: "idle" };
    }, RESULT_MS);
  }

  function armStale() {
    clearTimeout(staleTimer);
    staleTimer = setTimeout(() => {
      if (phase.name === "dragging") reset();
    }, STALE_MS);
  }

  function onDragEnter(e: DragEvent) {
    e.preventDefault();
    depth += 1;
    clearTimeout(resultTimer);
    phase = { name: "dragging", intent: classifyDrag(e.dataTransfer?.types) };
    armStale();
  }

  function onDragOver(e: DragEvent) {
    // Always prevent the default, or the webview navigates to the dropped thing.
    e.preventDefault();
    const next = classifyDrag(e.dataTransfer?.types);
    if (e.dataTransfer)
      e.dataTransfer.dropEffect = acceptsDrop(next) ? "copy" : "none";
    if (phase.name !== "dragging" || phase.intent !== next) {
      phase = { name: "dragging", intent: next };
    }
    armStale();
  }

  function onDragLeave(e: DragEvent) {
    e.preventDefault();
    depth = Math.max(0, depth - 1);
    // Don't use relatedTarget: WebKitGTK sets it to null even when moving between
    // elements inside the page (found with a real X11 drag in M3).
    if (depth === 0) reset();
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    depth = 0;
    clearTimeout(staleTimer);
    const payload = readPayload(e.dataTransfer);
    if (payload.kind === "files") {
      showResult({
        name: "result",
        tone: "warn",
        message: "Files aren't supported",
        detail: "Drop a link instead",
      });
    } else if (payload.kind === "empty") {
      showResult({
        name: "result",
        tone: "error",
        message: "Nothing to download there",
      });
    } else {
      void check(payload.text);
    }
  }

  function onPaste(e: ClipboardEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, textarea, [contenteditable='true']")) return;
    const text = e.clipboardData?.getData("text/plain") ?? "";
    if (text.trim() === "") return;
    e.preventDefault();
    void check(text);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape" && phase.name !== "idle") reset();
  }

  async function check(text: string) {
    const id = ++checkId;
    clearTimeout(resultTimer);
    phase = { name: "checking" };
    try {
      const validation = await validateUrl(text);
      if (id !== checkId) return;
      showResult(resultFor(validation));
      if (validation.result === "supported") onlink?.(validation);
    } catch (err) {
      if (id !== checkId) return;
      console.error("validate_url failed", err);
      showResult({
        name: "result",
        tone: "error",
        message: "Couldn't check that link",
      });
    }
  }

  onDestroy(() => {
    clearTimeout(resultTimer);
    clearTimeout(staleTimer);
  });
</script>

<svelte:window
  ondragenter={onDragEnter}
  ondragover={onDragOver}
  ondragleave={onDragLeave}
  ondrop={onDrop}
  onpaste={onPaste}
  onkeydown={onKeyDown}
/>

<section
  class="dropzone"
  data-phase={phase.name}
  data-intent={intent}
  data-tone={tone}
  aria-label="Drop zone"
>
  <div class="icon"><Icon name={v.icon} size={44} /></div>
  <p class="title">{v.title}</p>
  {#if v.hint}<p class="hint">{v.hint}</p>{/if}
</section>

<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
  {v.announce}
</div>

<style>
  .dropzone {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 24px;
    text-align: center;
    border: 2px dashed var(--border);
    border-radius: 16px;
    color: var(--fg);
    transition:
      background-color 80ms,
      border-color 80ms;
  }
  .icon {
    color: var(--muted);
    margin-bottom: 6px;
  }
  .title {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 0.9rem;
    overflow-wrap: anywhere;
  }

  /* Link drag: solid thick accent border + tint. */
  [data-intent="link-likely"] {
    border: 4px solid var(--accent);
    background: var(--accent-tint);
  }
  [data-intent="link-likely"] .icon {
    color: var(--accent);
  }
  /* Maybe a link: solid neutral border. */
  [data-intent="text-maybe-link"] {
    border: 3px solid var(--fg-soft);
    background: var(--neutral-tint);
  }
  /* Not usable: dotted border, struck icon. */
  [data-intent="file"],
  [data-intent="unknown"] {
    border: 3px dotted var(--muted);
    background: var(--neutral-tint);
  }
  [data-intent="file"] .title,
  [data-intent="unknown"] .title {
    color: var(--muted);
  }

  [data-tone="ok"] {
    border: 2px solid var(--ok);
  }
  [data-tone="ok"] .icon {
    color: var(--ok);
  }
  [data-tone="warn"] {
    border: 2px solid var(--warn);
  }
  [data-tone="warn"] .icon {
    color: var(--warn);
  }
  [data-tone="error"] {
    border: 2px solid var(--error);
  }
  [data-tone="error"] .icon {
    color: var(--error);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .dropzone {
      transition: none;
    }
  }
</style>
