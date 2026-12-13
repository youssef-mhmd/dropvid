/**
 * Link-intent detection from a drag's data types (PRD UI-2).
 *
 * During `dragenter`/`dragover` browsers expose only `dataTransfer.types`, not the
 * data, so this is a guess about *intent*. Whether the link is supported is decided
 * by the engine after the drop (CLAUDE.md: the UI doesn't duplicate URL rules).
 */

export type DragIntent =
  /** `text/uri-list` or `text/x-moz-url`: a link dragged from a browser. */
  | "link-likely"
  /** Plain text only: might contain a link. */
  | "text-maybe-link"
  /** Files from the OS, with no link alongside. */
  | "file"
  /** Nothing we can use. */
  | "unknown";

const LINK_TYPES = ["text/uri-list", "text/x-moz-url", "url"];

/**
 * Classifies a drag by its types. Link types win over `Files`: dragging a linked
 * thumbnail from a browser can carry both, and that's the main use case.
 */
export function classifyDrag(
  types: readonly string[] | null | undefined,
): DragIntent {
  if (!types || types.length === 0) return "unknown";
  const lower = types.map((t) => t.toLowerCase());
  if (lower.some((t) => LINK_TYPES.includes(t))) return "link-likely";
  if (lower.includes("files")) return "file";
  if (lower.includes("text/plain") || lower.includes("text"))
    return "text-maybe-link";
  return "unknown";
}

/** Whether a drop should be allowed for this intent (sets `dropEffect`). */
export function acceptsDrop(intent: DragIntent): boolean {
  return intent === "link-likely" || intent === "text-maybe-link";
}
