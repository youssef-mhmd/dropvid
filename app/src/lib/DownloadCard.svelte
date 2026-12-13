<!--
  One download: thumbnail, title, duration, progress, then "Open file" /
  "Show in folder" when done (PRD DL-1, DL-3, DL-7, DL-8). State is shown with
  text and icons, not color alone (UI-8).
-->
<script lang="ts">
  import ChoicePicker from "./ChoicePicker.svelte";
  import Icon from "./Icon.svelte";
  import type { Choice } from "./engine";
  import {
    barPercent,
    formatDuration,
    statusLine,
    title,
    type Item,
  } from "./downloads";

  let {
    item,
    oncancel,
    onopen,
    onreveal,
    ondismiss,
    onretry,
    onstart,
    onchoice,
  }: {
    item: Item;
    oncancel: () => void;
    onopen: () => void;
    onreveal: () => void;
    ondismiss: () => void;
    onretry: () => void;
    /** Pending items (auto-start off). */
    onstart: () => void;
    onchoice: (choice: Choice) => void;
  } = $props();

  const percent = $derived(barPercent(item));
  const duration = $derived(
    item.info?.duration != null ? formatDuration(item.info.duration) : "",
  );
  let thumbFailed = $state(false);
  let showDetails = $state(false);
</script>

<li class="item" data-state={item.state}>
  <div class="thumb">
    {#if item.info?.thumbnail && !thumbFailed}
      <img
        src={item.info.thumbnail}
        alt=""
        referrerpolicy="no-referrer"
        onerror={() => (thumbFailed = true)}
      />
    {:else}
      <Icon name="film" size={20} />
    {/if}
    {#if duration}<span class="duration">{duration}</span>{/if}
  </div>

  <div class="body">
    <p class="title" title={title(item)}>{title(item)}</p>
    <p class="status">
      {#if item.state === "done"}<Icon name="check" size={13} />{/if}
      {#if item.state === "failed"}<Icon name="alert" size={13} />{/if}
      <span>{statusLine(item)}</span>
    </p>

    {#if item.state === "active"}
      <div
        class="bar"
        role="progressbar"
        aria-label="Download progress"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={percent ?? undefined}
        data-indeterminate={percent == null || null}
      >
        <div class="fill" style:width="{percent ?? 30}%"></div>
      </div>
    {/if}

    {#if item.state === "failed" && item.failure?.details}
      <button class="link" onclick={() => (showDetails = !showDetails)}>
        {showDetails ? "Hide details" : "Details"}
      </button>
      {#if showDetails}
        <pre class="details">{item.failure.details}</pre>
      {/if}
    {/if}

    {#if item.state === "pending" && item.choice}
      <div class="choice">
        <ChoicePicker value={item.choice} onchange={onchoice} />
      </div>
    {/if}

    <div class="actions">
      {#if item.state === "pending"}
        <button class="primary" onclick={onstart}>
          <Icon name="download" size={13} /> Start
        </button>
      {:else if item.state === "active"}
        <button onclick={oncancel}><Icon name="x" size={13} /> Cancel</button>
      {:else if item.state === "done"}
        <button class="primary" onclick={onopen}>
          <Icon name="play" size={13} /> Open file
        </button>
        <button onclick={onreveal}>
          <Icon name="folder" size={13} /> Show in folder
        </button>
      {:else}
        <button onclick={onretry}><Icon name="retry" size={13} /> Retry</button>
      {/if}
    </div>
  </div>

  {#if item.state !== "active"}
    <button
      class="dismiss"
      aria-label="Remove from list"
      title="Remove from list"
      onclick={ondismiss}
    >
      <Icon name="x" size={12} />
    </button>
  {/if}
</li>

<style>
  .item {
    position: relative;
    display: flex;
    gap: 12px;
    padding: 10px;
    border: 1px solid var(--gray-4);
    border-radius: 12px;
    background: var(--gray-2);
    list-style: none;
  }
  .item[data-state="failed"] {
    border-color: var(--red-6);
  }
  .item[data-state="done"] {
    border-color: var(--green-6);
  }

  .thumb {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 96px;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: 8px;
    background: var(--gray-4);
    color: var(--gray-10);
    align-self: flex-start;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .duration {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 0 4px;
    border-radius: 4px;
    background: rgb(0 0 0 / 0.75);
    color: #fff;
    font-family: var(--font-mono);
    font-size: 0.62rem;
    line-height: 1.5;
  }

  .body {
    flex: 1;
    min-width: 0;
    padding-right: 18px;
  }
  .title {
    margin: 0;
    font-size: 0.82rem;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 2px 0 0;
    font-size: 0.72rem;
    color: var(--gray-11);
    font-variant-numeric: tabular-nums;
  }
  .status span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  [data-state="done"] .status {
    color: var(--green-11);
  }
  [data-state="failed"] .status {
    color: var(--red-11);
  }

  .bar {
    position: relative;
    height: 4px;
    margin-top: 8px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--gray-4);
  }
  .fill {
    height: 100%;
    border-radius: 2px;
    background: var(--blue-8);
    transition: width 120ms linear;
  }
  [data-indeterminate] .fill {
    animation: slide 1.2s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }

  .choice {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 8px;
    font-size: 0.72rem;
    color: var(--gray-11);
  }
  .item[data-state="pending"] {
    border-style: dashed;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border: 1px solid var(--gray-6);
    border-radius: 6px;
    background: var(--gray-1);
    color: var(--gray-12);
    font: inherit;
    font-size: 0.72rem;
    cursor: pointer;
  }
  button:hover {
    border-color: var(--gray-8);
  }
  button:focus-visible {
    outline: 2px solid var(--blue-8);
    outline-offset: 1px;
  }
  button.primary {
    border-color: var(--blue-7);
    background: var(--blue-3);
    color: var(--blue-11);
  }
  button.link {
    padding: 0;
    margin-top: 4px;
    border: none;
    background: none;
    color: var(--gray-11);
    text-decoration: underline;
  }
  .dismiss {
    position: absolute;
    top: 6px;
    right: 6px;
    padding: 3px;
    border: none;
    background: none;
    color: var(--gray-10);
  }
  .details {
    max-height: 8rem;
    margin: 6px 0 0;
    padding: 6px;
    overflow: auto;
    border-radius: 6px;
    background: var(--gray-3);
    font-family: var(--font-mono);
    font-size: 0.65rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  @media (prefers-reduced-motion: reduce) {
    [data-indeterminate] .fill {
      animation: none;
    }
    .fill {
      transition: none;
    }
  }
</style>
