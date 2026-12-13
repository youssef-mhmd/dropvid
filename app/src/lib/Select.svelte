<!--
  Dropdown (listbox pattern). Replaces the native <select>, whose open list is
  drawn by the OS: square corners and the system accent colour. The list is
  moved to <body> so scroll containers and containment can't clip it.

  Keyboard: Enter/Space/Down/Up open it; arrows, Home/End and a typed first
  letter move; Enter/Space choose; Esc closes; Tab closes and moves on.
-->
<script lang="ts" generics="T extends string">
  import { onDestroy, tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    value,
    options,
    label,
    onchange,
  }: {
    value: T;
    options: { value: T; label: string; hint?: string }[];
    /** Accessible name, e.g. "Quality". */
    label: string;
    onchange: (value: T) => void;
  } = $props();

  const uid = Math.random().toString(36).slice(2, 8);
  const labelId = `sel-label-${uid}`;
  const buttonId = `sel-btn-${uid}`;
  const listId = `sel-list-${uid}`;

  let open = $state(false);
  let active = $state(0);
  let above = $state(false);
  let pos = $state({ top: 0, left: 0, minWidth: 0 });
  let button: HTMLButtonElement | undefined = $state();
  let list: HTMLUListElement | undefined = $state();

  const selectedIndex = $derived(
    Math.max(
      0,
      options.findIndex((o) => o.value === value),
    ),
  );
  const current = $derived(options[selectedIndex]);

  /** Moves the node to <body> while it exists. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  async function show() {
    if (!button) return;
    active = selectedIndex;
    open = true;
    await tick();
    place();
    list?.focus();
    list
      ?.querySelector(`[data-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }

  function place() {
    if (!button || !list) return;
    const r = button.getBoundingClientRect();
    const h = list.offsetHeight;
    const gap = 6;
    above = r.bottom + gap + h > window.innerHeight - 8 && r.top - gap - h > 8;
    pos = {
      top: above ? r.top - gap - h : r.bottom + gap,
      left: Math.min(r.left, window.innerWidth - list.offsetWidth - 8),
      minWidth: r.width,
    };
  }

  function close(focusButton = true) {
    if (!open) return;
    open = false;
    if (focusButton) button?.focus();
  }

  function choose(i: number) {
    const o = options[i];
    close();
    if (o && o.value !== value) onchange(o.value);
  }

  function move(i: number) {
    active = Math.min(options.length - 1, Math.max(0, i));
    list
      ?.querySelector(`[data-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }

  function onButtonKey(e: KeyboardEvent) {
    if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
      e.preventDefault();
      void show();
    }
  }

  function onListKey(e: KeyboardEvent) {
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        move(active + 1);
        break;
      case "ArrowUp":
        e.preventDefault();
        move(active - 1);
        break;
      case "Home":
        e.preventDefault();
        move(0);
        break;
      case "End":
        e.preventDefault();
        move(options.length - 1);
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        choose(active);
        break;
      case "Escape":
        e.preventDefault();
        e.stopPropagation();
        close();
        break;
      case "Tab":
        close(false);
        break;
      default:
        if (e.key.length === 1) {
          const k = e.key.toLowerCase();
          const n = options.length;
          for (let step = 1; step <= n; step++) {
            const i = (active + step) % n;
            if (options[i].label.toLowerCase().startsWith(k)) {
              move(i);
              break;
            }
          }
        }
    }
  }

  function onWindowPointer(e: PointerEvent) {
    if (!open) return;
    const t = e.target as Node;
    if (list?.contains(t) || button?.contains(t)) return;
    close(false);
  }

  function onWindowChange(e: Event) {
    // Scrolling inside the list is fine; anything else moves the anchor.
    if (open && !(e.target instanceof Node && list?.contains(e.target)))
      close(false);
  }

  onDestroy(() => (open = false));
</script>

<svelte:window
  onpointerdown={onWindowPointer}
  onresize={onWindowChange}
  onscrollcapture={onWindowChange}
/>

<span class="sr-only" id={labelId}>{label}</span>
<button
  bind:this={button}
  id={buttonId}
  class="trigger"
  class:open
  type="button"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={open ? listId : undefined}
  aria-labelledby="{labelId} {buttonId}"
  onclick={() => (open ? close() : void show())}
  onkeydown={onButtonKey}
>
  <span class="value">{current?.label}</span>
  <Icon name="chevron-down" size={14} />
</button>

{#if open}
  <ul
    use:portal
    bind:this={list}
    id={listId}
    class="list"
    class:above
    role="listbox"
    tabindex="-1"
    aria-labelledby={labelId}
    aria-activedescendant="{listId}-{active}"
    style:top="{pos.top}px"
    style:left="{pos.left}px"
    style:min-width="{pos.minWidth}px"
    onkeydown={onListKey}
  >
    {#each options as o, i (o.value)}
      <!-- Keys are handled on the listbox (aria-activedescendant pattern). -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="{listId}-{i}"
        data-index={i}
        role="option"
        aria-selected={o.value === value}
        class:active={i === active}
        onpointermove={() => (active = i)}
        onclick={() => choose(i)}
      >
        <span class="check" aria-hidden="true">
          {#if o.value === value}<Icon name="checkmark" size={14} />{/if}
        </span>
        <span class="option-label">{o.label}</span>
        {#if o.hint}<span class="hint">{o.hint}</span>{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 9px 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: 999px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    font-weight: 500;
    white-space: nowrap;
    cursor: default;
    transition:
      background-color 120ms,
      border-color 120ms;
  }
  .trigger :global(.icon) {
    color: var(--text-2);
    transition: transform 180ms var(--ease-out);
  }
  .trigger:hover {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .trigger.open {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .trigger.open :global(.icon) {
    transform: rotate(180deg);
    color: var(--accent-text);
  }

  .list {
    position: fixed;
    z-index: 1000;
    max-height: min(320px, 60vh);
    margin: 0;
    padding: 4px;
    overflow-y: auto;
    list-style: none;
    box-sizing: border-box;
    border: 1px solid var(--border-strong);
    border-radius: 12px;
    background: var(--surface);
    box-shadow:
      0 1px 2px rgb(0 0 0 / 0.06),
      0 12px 32px -8px rgb(0 0 0 / 0.28);
    color: var(--text-1);
    font-size: 0.8125rem;
    transform-origin: top left;
    animation: pop 140ms var(--ease-out);
  }
  .list.above {
    transform-origin: bottom left;
  }
  .list:focus {
    outline: none;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 12px 0 6px;
    border-radius: 8px;
    white-space: nowrap;
    cursor: default;
  }
  li.active {
    background: var(--accent-soft);
  }
  li[aria-selected="true"] {
    font-weight: 600;
  }
  .check {
    display: grid;
    place-items: center;
    width: 16px;
    color: var(--accent-text);
  }
  .option-label {
    flex: 1;
  }
  .hint {
    margin-left: 16px;
    color: var(--text-2);
    font-size: 0.75rem;
    font-weight: 400;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }

  @media (prefers-reduced-motion: reduce) {
    .list {
      animation: none;
    }
    .trigger :global(.icon) {
      transition: none;
    }
  }
</style>
