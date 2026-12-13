<!--
  The whole window is the drop target (PRD UI-1). Drag intent comes from the
  drag's types while hovering (UI-2/3); the engine validates on drop or paste
  (UI-4/5/6). Esc or leaving the window resets (UI-7). Every state has its own
  icon, text and border style, and is announced to screen readers (UI-8).

  Look and "magnetic" pull inspired by dqnamo's Magnetic Drop Zone lab study
  (dqnamo.com/lab/magnetic-drop-zone): while a usable drag approaches, the card
  leans toward the pointer and a soft glow follows it.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { Spring, prefersReducedMotion } from "svelte/motion";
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

  let {
    onlink,
    compact = false,
  }: {
    onlink?: (link: SupportedLink) => void;
    /** Smaller drop zone, used when the download list is showing. */
    compact?: boolean;
  } = $props();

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

  // Magnet: how far (px from the card's edge) a drag starts pulling, and how far
  // the card may lean toward it.
  const MAGNET_DISTANCE = 180;
  const MAX_OFFSET = 10;
  const SPRING = { stiffness: 0.18, damping: 0.62 };
  let card: HTMLElement | undefined = $state();
  let near = $state(false);
  let over = $state(false);
  const mx = new Spring(0, SPRING);
  const my = new Spring(0, SPRING);
  const ms = new Spring(1, SPRING);
  const gx = new Spring(0, SPRING);
  const gy = new Spring(0, SPRING);

  function setMagnet(
    x: number,
    y: number,
    s: number,
    glowX: number,
    glowY: number,
  ) {
    const instant = prefersReducedMotion.current;
    const opts = { instant };
    void mx.set(instant ? 0 : x, opts);
    void my.set(instant ? 0 : y, opts);
    void ms.set(instant ? 1 : s, opts);
    void gx.set(instant ? 0 : glowX, opts);
    void gy.set(instant ? 0 : glowY, opts);
  }

  function releaseMagnet() {
    near = false;
    over = false;
    setMagnet(0, 0, 1, 0, 0);
  }

  function pull(e: DragEvent, usable: boolean) {
    if (!card || !usable) return releaseMagnet();
    const r = card.getBoundingClientRect();
    const cx = r.left + r.width / 2;
    const cy = r.top + r.height / 2;
    const dx = e.clientX - cx;
    const dy = e.clientY - cy;
    const edge = Math.hypot(
      Math.max(Math.abs(dx) - r.width / 2, 0),
      Math.max(Math.abs(dy) - r.height / 2, 0),
    );
    const proximity = Math.max(0, 1 - edge / MAGNET_DISTANCE);
    over = edge === 0;
    near = proximity > 0;
    if (!near) return setMagnet(0, 0, 1, 0, 0);
    const len = Math.max(Math.hypot(dx, dy), 1);
    const offset = over ? 0 : proximity * MAX_OFFSET;
    setMagnet(
      (dx / len) * offset,
      (dy / len) * offset,
      over ? 1.025 : 1.01,
      dx,
      dy,
    );
  }

  function reset() {
    releaseMagnet();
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
    pull(e, acceptsDrop(next));
    armStale();
  }

  function onDragLeave(e: DragEvent) {
    e.preventDefault();
    depth = Math.max(0, depth - 1);
    // Don't use relatedTarget: WebKitGTK sets it to null even when moving between
    // elements inside the page (found with a real X11 drag in v0.3).
    if (depth === 0) reset();
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    depth = 0;
    clearTimeout(staleTimer);
    releaseMagnet();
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

<section class="canvas" aria-label="Drop zone" data-compact={compact || null}>
  <div
    class="card"
    bind:this={card}
    data-phase={phase.name}
    data-intent={intent}
    data-tone={tone}
    data-near={near || null}
    data-over={over || null}
    style:transform="translate3d({mx.current}px, {my.current}px, 0) scale({ms.current})"
  >
    <div
      class="glow"
      aria-hidden="true"
      style:transform="translate3d({gx.current}px, {gy.current}px, 0)"
    ></div>
    <div class="tile"><Icon name={v.icon} /></div>
    <p class="title">{v.title}</p>
    {#if v.hint}<p class="hint">{v.hint}</p>{/if}
  </div>
</section>

<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
  {v.announce}
</div>

<style>
  /* Dotted canvas the card sits on. */
  .canvas {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    border: 1px solid var(--gray-4);
    border-radius: 18px;
    background-color: var(--gray-1);
    background-image: radial-gradient(var(--gray-5) 1px, transparent 1px);
    background-size: 14px 14px;
    background-position: 7px 7px;
    overflow: hidden;
  }

  .canvas[data-compact] {
    flex: none;
    padding: 12px;
  }
  [data-compact] .card {
    min-height: 9rem;
    padding: 16px;
  }

  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    width: 100%;
    max-width: 24rem;
    min-height: 16rem;
    box-sizing: border-box;
    padding: 32px 24px;
    overflow: hidden;
    text-align: center;
    border: 1px solid var(--gray-4);
    border-radius: 16px;
    background: color-mix(in srgb, var(--gray-2) 85%, transparent);
    box-shadow:
      0 1px 2px rgb(0 0 0 / 0.04),
      0 4px 12px -4px rgb(0 0 0 / 0.06);
    transition:
      border-color 200ms cubic-bezier(0.23, 1, 0.32, 1),
      background-color 200ms cubic-bezier(0.23, 1, 0.32, 1);
    will-change: transform;
  }

  .glow {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 160px;
    height: 160px;
    margin: -80px 0 0 -80px;
    border-radius: 50%;
    background: var(--glow);
    filter: blur(40px);
    opacity: 0;
    transition: opacity 200ms;
    pointer-events: none;
  }
  [data-near] .glow {
    opacity: 1;
  }

  .tile {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    border: 1px solid var(--gray-4);
    border-radius: 12px;
    background: var(--gray-1);
    color: var(--gray-11);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.05);
    transition:
      border-color 200ms,
      background-color 200ms,
      color 200ms;
  }
  .title {
    position: relative;
    margin: 16px 0 0;
    font-size: 0.95rem;
    font-weight: 600;
    color: var(--gray-12);
    overflow-wrap: anywhere;
  }
  .hint {
    position: relative;
    margin: 4px 0 0;
    font-size: 0.8rem;
    line-height: 1.6;
    /* gray-11, not the lighter gray-10: small text needs 4.5:1 contrast. */
    color: var(--gray-11);
    overflow-wrap: anywhere;
  }

  /* Link drag: solid blue border and tile; deepens when over the card. */
  [data-intent="link-likely"] {
    border: 2px solid var(--blue-7);
    background: color-mix(in srgb, var(--blue-2) 85%, transparent);
  }
  [data-intent="link-likely"][data-over] {
    border-color: var(--blue-8);
    background: color-mix(in srgb, var(--blue-3) 85%, transparent);
  }
  [data-intent="link-likely"] .tile {
    border-color: var(--blue-6);
    background: var(--blue-3);
    color: var(--blue-11);
  }
  /* Maybe a link: solid neutral border. */
  [data-intent="text-maybe-link"] {
    border: 2px solid var(--gray-8);
  }
  [data-intent="text-maybe-link"] .tile {
    color: var(--gray-12);
  }
  /* Not usable: dashed border, muted text, no pull. */
  [data-intent="file"],
  [data-intent="unknown"] {
    border: 2px dashed var(--gray-7);
  }
  [data-intent="file"] .title,
  [data-intent="unknown"] .title {
    color: var(--gray-11);
  }

  [data-tone="ok"] {
    border-color: var(--green-7);
  }
  [data-tone="ok"] .tile {
    border-color: var(--green-6);
    background: var(--green-3);
    color: var(--green-11);
  }
  [data-tone="warn"] {
    border-color: var(--amber-7);
  }
  [data-tone="warn"] .tile {
    border-color: var(--amber-6);
    background: var(--amber-3);
    color: var(--amber-11);
  }
  [data-tone="error"] {
    border-color: var(--red-7);
  }
  [data-tone="error"] .tile {
    border-color: var(--red-6);
    background: var(--red-3);
    color: var(--red-11);
  }
  [data-tone="ok"] .hint {
    font-family: var(--font-mono);
    font-size: 0.72rem;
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
    .card,
    .tile,
    .glow {
      transition: none;
    }
  }
</style>
