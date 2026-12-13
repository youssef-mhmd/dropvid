/** Drop-zone state and wording (PRD UI-3, UI-5). Pure, so it can be unit tested. */

import type { Validation } from "../engine";
import type { DragIntent } from "./intent";

export type Tone = "ok" | "warn" | "error";

export type Phase =
  | { name: "idle" }
  | { name: "dragging"; intent: DragIntent }
  | { name: "checking" }
  | { name: "result"; tone: Tone; message: string; detail?: string };

export type Icon =
  | "download"
  | "link"
  | "question"
  | "block"
  | "spinner"
  | "check"
  | "alert"
  | "x"
  | "folder"
  | "play"
  | "retry"
  | "film"
  | "gear"
  | "minus"
  | "chevron-down"
  | "back"
  | "clear"
  | "paste"
  | "logs"
  | "sun"
  | "moon"
  | "monitor"
  | "all"
  | "active"
  | "clock"
  | "checkmark"
  | "playlist"
  | "channel"
  | "select-all"
  | "eye"
  | "eye-off"
  | "music"
  | "pointer"
  | "update"
  | "palette"
  | "wrench"
  | "zap"
  | "layers"
  | "info";

export interface View {
  /** Big line in the drop zone. */
  title: string;
  /** Small line under it. */
  hint: string;
  icon: Icon;
  /** Read by screen readers (ARIA live region, UI-8). */
  announce: string;
}

export function view(phase: Phase): View {
  switch (phase.name) {
    case "idle":
      return {
        title: "Drop a YouTube link here",
        hint: "or paste it with Ctrl/Cmd + V",
        icon: "link",
        announce: "",
      };
    case "checking":
      return {
        title: "Checking link…",
        hint: "",
        icon: "spinner",
        announce: "Checking link",
      };
    case "result":
      return {
        title: phase.message,
        hint: phase.detail ?? "",
        icon: phase.tone === "ok" ? "check" : "alert",
        announce: phase.message,
      };
    case "dragging":
      switch (phase.intent) {
        case "link-likely":
          return {
            title: "Drop to download",
            hint: "Release to add this link",
            icon: "download",
            announce: "Link detected. Drop to download.",
          };
        case "text-maybe-link":
          return {
            title: "Drop if it's a link",
            hint: "DropVid will look for a link in the text",
            icon: "question",
            announce: "Text detected. Drop if it contains a link.",
          };
        case "file":
          return {
            title: "Files aren't supported",
            hint: "Drop a link instead",
            icon: "block",
            announce: "Files aren't supported. Drop a link instead.",
          };
        case "unknown":
          return {
            title: "Drop a link here",
            hint: "This doesn't look like a link",
            icon: "block",
            announce: "This doesn't look like a link.",
          };
      }
  }
}

/** Result phase for an engine validation. */
export function resultFor(v: Validation): Extract<Phase, { name: "result" }> {
  switch (v.result) {
    case "supported":
      return { name: "result", tone: "ok", message: v.message, detail: v.url };
    case "collection":
      return {
        name: "result",
        tone: "ok",
        message: v.message,
        detail: "Opening the list of videos",
      };
    case "unsupported_kind":
    case "unsupported_site":
      return { name: "result", tone: "warn", message: v.message };
    case "not_a_link":
      return { name: "result", tone: "error", message: v.message };
  }
}

/** How long a result stays on screen before returning to idle (UI-5). */
export const RESULT_MS = 3000;

/** A drag with no `dragover` for this long has left without a `dragleave`. */
export const STALE_MS = 1000;
