<!--
  Settings (PRD §6.5): download folder, default quality/format, concurrent
  downloads, auto-start, theme; engine versions with "Check now" (EN-8) and
  "Open logs" (NF-7). Every change is saved at once.
-->
<script lang="ts">
  import ChoicePicker from "./ChoicePicker.svelte";
  import Icon from "./Icon.svelte";
  import { CONCURRENCY } from "./choice";
  import {
    choiceOf,
    type Choice,
    type Settings,
    type SettingsView,
    type Theme,
  } from "./engine";
  import { toolName, type EngineState } from "./engineStatus";

  let {
    settings,
    engine,
    checking,
    checkMessage,
    onchange,
    onpickdir,
    oncheck,
    onopenlogs,
    onclose,
  }: {
    settings: SettingsView;
    engine: EngineState;
    checking: boolean;
    checkMessage: string;
    onchange: (next: Settings) => void;
    onpickdir: () => void;
    oncheck: () => void;
    onopenlogs: () => void;
    onclose: () => void;
  } = $props();

  const THEMES: {
    value: Theme;
    label: string;
    icon: "monitor" | "sun" | "moon";
  }[] = [
    { value: "system", label: "System", icon: "monitor" },
    { value: "light", label: "Light", icon: "sun" },
    { value: "dark", label: "Dark", icon: "moon" },
  ];

  /** The stored settings, without the view-only field. */
  function base(): Settings {
    const s = settings;
    return {
      download_dir: s.download_dir,
      quality: s.quality,
      container: s.container,
      audio_format: s.audio_format,
      max_concurrent: s.max_concurrent,
      auto_start: s.auto_start,
      theme: s.theme,
    };
  }

  function set(patch: Partial<Settings>) {
    onchange({ ...base(), ...patch });
  }

  function setChoice(c: Choice) {
    set({
      quality: c.quality,
      container: c.container,
      audio_format: c.audioFormat,
    });
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onkeydown={onKeyDown} />

<section class="panel" aria-labelledby="settings-title">
  <header>
    <button class="back" onclick={onclose}>
      <Icon name="back" size={16} /> Back
    </button>
    <h1 id="settings-title">Settings</h1>
  </header>

  <h2>Downloads</h2>
  <div class="group">
    <div class="row">
      <div class="row-text">
        <span class="label">Save to</span>
        <span class="value" title={settings.effective_download_dir ?? ""}>
          {settings.effective_download_dir ?? "No folder found"}
        </span>
      </div>
      <div class="row-controls">
        {#if settings.download_dir}
          <button class="btn" onclick={() => set({ download_dir: null })}>
            Reset
          </button>
        {/if}
        <button class="btn" onclick={onpickdir}>Change…</button>
      </div>
    </div>
    <div class="row">
      <span class="label">Default quality</span>
      <div class="row-controls">
        <ChoicePicker value={choiceOf(settings)} onchange={setChoice} compact />
      </div>
    </div>
    <div class="row">
      <span class="label" id="concurrency-label">Downloads at once</span>
      <div
        class="segmented"
        role="radiogroup"
        aria-labelledby="concurrency-label"
      >
        {#each CONCURRENCY as n (n)}
          <label class:on={settings.max_concurrent === n}>
            <input
              type="radio"
              name="concurrency"
              value={n}
              checked={settings.max_concurrent === n}
              onchange={() => set({ max_concurrent: n })}
            />
            {n}
          </label>
        {/each}
      </div>
    </div>
    <label class="row">
      <span class="row-text">
        <span class="label">Start downloads right away</span>
        <span class="value">Off: pick quality on each card, then Start</span>
      </span>
      <input
        class="switch"
        type="checkbox"
        role="switch"
        checked={settings.auto_start}
        onchange={(e) => set({ auto_start: e.currentTarget.checked })}
      />
    </label>
  </div>

  <h2>Appearance</h2>
  <div class="group">
    <div class="row">
      <span class="label" id="theme-label">Theme</span>
      <div class="segmented" role="radiogroup" aria-labelledby="theme-label">
        {#each THEMES as t (t.value)}
          <label class:on={settings.theme === t.value}>
            <input
              type="radio"
              name="theme"
              value={t.value}
              checked={settings.theme === t.value}
              onchange={() => set({ theme: t.value })}
            />
            <Icon name={t.icon} size={14} />
            {t.label}
          </label>
        {/each}
      </div>
    </div>
  </div>

  <h2>Engine</h2>
  <div class="group">
    {#each engine.status?.tools ?? [] as t (t.tool)}
      <div class="row">
        <span class="label">{toolName(t.tool)}</span>
        <code class="value mono">{t.version ?? "not installed"}</code>
      </div>
    {/each}
    <div class="row">
      <span class="value status" role="status" aria-live="polite">
        {checkMessage || "Updates are checked before every download."}
      </span>
      <div class="row-controls">
        <button class="btn" onclick={onopenlogs}>
          <Icon name="logs" size={14} /> Logs
        </button>
        <button class="btn primary" onclick={oncheck} disabled={checking}>
          <Icon name={checking ? "spinner" : "retry"} size={14} />
          {checking ? "Checking…" : "Check now"}
        </button>
      </div>
    </div>
  </div>
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    margin: 0 -16px;
    padding: 0 16px 8px;
    overflow-y: auto;
    font-size: 0.8125rem;
  }
  header {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 36px;
    margin-bottom: 4px;
  }
  h1 {
    margin: 0;
    font-size: 0.9375rem;
    font-weight: 600;
    letter-spacing: -0.008em;
  }
  .back {
    position: absolute;
    left: -6px;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 28px;
    padding: 0 8px 0 4px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--accent-text);
    cursor: default;
  }
  .back:hover {
    background: var(--fill-hover);
  }
  h2 {
    margin: 16px 4px 6px;
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-2);
  }

  /* Grouped inset list. */
  .group {
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 12px;
    min-height: 44px;
    padding: 8px 12px;
    box-sizing: border-box;
  }
  .row + .row {
    border-top: 1px solid var(--border);
  }
  .row-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .row-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }
  .label {
    color: var(--text-1);
  }
  .value {
    color: var(--text-2);
    font-size: 0.75rem;
    overflow-wrap: anywhere;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .status {
    flex: 1;
    min-width: 10rem;
  }

  .btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    cursor: default;
  }
  .btn:hover {
    background: var(--surface-2);
  }
  .btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn.primary:hover {
    background: var(--accent-hover);
  }
  .btn:disabled {
    opacity: 0.65;
  }

  /* Segmented control over real radio buttons. */
  .segmented {
    display: inline-flex;
    padding: 2px;
    border-radius: 8px;
    background: var(--surface-2);
  }
  .segmented label {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 28px;
    height: 26px;
    padding: 0 10px;
    justify-content: center;
    border-radius: 6px;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
    transition:
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out);
  }
  .segmented label:hover {
    color: var(--text-1);
  }
  .segmented label.on {
    background: var(--surface);
    box-shadow: var(--shadow-md);
    color: var(--text-1);
    font-weight: 500;
  }
  .segmented input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
  }
  .segmented label:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  /* Switch on a native checkbox. */
  .switch {
    appearance: none;
    -webkit-appearance: none;
    position: relative;
    flex: none;
    width: 36px;
    height: 22px;
    margin: 0;
    border-radius: 999px;
    background: var(--switch-off);
    transition: background-color 180ms var(--ease-out);
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.25);
    transition: transform 180ms var(--ease-out);
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::after {
    transform: translateX(14px);
  }

  @media (prefers-reduced-motion: reduce) {
    .switch,
    .switch::after,
    .segmented label {
      transition: none;
    }
  }
</style>
