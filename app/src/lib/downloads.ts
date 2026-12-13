/**
 * Download list state (PRD DL-1…DL-3, DL-8). Pure, so it can be unit tested: the
 * page feeds `download://*` events into `apply` and renders the result.
 */

import type {
  Choice,
  DownloadEvent,
  Failure,
  Progress,
  Stage,
  VideoInfo,
} from "./engine";

/** `pending`: auto-start is off and the user hasn't pressed Start yet (DL-2). */
export type ItemState = "pending" | "active" | "done" | "failed" | "cancelled";

export interface Item {
  id: number;
  /** Canonical link, shown until the title arrives. */
  url: string;
  state: ItemState;
  stage: Stage;
  info: VideoInfo | null;
  progress: Progress | null;
  /** Finished file. */
  path: string | null;
  failure: Failure | null;
  /** Quality and format for a pending item. */
  choice: Choice | null;
}

export function newItem(id: number, url: string): Item {
  return {
    id,
    url,
    state: "active",
    stage: "checking_updates",
    info: null,
    progress: null,
    path: null,
    failure: null,
    choice: null,
  };
}

/**
 * A dropped link waiting for Start. Pending items use negative ids so they never
 * collide with job ids from the engine.
 */
export function newPending(id: number, url: string, choice: Choice): Item {
  return { ...newItem(id, url), state: "pending", choice };
}

/** Changes a pending item's quality/format. */
export function setChoice(items: Item[], id: number, choice: Choice): Item[] {
  return items.map((i) =>
    i.id === id && i.state === "pending" ? { ...i, choice } : i,
  );
}

/** Newest first. Events for unknown ids, or after the end of a job, are ignored. */
export function apply(items: Item[], e: DownloadEvent): Item[] {
  return items.map((item) => {
    if (item.id !== e.id || item.state !== "active") return item;
    switch (e.type) {
      case "progress":
        return {
          ...item,
          stage: e.stage,
          // A stage change without numbers starts that stage from zero.
          progress: e.progress,
        };
      case "info":
        return { ...item, info: e.info };
      case "done":
        return { ...item, state: "done", path: e.path, progress: null };
      case "error":
        return { ...item, state: "failed", failure: e.failure };
      case "cancelled":
        return { ...item, state: "cancelled" };
    }
  });
}

/** Adds a new download at the top. */
export function add(items: Item[], item: Item): Item[] {
  return [item, ...items.filter((i) => i.id !== item.id)];
}

/**
 * Events can arrive before `start_download` has returned the job's id (a job that
 * fails at once, for example). The page keeps those in a backlog; this adds the
 * item and replays its early events, returning the rest of the backlog.
 */
export function addWithBacklog(
  items: Item[],
  item: Item,
  backlog: DownloadEvent[],
): { items: Item[]; backlog: DownloadEvent[] } {
  let next = add(items, item);
  for (const e of backlog) if (e.id === item.id) next = apply(next, e);
  return { items: next, backlog: backlog.filter((e) => e.id !== item.id) };
}

/** Most early events kept; older ones are dropped. */
export const BACKLOG_MAX = 200;

export function remove(items: Item[], id: number): Item[] {
  return items.filter((i) => i.id !== id);
}

const STAGES: Record<Stage, string> = {
  queued: "Waiting for a free slot…",
  checking_updates: "Checking engine updates…",
  fetching_info: "Getting video info…",
  downloading_video: "Downloading video",
  downloading_audio: "Downloading audio",
  downloading: "Downloading",
  merging: "Merging video and audio…",
  converting: "Converting audio…",
  processing: "Finishing…",
};

export function stageLabel(stage: Stage): string {
  return STAGES[stage];
}

/** One status line under the title. */
export function statusLine(item: Item): string {
  switch (item.state) {
    case "pending":
      return "Choose quality, then Start";
    case "done":
      return `Saved · ${fileName(item.path ?? "")}`;
    case "failed":
      return item.failure?.message ?? "Download failed";
    case "cancelled":
      return "Cancelled";
    case "active": {
      const p = item.progress;
      const parts = [stageLabel(item.stage)];
      if (p?.percent != null) parts[0] += ` ${Math.floor(p.percent)}%`;
      if (p?.total_bytes != null) parts.push(formatBytes(p.total_bytes));
      if (p?.speed != null) parts.push(`${formatBytes(p.speed)}/s`);
      if (p?.eta != null) parts.push(`${formatDuration(p.eta)} left`);
      return parts.join(" · ");
    }
  }
}

/** Bar value 0–100, or null for an indeterminate bar. */
export function barPercent(item: Item): number | null {
  if (item.state === "done") return 100;
  if (item.state !== "active") return null;
  const p = item.progress?.percent;
  return p == null ? null : Math.min(100, Math.max(0, p));
}

export function title(item: Item): string {
  return item.info?.title?.trim() || item.url;
}

export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n < 0) return "";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${i === 0 || n >= 100 ? Math.round(n) : n.toFixed(1)} ${units[i]}`;
}

/** 75 → "1:15", 3725 → "1:02:05". */
export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "";
  const s = Math.round(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

/** Last path component, for Windows and Unix paths. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** Sentence for the screen-reader live region when a job ends (UI-8). */
export function announcement(item: Item): string | null {
  const name = title(item);
  switch (item.state) {
    case "done":
      return `Downloaded ${name}`;
    case "failed":
      return `Download failed: ${item.failure?.message ?? name}`;
    case "cancelled":
      return `Cancelled ${name}`;
    case "active":
    case "pending":
      return null;
  }
}

/** Sidebar views of the list. Cancelled items show only under "all". */
export type Filter = "all" | "active" | "done" | "failed";

export function matches(item: Item, filter: Filter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "active":
      return item.state === "active" || item.state === "pending";
    case "done":
      return item.state === "done";
    case "failed":
      return item.state === "failed";
  }
}

export function counts(items: Item[]): Record<Filter, number> {
  const c: Record<Filter, number> = { all: 0, active: 0, done: 0, failed: 0 };
  for (const i of items)
    for (const f of ["all", "active", "done", "failed"] as const)
      if (matches(i, f)) c[f] += 1;
  return c;
}
