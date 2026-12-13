/**
 * Footer and first-run wording for the engine (PRD EN-5, EN-7, §9). Pure, so it
 * can be unit tested: the page feeds `engine://status` events into `reduce`.
 */

import type {
  EngineEvent,
  EngineStatus,
  ToolId,
  ToolReport,
  UpdateEvent,
  UpdateReport,
} from "./engine";

export interface EngineState {
  status: EngineStatus | null;
  /** Result of the last finished check, if any. */
  report: UpdateReport | null;
  /** The step under way, or null when idle. */
  activity: UpdateEvent | null;
}

export const initialEngine: EngineState = {
  status: null,
  report: null,
  activity: null,
};

export function reduce(state: EngineState, e: EngineEvent): EngineState {
  if (e.type === "report") {
    return { status: e.status, report: e.report, activity: null };
  }
  // The last tool's "finished" ends the activity; the report follows right after.
  return { ...state, activity: e.event.kind === "finished" ? null : e.event };
}

const NAMES: Record<ToolId, string> = {
  "yt-dlp": "yt-dlp",
  ffmpeg: "FFmpeg",
  deno: "Deno",
};

export function toolName(tool: ToolId): string {
  return NAMES[tool];
}

/** "Downloading FFmpeg · 12.5 of 80.1 MB", for the first-run screen and footer. */
export function activityText(a: UpdateEvent): string {
  const name = toolName(a.tool);
  switch (a.kind) {
    case "checking":
      return `Checking ${name}…`;
    case "downloading": {
      const mb = (n: number) => (n / 1_048_576).toFixed(1);
      return a.total
        ? `Downloading ${name} · ${mb(a.downloaded)} of ${mb(a.total)} MB`
        : `Downloading ${name} · ${mb(a.downloaded)} MB`;
    }
    case "installing":
      return `Installing ${name}…`;
    case "finished":
      return `${name} ready`;
  }
}

/** 0–100 while downloading with a known size, else null. */
export function activityPercent(a: UpdateEvent | null): number | null {
  if (a?.kind !== "downloading" || !a.total) return null;
  return Math.min(100, (a.downloaded / a.total) * 100);
}

export type Tone = "neutral" | "busy" | "warn";

export interface Footer {
  text: string;
  tone: Tone;
}

function ytdlpVersion(state: EngineState): string | null {
  return state.status?.tools.find((t) => t.tool === "yt-dlp")?.version ?? null;
}

function degraded(report: UpdateReport | null): ToolReport | null {
  return (
    report?.tools.find(
      (t) => t.status === "check_failed" || t.status === "update_failed",
    ) ?? null
  );
}

/** "Engine up to date · yt-dlp 2026.12.01" / "Updating yt-dlp…" / "Offline — using …". */
export function footer(state: EngineState): Footer {
  if (state.activity) {
    const a = state.activity;
    const text =
      a.kind === "checking"
        ? "Checking engine updates…"
        : `Updating ${toolName(a.tool)}…`;
    return { text, tone: "busy" };
  }
  if (!state.status) return { text: "", tone: "neutral" };
  if (!state.status.ready)
    return { text: "Engine not installed", tone: "warn" };
  const version = ytdlpVersion(state);
  const using = version ? `yt-dlp ${version}` : "installed engine";
  const bad = degraded(state.report);
  if (bad?.status === "check_failed") {
    return { text: `Offline — using ${using}`, tone: "warn" };
  }
  if (bad?.status === "update_failed") {
    return {
      text: `${toolName(bad.tool)} update failed — using installed version`,
      tone: "warn",
    };
  }
  return {
    text: state.report ? `Engine up to date · ${using}` : `Engine · ${using}`,
    tone: "neutral",
  };
}

/** One line after "Check now" (EN-8). */
export function reportSummary(report: UpdateReport): string {
  const updated = report.tools.flatMap((t) =>
    t.status === "updated" ? [`${toolName(t.tool)} ${t.to}`] : [],
  );
  const offline = report.tools.some((t) => t.status === "check_failed");
  const failed = report.tools.filter((t) => t.status === "update_failed");
  if (offline) return "Couldn't reach GitHub — using the installed versions";
  if (failed.length > 0) {
    return `${failed.map((t) => toolName(t.tool)).join(" and ")} update failed — using the installed version`;
  }
  if (updated.length > 0) return `Updated: ${updated.join(", ")}`;
  return "Everything is up to date";
}
