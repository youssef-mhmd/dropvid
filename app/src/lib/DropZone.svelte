<!--
  The whole window is the drop target (PRD UI-1). Drag intent comes from the
  drag's types while hovering (UI-2/3); the engine validates on drop or paste
  (UI-4/5/6). Esc or leaving the window resets (UI-7). Every state has its own
  icon, text and border style, and is announced to screen readers (UI-8).

  Two layouts: with no downloads it is the whole page; with downloads it is a
  bar above the list, and a usable drag raises an overlay over the page so the
  target stays big.

  Look and "magnetic" pull inspired by dqnamo's Magnetic Drop Zone lab study
  (dqnamo.com/lab/magnetic-drop-zone): while a usable drag approaches, the card
  leans toward the pointer and a soft glow follows it.
-->
<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";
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
    pasteKey = "Ctrl+V",
    extra,
  }: {
    onlink?: (link: SupportedLink) => void;
    /** Smaller drop zone, used when the download list is showing. */
    compact?: boolean;
    /** Shortcut shown in the idle hint: "Ctrl+V" or "⌘V". */
    pasteKey?: string;
    /** Controls shown in the zone (the save-as defaults). */
    extra?: Snippet;
  } = $props();

  let phase = $state<Phase>({ name: "idle" });
  const v = $derived(view(phase));
  const intent = $derived(phase.name === "dragging" ? phase.intent : null);
  const tone = $derived(phase.name === "result" ? phase.tone : null);
  /** Compact layout: a usable drag covers the page with a big target. */
  const overlay = $derived(compact && intent !== null && acceptsDrop(intent));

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
    if (!card || !usable || compact) return releaseMagnet();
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
    const target = e.target instanceof Element ? e.target : null;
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

<section class="zone" aria-label="Drop zone" data-compact={compact || null}>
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
    <div class="tile"><Icon name={v.icon} size={compact ? 22 : 30} /></div>
    <p class="title">{v.title}</p>
    {#if phase.name === "idle"}
      <p class="hint">
        Drag it from your browser, or press <kbd>{pasteKey}</kbd>
      </p>
    {:else if v.hint}
      <p class="hint">{v.hint}</p>
    {/if}
    {#if extra}
      <div class="extra">{@render extra()}</div>
    {/if}
  </div>

  {#if overlay}
    <div class="overlay" data-intent={intent} aria-hidden="true">
      <div class="overlay-card">
        <div class="tile"><Icon name={v.icon} size={30} /></div>
        <p class="title">{v.title}</p>
        {#if v.hint}<p class="hint">{v.hint}</p>{/if}
      </div>
    </div>
  {/if}
</section>

<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
  {v.announce}
</div>

<style>
  .zone {
    container: zone / inline-size;
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .zone[data-compact] {
    flex: none;
  }

  /* One calm surface; the border style and tile say what a drag will do. */
  .card {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 18rem;
    box-sizing: border-box;
    padding: 40px 32px;
    overflow: hidden;
    text-align: center;
    border: 1.5px dashed var(--dash);
    border-radius: var(--radius-lg);
    background: var(--surface);
    transition:
      border-color 180ms var(--ease-out),
      background-color 180ms var(--ease-out);
    will-change: transform;
  }
  .extra {
    position: relative;
    margin-top: 28px;
  }

  /* Bar above the list: tile, two lines of text, the defaults on the right. */
  [data-compact] .card {
    display: grid;
    grid-template-columns: auto 1fr auto;
    grid-template-rows: auto auto;
    column-gap: 14px;
    min-height: 0;
    padding: 14px 16px;
    text-align: left;
    will-change: auto;
  }
  [data-compact] .card > .tile {
    grid-row: 1 / 3;
    width: 44px;
    height: 44px;
    border-radius: 12px;
  }
  [data-compact] .card > .title {
    margin: 0;
    align-self: end;
    font-size: 0.9375rem;
  }
  [data-compact] .card > .hint {
    margin: 0;
    align-self: start;
  }
  [data-compact] .extra {
    grid-column: 3;
    grid-row: 1 / 3;
    align-self: center;
    margin: 0;
  }
  /* Narrow page: the defaults go under the text. */
  @container zone (max-width: 680px) {
    [data-compact] .card {
      grid-template-columns: auto 1fr;
      grid-template-rows: auto auto auto;
    }
    [data-compact] .extra {
      grid-column: 2;
      grid-row: 3;
      margin-top: 12px;
    }
    [data-compact] .extra :global(.defaults) {
      justify-content: flex-start;
    }
  }

  /* Drag over the page with downloads showing. */
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    padding: 16px;
    background: color-mix(in srgb, var(--bg) 70%, transparent);
    backdrop-filter: blur(6px);
    animation: fade 140ms var(--ease-out);
    pointer-events: none;
  }
  .overlay-card {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--text-2);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--surface) 80%, transparent);
    text-align: center;
  }
  .overlay[data-intent="link-likely"] .overlay-card {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent-soft) 85%, transparent);
  }
  .overlay[data-intent="link-likely"] .tile {
    background: var(--accent);
    color: var(--on-accent);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .glow {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 180px;
    height: 180px;
    margin: -90px 0 0 -90px;
    border-radius: 50%;
    background: var(--accent-soft);
    filter: blur(36px);
    opacity: 0;
    transition: opacity 200ms;
    pointer-events: none;
  }
  [data-near] .glow {
    opacity: 1;
  }

  .tile {
    position: relative;
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    border-radius: 20px;
    background: var(--surface-2);
    color: var(--text-2);
    transition:
      background-color 180ms var(--ease-out),
      color 180ms var(--ease-out);
  }
  .title {
    position: relative;
    margin: 20px 0 0;
    font-size: 1.25rem;
    font-weight: 600;
    line-height: 1.25;
    letter-spacing: -0.016em;
    color: var(--text-1);
    overflow-wrap: anywhere;
  }
  .hint {
    position: relative;
    margin: 6px 0 0;
    font-size: 0.875rem;
    line-height: 1.5;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  kbd {
    display: inline-block;
    padding: 0 6px;
    border: 1px solid var(--border-strong);
    border-bottom-width: 2px;
    border-radius: 5px;
    background: var(--surface);
    font-family: inherit;
    font-size: 0.75rem;
    line-height: 1.5;
    color: var(--text-1);
  }

  /* Link drag: solid accent border, filled accent tile; deepens over the card. */
  .card[data-intent="link-likely"] {
    border: 1.5px solid var(--accent);
    background: color-mix(in srgb, var(--accent-soft) 60%, var(--surface));
  }
  .card[data-intent="link-likely"][data-over] {
    background: var(--accent-soft);
  }
  .card[data-intent="link-likely"] .tile {
    background: var(--accent);
    color: var(--on-accent);
  }
  /* Maybe a link: solid neutral border. */
  .card[data-intent="text-maybe-link"] {
    border: 1.5px solid var(--text-2);
  }
  .card[data-intent="text-maybe-link"] .tile {
    color: var(--text-1);
  }
  /* Not usable: stays dashed, muted text. */
  .card[data-intent="file"],
  .card[data-intent="unknown"] {
    border-color: var(--dash);
  }
  .card[data-intent="file"] .title,
  .card[data-intent="unknown"] .title {
    color: var(--text-2);
  }

  [data-tone="ok"] {
    border: 1.5px solid var(--success);
  }
  [data-tone="ok"] .tile {
    background: var(--success-soft);
    color: var(--success);
  }
  [data-tone="warn"] {
    border: 1.5px solid var(--warning);
  }
  [data-tone="warn"] .tile {
    background: var(--warning-soft);
    color: var(--warning);
  }
  [data-tone="error"] {
    border: 1.5px solid var(--danger);
  }
  [data-tone="error"] .tile {
    background: var(--danger-soft);
    color: var(--danger);
  }
  [data-tone="ok"] .hint {
    font-family: var(--font-mono);
    font-size: 0.75rem;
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
    .overlay {
      animation: none;
    }
  }
</style>
