<!--
  Settings (PRD §6.5): video and audio folders, default quality/format,
  auto-start, theme; DropVid's own updates (EN-11); engine versions with
  "Check now" (EN-8) and "Open logs" (NF-7). Every change is saved at once.
  Concurrency is fixed at 5 (DL-6). Each row leads with a small icon tile.
-->
<script lang="ts">
  import ChoicePicker from "./ChoicePicker.svelte";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  import { readyVersion, updateBusy, updateLine } from "./appUpdate";
  import {
    choiceOf,
    type AppUpdateStatus,
    type Choice,
    type FolderKind,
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
    appUpdate,
    onchange,
    onpickdir,
    oncheck,
    onopenlogs,
    onappcheck,
    onappinstall,
    onclose,
  }: {
    settings: SettingsView;
    engine: EngineState;
    checking: boolean;
    checkMessage: string;
    /** DropVid's own update (EN-11); null outside the app. */
    appUpdate: AppUpdateStatus | null;
    onchange: (next: Settings) => void;
    onpickdir: (kind: FolderKind) => void;
    oncheck: () => void;
    onopenlogs: () => void;
    onappcheck: () => void;
    onappinstall: () => void;
    onclose: () => void;
  } = $props();

  const ready = $derived(readyVersion(appUpdate));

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
      audio_dir: s.audio_dir,
      quality: s.quality,
      container: s.container,
      audio_format: s.audio_format,
      auto_start: s.auto_start,
      theme: s.theme,
      auto_update: s.auto_update,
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
  <div class="inner">
    <header>
      <h1 id="settings-title">Settings</h1>
      <p class="sub">Changes are saved as you make them.</p>
    </header>

    <h2>Downloads</h2>
    <div class="group">
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="film" size={17} />
        </span>
        <div class="row-text">
          <span class="label">Videos folder</span>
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
          <button class="btn" onclick={() => onpickdir("video")}>
            <Icon name="folder" size={15} /> Change…
          </button>
        </div>
      </div>
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="music" size={17} />
        </span>
        <div class="row-text">
          <span class="label">Audio folder</span>
          <span class="value" title={settings.effective_audio_dir ?? ""}>
            {#if settings.audio_dir}
              {settings.audio_dir}
            {:else}
              Same as videos
            {/if}
          </span>
        </div>
        <div class="row-controls">
          {#if settings.audio_dir}
            <button class="btn" onclick={() => set({ audio_dir: null })}>
              Reset
            </button>
          {/if}
          <button class="btn" onclick={() => onpickdir("audio")}>
            <Icon name="folder" size={15} /> Change…
          </button>
        </div>
      </div>
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="layers" size={17} />
        </span>
        <div class="row-text">
          <span class="label">Default quality</span>
          <span class="value">For new links; each download can change it.</span>
        </div>
        <div class="row-controls">
          <ChoicePicker value={choiceOf(settings)} onchange={setChoice} />
        </div>
      </div>
      <label class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="zap" size={17} />
        </span>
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
    <p class="note">
      <Icon name="clock" size={14} /> Up to 5 downloads run at once; the rest wait
      their turn.
    </p>

    <h2>Appearance</h2>
    <div class="group">
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="palette" size={17} />
        </span>
        <span class="label grow">Theme</span>
        <Segmented
          label="Theme"
          name="theme"
          value={settings.theme}
          options={THEMES}
          onchange={(t) => set({ theme: t })}
        />
      </div>
    </div>

    <h2>DropVid updates</h2>
    <div class="group">
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="update" size={17} />
        </span>
        <div class="row-text">
          <span class="label">Version {appUpdate?.current ?? "—"}</span>
          <span
            class="value"
            class:warn={appUpdate?.state === "failed"}
            role="status"
            aria-live="polite"
          >
            {updateLine(appUpdate)}
          </span>
        </div>
        <div class="row-controls">
          {#if ready}
            <button class="btn primary" onclick={onappinstall}>
              <Icon name="retry" size={15} /> Restart to update
            </button>
          {:else}
            <button
              class="btn"
              onclick={onappcheck}
              disabled={updateBusy(appUpdate) || appUpdate === null}
            >
              <Icon
                name={updateBusy(appUpdate) ? "spinner" : "retry"}
                size={15}
              />
              Check for updates
            </button>
          {/if}
        </div>
      </div>
      <label class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="download" size={17} />
        </span>
        <span class="row-text">
          <span class="label">Update DropVid automatically</span>
          <span class="value">
            Downloads new releases from GitHub; you choose when to restart
          </span>
        </span>
        <input
          class="switch"
          type="checkbox"
          role="switch"
          checked={settings.auto_update}
          onchange={(e) => set({ auto_update: e.currentTarget.checked })}
        />
      </label>
    </div>

    <h2>Engine</h2>
    <div class="group">
      {#each engine.status?.tools ?? [] as t (t.tool)}
        <div class="row">
          <span class="ico" aria-hidden="true">
            <Icon name="wrench" size={17} />
          </span>
          <span class="label grow">{toolName(t.tool)}</span>
          <code class="value mono">{t.version ?? "not installed"}</code>
        </div>
      {/each}
      <div class="row">
        <span class="ico" aria-hidden="true">
          <Icon name="info" size={17} />
        </span>
        <span class="value status" role="status" aria-live="polite">
          {checkMessage || "Updates are checked before every download."}
        </span>
        <div class="row-controls">
          <button class="btn" onclick={onopenlogs}>
            <Icon name="logs" size={15} /> Logs
          </button>
          <button class="btn primary" onclick={oncheck} disabled={checking}>
            <Icon name={checking ? "spinner" : "retry"} size={15} />
            {checking ? "Checking…" : "Check now"}
          </button>
        </div>
      </div>
    </div>
  </div>
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    padding: var(--page-pad-y) var(--page-pad-x) 40px;
    overflow-y: auto;
    font-size: 0.875rem;
  }
  /* Same column as the downloads page, so switching pages doesn't jump. */
  .inner {
    max-width: var(--page-max);
    margin: 0 auto;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 2px 0;
    color: var(--text-2);
    font-size: 0.8125rem;
  }
  header {
    margin-bottom: 8px;
  }
  h1 {
    margin: 0;
    font-size: 1.625rem;
    font-weight: 650;
    line-height: 1.2;
    letter-spacing: -0.02em;
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-2);
  }
  h2 {
    margin: 24px 2px 8px;
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--text-1);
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
    min-height: 56px;
    padding: 10px 16px;
    box-sizing: border-box;
  }
  .row + .row {
    border-top: 1px solid var(--border);
  }
  /* Leading icon tile: tangerine on soft tangerine. */
  .ico {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .grow {
    flex: 1;
  }
  .warn {
    color: var(--warning);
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
    font-size: 0.8125rem;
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
    height: 30px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    color: var(--text-1);
    font-size: 0.8125rem;
    cursor: default;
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
  .btn:disabled {
    opacity: 0.65;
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
    .switch::after {
      transition: none;
    }
  }
</style>
