<!--
  First launch: installs yt-dlp, FFmpeg and Deno from GitHub with visible progress
  (PRD EN-7, G5). Shown instead of the drop zone until the engine is ready.
-->
<script lang="ts">
  import BrandMark from "./BrandMark.svelte";
  import Icon from "./Icon.svelte";
  import { activityPercent, activityText } from "./engineStatus";
  import type { UpdateEvent } from "./engine";

  let {
    activity,
    error,
    onretry,
  }: {
    activity: UpdateEvent | null;
    /** Set when the install failed. */
    error: string | null;
    onretry: () => void;
  } = $props();

  const percent = $derived(activityPercent(activity));
  const line = $derived(
    error ?? (activity ? activityText(activity) : "Starting…"),
  );
</script>

<section
  class="setup"
  aria-labelledby="setup-title"
  data-error={error ? true : null}
>
  <div class="tile">
    {#if error}
      <Icon name="alert" size={32} />
    {:else}
      <BrandMark size={44} color="var(--on-accent)" />
    {/if}
  </div>
  <h1 id="setup-title">
    {error ? "Setup didn't finish" : "Setting up DropVid"}
  </h1>
  <p class="lead">
    DropVid downloads videos with yt-dlp, FFmpeg and Deno. It's fetching them
    from their official GitHub releases now. This only happens once.
  </p>

  {#if !error}
    <div
      class="bar"
      role="progressbar"
      aria-label="Engine install progress"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={percent ?? undefined}
      data-indeterminate={percent == null || null}
    >
      <div class="fill" style:width="{percent ?? 30}%"></div>
    </div>
  {/if}

  <p class="line" role="status" aria-live="polite">{line}</p>

  {#if error}
    <button onclick={onretry}><Icon name="retry" size={14} /> Try again</button>
  {/if}
</section>

<style>
  .setup {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 28px 24px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    text-align: center;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    border-radius: 20px;
    background: var(--accent);
    color: var(--on-accent);
  }
  [data-error] .tile {
    background: var(--danger-soft);
    color: var(--danger);
  }
  h1 {
    margin: 22px 0 0;
    font-size: 1.375rem;
    font-weight: 650;
    letter-spacing: -0.018em;
  }
  .lead {
    max-width: 28rem;
    margin: 8px 0 0;
    font-size: 0.9375rem;
    line-height: 1.55;
    color: var(--text-2);
  }
  .bar {
    width: 100%;
    max-width: 20rem;
    height: 6px;
    margin-top: 28px;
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
  .line {
    margin: 12px 0 0;
    font-size: 0.8125rem;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  [data-error] .line {
    color: var(--danger);
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    margin-top: 16px;
    padding: 0 14px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 0.8125rem;
    font-weight: 500;
    cursor: default;
  }
  button:hover {
    background: var(--accent-hover);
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
