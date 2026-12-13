/** Typed wrappers around the Tauri commands in `src-tauri/src/lib.rs`. */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type MediaKind =
  "video" | "playlist" | "channel" | "live" | "not_a_video";

export type CollectionKind = "playlist" | "channel";
/** A channel's lists (DL-10). */
export type ChannelTab = "videos" | "shorts" | "streams";

/** Mirrors `dropvid_engine::providers::Validation` + its message. */
export type Validation =
  | {
      result: "supported";
      provider: string;
      provider_name: string;
      url: string;
      message: string;
    }
  | {
      result: "collection";
      provider: string;
      provider_name: string;
      kind: CollectionKind;
      /** Playlist page, or the channel's home. */
      url: string;
      /** The channel tab the link pointed at. */
      tab: ChannelTab | null;
      message: string;
    }
  | { result: "unsupported_site"; host: string; message: string }
  | {
      result: "unsupported_kind";
      provider_name: string;
      kind: MediaKind;
      message: string;
    }
  | { result: "not_a_link"; message: string };

export type SupportedLink = Extract<Validation, { result: "supported" }>;
export type CollectionLink = Extract<Validation, { result: "collection" }>;

export function validateUrl(text: string): Promise<Validation> {
  return invoke<Validation>("validate_url", { text });
}

export type AppInfo = {
  app: string;
  engine: string;
  /** `windows`, `macos` or `linux`. */
  os: string;
};

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

// ---- Engine status and updates (src-tauri/src/updates.rs) ----

export type ToolId = "yt-dlp" | "ffmpeg" | "deno";

/** Mirrors `dropvid_engine::updater::EngineStatus`. */
export type EngineStatus = {
  ready: boolean;
  tools: { tool: ToolId; version: string | null }[];
};

/** Mirrors `ToolOutcome` (flattened into `ToolReport`). */
export type ToolReport = { tool: ToolId } & (
  | { status: "up_to_date"; version: string }
  | { status: "updated"; from: string | null; to: string }
  | { status: "check_failed"; version: string; reason: string }
  | { status: "update_failed"; version: string; reason: string }
);

export type UpdateReport = { tools: ToolReport[] };

/** Mirrors `dropvid_engine::updater::UpdateEvent`. */
export type UpdateEvent =
  | { kind: "checking"; tool: ToolId }
  | {
      kind: "downloading";
      tool: ToolId;
      asset: string;
      downloaded: number;
      total: number | null;
    }
  | { kind: "installing"; tool: ToolId }
  | ({ kind: "finished" } & ToolReport);

/** Payload of `engine://status`. */
export type EngineEvent =
  | { type: "activity"; event: UpdateEvent }
  | { type: "report"; report: UpdateReport; status: EngineStatus };

export function engineStatus(): Promise<EngineStatus> {
  return invoke<EngineStatus>("engine_status");
}

/** Checks GitHub and installs updates. Rejects with a message string. */
export function engineUpdate(): Promise<UpdateReport> {
  return invoke<UpdateReport>("engine_update");
}

export function onEngineEvent(
  handler: (e: EngineEvent) => void,
): Promise<UnlistenFn> {
  return listen<EngineEvent>("engine://status", (e) => handler(e.payload));
}

// ---- Downloads (src-tauri/src/downloads.rs) ----

export type Quality =
  "best" | "2160p" | "1440p" | "1080p" | "720p" | "480p" | "360p" | "audio";
/** Video file format. MP4 falls back to MKV only if the streams can't fit (DL-4). */
export type Container = "mp4" | "mkv";
/** Audio-only file format. */
export type AudioFormat = "m4a" | "mp3";

export type Stage =
  | "queued"
  | "checking_updates"
  | "fetching_info"
  | "downloading_video"
  | "downloading_audio"
  | "downloading"
  | "merging"
  | "converting"
  | "processing";

/** Mirrors `dropvid_engine::jobs::Progress`. */
export type Progress = {
  stage: Stage;
  percent: number | null;
  downloaded_bytes: number;
  total_bytes: number | null;
  /** Bytes per second. */
  speed: number | null;
  /** Seconds. */
  eta: number | null;
};

/** Mirrors `dropvid_engine::jobs::VideoInfo` (fields the UI uses). */
export type VideoInfo = {
  id?: string | null;
  title?: string | null;
  /** Seconds. */
  duration?: number | null;
  thumbnail?: string | null;
  uploader?: string | null;
  channel?: string | null;
};

export type Failure = {
  kind: "engine_unavailable" | "unsupported" | "download" | "file_system";
  message: string;
  details: string | null;
};

/** `download://*` events, tagged here by event name. */
export type DownloadEvent =
  | { type: "progress"; id: number; stage: Stage; progress: Progress | null }
  | { type: "info"; id: number; info: VideoInfo }
  | { type: "done"; id: number; path: string }
  | { type: "error"; id: number; failure: Failure }
  | { type: "cancelled"; id: number };

export type Started = { id: number; url: string; output_dir: string };

export type Choice = {
  quality: Quality;
  container: Container;
  audioFormat: AudioFormat;
};

/** A choice for one download, optionally into a folder of the output folder. */
export type StartChoice = Choice & { subfolder?: string | null };

/**
 * Queues a download into the folder from Settings. `choice` overrides the saved
 * quality and formats for this one download. Rejects with a message string.
 */
export function startDownload(
  text: string,
  choice?: StartChoice,
): Promise<Started> {
  return invoke<Started>("start_download", {
    text,
    choice: choice
      ? {
          quality: choice.quality,
          container: choice.container,
          audio_format: choice.audioFormat,
          subfolder: choice.subfolder ?? null,
        }
      : null,
  });
}

export function cancelDownload(id: number): Promise<void> {
  return invoke("cancel_download", { id });
}

export function openFile(id: number): Promise<void> {
  return invoke("open_file", { id });
}

export function showInFolder(id: number): Promise<void> {
  return invoke("show_in_folder", { id });
}

/** Subscribes to every `download://*` event; resolves to one unlisten function. */
export async function onDownloadEvent(
  handler: (e: DownloadEvent) => void,
): Promise<UnlistenFn> {
  const types = ["progress", "info", "done", "error", "cancelled"] as const;
  const unlisten = await Promise.all(
    types.map((type) =>
      listen<Omit<DownloadEvent, "type">>(`download://${type}`, (e) =>
        handler({ type, ...e.payload } as DownloadEvent),
      ),
    ),
  );
  return () => unlisten.forEach((u) => u());
}

// ---- Playlists and channels (src-tauri/src/browse.rs, DL-9, DL-10) ----

/** Mirrors `dropvid_engine::collections::CollectionInfo`. */
export type CollectionInfo = {
  kind: CollectionKind;
  title: string | null;
  channel: string | null;
  count: number | null;
  thumbnail: string | null;
};

/** Mirrors `dropvid_engine::collections::Entry`. */
export type Entry = {
  id: string | null;
  /** Canonical video link, ready for `startDownload`. */
  url: string;
  title: string | null;
  /** Seconds. */
  duration: number | null;
  thumbnail: string | null;
  channel: string | null;
  view_count: number | null;
};

/** Mirrors `dropvid_engine::collections::Page`. */
export type CollectionPage = {
  info: CollectionInfo;
  entries: Entry[];
  /** 1-based position of the first entry. */
  start: number;
  has_more: boolean;
  /** Entries on this page left out: private, deleted, members-only, live… */
  hidden: number;
};

/**
 * One page of a playlist or channel. Rejects with an Error whose message is
 * the engine's plain-language failure.
 */
export async function listCollection(
  url: string,
  opts: { tab?: ChannelTab | null; start?: number; count?: number } = {},
): Promise<CollectionPage> {
  try {
    return await invoke<CollectionPage>("list_collection", {
      text: url,
      tab: opts.tab ?? null,
      start: opts.start ?? 1,
      count: opts.count ?? null,
    });
  } catch (err) {
    const failure = err as Partial<Failure> | string;
    throw new Error(
      typeof failure === "string"
        ? failure
        : (failure.message ?? "Couldn't list the videos"),
    );
  }
}

// ---- Settings (src-tauri/src/settings.rs, PRD §6.5) ----

export type Theme = "system" | "light" | "dark";

/** Mirrors `dropvid_engine::Settings`. */
export type Settings = {
  /** Videos; null = the OS Downloads folder. */
  download_dir: string | null;
  /** Audio-only downloads; null = the video folder. */
  audio_dir: string | null;
  quality: Quality;
  container: Container;
  audio_format: AudioFormat;
  auto_start: boolean;
  theme: Theme;
  /** Install new DropVid releases by itself (EN-11). */
  auto_update: boolean;
};

/** Settings plus the folders downloads actually go to. */
export type SettingsView = Settings & {
  effective_download_dir: string | null;
  effective_audio_dir: string | null;
};

export type FolderKind = "video" | "audio";

export function getSettings(): Promise<SettingsView> {
  return invoke<SettingsView>("get_settings");
}

/** Saves and applies. Resolves to the stored (clamped) values. */
export function updateSettings(settings: Settings): Promise<SettingsView> {
  return invoke<SettingsView>("update_settings", { settings });
}

/** Native folder picker for the video or audio folder; null if cancelled. */
export function pickDownloadDir(
  kind: FolderKind = "video",
): Promise<string | null> {
  return invoke<string | null>("pick_download_dir", { kind });
}

// ---- DropVid's own updates (src-tauri/src/app_update.rs, EN-11) ----

/** Mirrors `app_update::Status`. */
export type AppUpdateStatus = { current: string } & (
  | { state: "idle" | "checking" | "up_to_date" }
  | {
      state: "downloading";
      version: string;
      downloaded: number;
      total: number | null;
    }
  | { state: "ready"; version: string; notes: string | null }
  | { state: "installing"; version: string }
  | { state: "failed"; message: string }
);

export function appUpdateStatus(): Promise<AppUpdateStatus> {
  return invoke<AppUpdateStatus>("app_update_status");
}

/** Checks GitHub now and downloads a newer release if there is one. */
export function appUpdateCheck(): Promise<AppUpdateStatus> {
  return invoke<AppUpdateStatus>("app_update_check");
}

/** Installs the downloaded update and restarts DropVid. */
export function appUpdateInstall(): Promise<void> {
  return invoke("app_update_install");
}

export function onAppUpdate(
  handler: (s: AppUpdateStatus) => void,
): Promise<UnlistenFn> {
  return listen<AppUpdateStatus>("app-update://status", (e) =>
    handler(e.payload),
  );
}

export function openLogs(): Promise<void> {
  return invoke("open_logs");
}

/** The saved defaults as a per-download choice. */
export function choiceOf(s: Settings): Choice {
  return {
    quality: s.quality,
    container: s.container,
    audioFormat: s.audio_format,
  };
}
