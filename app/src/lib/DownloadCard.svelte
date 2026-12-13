<!--
  One download row: thumbnail, title, duration, progress, then "Open" /
  "Show in folder" when done (PRD DL-1, DL-3, DL-7, DL-8). State is shown with
  text and icons, not color alone (UI-8).
-->
<script lang="ts">
  import ChoicePicker from "./ChoicePicker.svelte";
  import Icon from "./Icon.svelte";
  import type { Icon as IconName } from "./drag/dropzone";
  import type { Choice, Stage } from "./engine";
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
  const channel = $derived(
    item.info?.channel?.trim() || item.info?.uploader?.trim() || "",
  );
  const STAGE_ICONS: Record<Stage, IconName> = {
    queued: "clock",
    checking_updates: "spinner",
    fetching_info: "spinner",
    downloading_video: "download",
    downloading_audio: "music",
    downloading: "download",
    merging: "layers",
    converting: "music",
    processing: "wrench",
  };
  /** A small icon in front of the status line, per state and stage. */
  const statusIcon = $derived.by((): IconName | null => {
    switch (item.state) {
      case "done":
        return "check";
      case "failed":
        return "alert";
      case "cancelled":
        return "block";
      case "pending":
        return "pointer";
      case "active":
        return STAGE_ICONS[item.stage];
    }
  });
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
      <Icon name="film" size={22} />
    {/if}
    {#if duration}<span class="duration">{duration}</span>{/if}
  </div>

  <div class="body">
    <p class="title" title={title(item)}>{title(item)}</p>
    {#if channel}<p class="channel">
        <Icon name="channel" size={13} />{channel}
      </p>{/if}
    <p class="status">
      {#if statusIcon}<Icon name={statusIcon} size={14} />{/if}
      <span title={statusLine(item)}>{statusLine(item)}</span>
    </p>

    {#if item.state === "active" && item.stage !== "queued"}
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
      <button
        class="link"
        aria-expanded={showDetails}
        onclick={() => (showDetails = !showDetails)}
      >
        {showDetails ? "Hide details" : "Show details"}
      </button>
      {#if showDetails}
        <pre class="details">{item.failure.details}</pre>
      {/if}
    {/if}
  </div>

  <div class="side">
    {#if item.state === "pending" && item.choice}
      <ChoicePicker value={item.choice} onchange={onchoice} />
    {/if}
    {#if item.state === "pending"}
      <button class="btn primary" onclick={onstart}>
        <Icon name="download" size={14} /> Start
      </button>
    {:else if item.state === "active"}
      <button class="btn" onclick={oncancel}>
        <Icon name="x" size={14} /> Cancel
      </button>
    {:else if item.state === "done"}
      <button class="btn" onclick={onreveal}>
        <Icon name="folder" size={14} /> Show in folder
      </button>
      <button class="btn primary" onclick={onopen}>
        <Icon name="play" size={14} /> Open
      </button>
    {:else}
      <button class="btn" onclick={onretry}>
        <Icon name="retry" size={14} /> Retry
      </button>
    {/if}
    {#if item.state !== "active"}
      <button
        class="dismiss"
        aria-label="Remove from list"
        title="Remove from list"
        onclick={ondismiss}
      >
        <Icon name="x" size={16} />
      </button>
    {/if}
  </div>
</li>

<style>
  /* A row in the list: thumbnail, text, actions on the right. When the list is
     narrow the actions move under the text (container query on .list). */
  .item {
    display: grid;
    grid-template-columns: 160px minmax(0, 1fr) auto;
    grid-template-areas: "thumb body side";
    align-items: center;
    column-gap: 16px;
    padding: 12px 14px 12px 12px;
    animation: enter 220ms var(--ease-out);
    transition: background-color 120ms;
  }
  .item:hover {
    background: var(--fill-hover);
  }
  @container list (max-width: 620px) {
    .item {
      grid-template-columns: 128px minmax(0, 1fr);
      grid-template-areas:
        "thumb body"
        "thumb side";
      row-gap: 10px;
    }
    .side {
      justify-self: start;
    }
  }
  @keyframes enter {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  .thumb {
    grid-area: thumb;
    position: relative;
    display: grid;
    place-items: center;
    align-self: start;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .duration {
    position: absolute;
    right: 5px;
    bottom: 5px;
    padding: 0 5px;
    border-radius: 4px;
    background: rgb(0 0 0 / 0.72);
    color: #fff;
    font-size: 0.6875rem;
    font-weight: 500;
    line-height: 1.5;
    font-variant-numeric: tabular-nums;
  }

  .body {
    grid-area: body;
    min-width: 0;
  }
  .title {
    margin: 0;
    font-size: 0.875rem;
    font-weight: 600;
    line-height: 1.35;
    color: var(--text-1);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .channel {
    display: flex;
    align-items: center;
    gap: 5px;
    margin: 2px 0 0;
    font-size: 0.8125rem;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 6px 0 0;
    font-size: 0.8125rem;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .status span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  [data-state="done"] .status {
    color: var(--success);
  }
  [data-state="failed"] .status {
    color: var(--danger);
  }
  [data-state="failed"] .status span {
    white-space: normal;
  }

  .bar {
    position: relative;
    max-width: 32rem;
    height: 4px;
    margin-top: 8px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--surface-2);
  }
  .fill {
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    transition: width 160ms linear;
  }
  [data-indeterminate] .fill {
    animation: slide 1.3s var(--ease-out) infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }

  .side {
    grid-area: side;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    font-size: 0.8125rem;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    font-weight: 500;
    white-space: nowrap;
    cursor: default;
    transition: background-color 120ms;
  }
  .btn:hover {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }
  .btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn.primary:hover {
    background: var(--accent-hover);
  }
  .link {
    margin-top: 4px;
    padding: 0;
    border: none;
    background: none;
    color: var(--accent-text);
    font-size: 0.8125rem;
    cursor: default;
  }
  .link:hover {
    text-decoration: underline;
  }
  .dismiss {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-2);
  }
  .dismiss:hover {
    background: var(--fill-press);
    color: var(--text-1);
  }
  .details {
    max-height: 8rem;
    margin: 6px 0 0;
    padding: 8px;
    overflow: auto;
    border-radius: 6px;
    background: var(--surface-2);
    font-family: var(--font-mono);
    font-size: 0.75rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  @media (prefers-reduced-motion: reduce) {
    .item {
      animation: none;
    }
    [data-indeterminate] .fill {
      animation: none;
    }
    .fill {
      transition: none;
    }
  }
</style>
