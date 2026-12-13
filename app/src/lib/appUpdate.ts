/** Wording for DropVid's own updates (EN-11). Pure, tested. */

import type { AppUpdateStatus } from "./engine";

/** One line for Settings. */
export function updateLine(s: AppUpdateStatus | null): string {
  if (!s) return "Updates come from DropVid's GitHub releases.";
  switch (s.state) {
    case "idle":
      return `You have DropVid ${s.current}.`;
    case "checking":
      return "Checking for a new version…";
    case "up_to_date":
      return `DropVid ${s.current} is the latest version.`;
    case "downloading": {
      const pct =
        s.total && s.total > 0
          ? ` ${Math.min(100, Math.round((s.downloaded / s.total) * 100))}%`
          : "";
      return `Downloading DropVid ${s.version}…${pct}`;
    }
    case "ready":
      return `DropVid ${s.version} is ready. Restart to finish updating.`;
    case "installing":
      return `Installing DropVid ${s.version}…`;
    case "failed":
      return s.message;
  }
}

/** True while there's nothing for "Check for updates" to do. */
export function updateBusy(s: AppUpdateStatus | null): boolean {
  return (
    s !== null &&
    (s.state === "checking" ||
      s.state === "downloading" ||
      s.state === "installing")
  );
}

/** The version waiting for a restart, if any. */
export function readyVersion(s: AppUpdateStatus | null): string | null {
  return s?.state === "ready" ? s.version : null;
}
