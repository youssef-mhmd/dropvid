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

  const THEMES: { value: Theme; label: string }[] = [
    { value: "system", label: "System" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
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
    <h1 id="settings-title">Settings</h1>
    <button class="close" onclick={onclose} aria-label="Close settings">
      <Icon name="x" size={14} />
    </button>
  </header>

  <div class="group">
    <h2>Downloads</h2>
    <div class="row column">
      <span class="label">Save to</span>
      <code class="path" title={settings.effective_download_dir ?? ""}>
        {settings.effective_download_dir ?? "No folder found"}
      </code>
      <div class="buttons">
        <button onclick={onpickdir}>
          <Icon name="folder" size={13} /> Change…
        </button>
        {#if settings.download_dir}
          <button onclick={() => set({ download_dir: null })}>
            Use Downloads folder
          </button>
        {/if}
      </div>
    </div>
    <div class="row pickers">
      <ChoicePicker value={choiceOf(settings)} onchange={setChoice} />
    </div>
    <label class="row">
      <span class="label">Downloads at once</span>
      <select
        value={settings.max_concurrent}
        onchange={(e) => set({ max_concurrent: Number(e.currentTarget.value) })}
      >
        {#each CONCURRENCY as n (n)}
          <option value={n}>{n}</option>
        {/each}
      </select>
    </label>
    <label class="row check">
      <input
        type="checkbox"
        checked={settings.auto_start}
        onchange={(e) => set({ auto_start: e.currentTarget.checked })}
      />
      <span>
        Start downloading as soon as a link is dropped
        <small>Off: choose quality and format on the card first</small>
      </span>
    </label>
  </div>

  <div class="group">
    <h2>Appearance</h2>
    <label class="row">
      <span class="label">Theme</span>
      <select
        value={settings.theme}
        onchange={(e) => set({ theme: e.currentTarget.value as Theme })}
      >
        {#each THEMES as t (t.value)}
          <option value={t.value}>{t.label}</option>
        {/each}
      </select>
    </label>
  </div>

  <div class="group">
    <h2>Engine</h2>
    <dl>
      {#each engine.status?.tools ?? [] as t (t.tool)}
        <dt>{toolName(t.tool)}</dt>
        <dd><code>{t.version ?? "not installed"}</code></dd>
      {/each}
    </dl>
    <div class="buttons">
      <button onclick={oncheck} disabled={checking}>
        <Icon name={checking ? "spinner" : "retry"} size={13} />
        {checking ? "Checking…" : "Check now"}
      </button>
      <button onclick={onopenlogs}>Open logs</button>
    </div>
    <p class="message" role="status" aria-live="polite">{checkMessage}</p>
  </div>
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px;
    border: 1px solid var(--gray-4);
    border-radius: 18px;
    background: var(--gray-1);
    font-size: 0.8rem;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-size: 1rem;
  }
  h2 {
    margin: 0 0 8px;
    font-family: var(--font-mono);
    font-size: 0.65rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--gray-11);
  }
  .group {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--gray-4);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .row.column {
    flex-direction: column;
    align-items: flex-start;
  }
  .row.pickers {
    flex-wrap: wrap;
    gap: 14px;
  }
  .row.check {
    align-items: flex-start;
  }
  .label {
    color: var(--gray-11);
  }
  small {
    display: block;
    color: var(--gray-11);
  }
  .path {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.72rem;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    margin: 0 0 10px;
  }
  dt {
    color: var(--gray-11);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  code {
    font-family: var(--font-mono);
  }
  .message {
    margin: 8px 0 0;
    min-height: 1em;
    color: var(--gray-11);
  }
  button,
  select {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border: 1px solid var(--gray-6);
    border-radius: 6px;
    background: var(--gray-1);
    color: var(--gray-12);
    font: inherit;
    font-size: 0.75rem;
  }
  button {
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  button:focus-visible,
  select:focus-visible,
  input:focus-visible {
    outline: 2px solid var(--blue-8);
    outline-offset: 1px;
  }
  .close {
    border: none;
    background: none;
    padding: 4px;
  }
</style>
