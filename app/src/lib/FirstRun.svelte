<!--
  First launch: installs yt-dlp and FFmpeg from GitHub with visible progress
  (PRD EN-7, G5). Shown instead of the drop zone until the engine is ready.
-->
<script lang="ts">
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
    <Icon name={error ? "alert" : "download"} />
  </div>
  <h1 id="setup-title">
    {error ? "Setup didn't finish" : "Setting up DropVid"}
  </h1>
  <p class="lead">
    DropVid downloads videos with yt-dlp and FFmpeg. It's fetching them from
    their official GitHub releases now. This only happens once.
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
    padding: 24px;
    border: 1px solid var(--gray-4);
    border-radius: 18px;
    background: var(--gray-1);
    text-align: center;
  }
  .tile {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    border: 1px solid var(--blue-6);
    border-radius: 12px;
    background: var(--blue-3);
    color: var(--blue-11);
  }
  [data-error] .tile {
    border-color: var(--red-6);
    background: var(--red-3);
    color: var(--red-11);
  }
  h1 {
    margin: 16px 0 0;
    font-size: 1rem;
  }
  .lead {
    max-width: 22rem;
    margin: 6px 0 0;
    font-size: 0.8rem;
    line-height: 1.6;
    color: var(--gray-11);
  }
  .bar {
    width: 100%;
    max-width: 18rem;
    height: 6px;
    margin-top: 20px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--gray-4);
  }
  .fill {
    height: 100%;
    border-radius: 3px;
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
  .line {
    margin: 10px 0 0;
    font-family: var(--font-mono);
    font-size: 0.7rem;
    color: var(--gray-11);
    font-variant-numeric: tabular-nums;
  }
  [data-error] .line {
    color: var(--red-11);
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 16px;
    padding: 6px 12px;
    border: 1px solid var(--blue-7);
    border-radius: 8px;
    background: var(--blue-3);
    color: var(--blue-11);
    font: inherit;
    font-size: 0.8rem;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--blue-8);
    outline-offset: 1px;
  }
  @media (prefers-reduced-motion: reduce) {
    [data-indeterminate] .fill {
      animation: none;
    }
  }
</style>
