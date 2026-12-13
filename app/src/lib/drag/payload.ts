/**
 * Reading what was dropped or pasted (PRD UI-4, UI-6). Only picks *which* text to
 * send to the engine; the engine decides whether it's a supported link.
 */

export type Payload =
  | { kind: "text"; text: string }
  /** Only local files (OS files, or `file://` URIs). */
  | { kind: "files" }
  | { kind: "empty" };

/** The subset of `DataTransfer` we use, so tests can pass a plain object. */
export interface DataSource {
  readonly types: readonly string[];
  getData(format: string): string;
  readonly files?: { readonly length: number } | null;
}

/** Order matters: the most link-specific formats first. */
const FORMATS = [
  "text/uri-list",
  "text/x-moz-url",
  "URL",
  "text/plain",
  "Text",
];

export function readPayload(data: DataSource | null | undefined): Payload {
  if (!data) return { kind: "empty" };
  for (const format of FORMATS) {
    let value = "";
    try {
      value = data.getData(format) ?? "";
    } catch {
      continue; // Some webviews throw for formats they don't know.
    }
    if (value.trim() === "") continue;
    if (onlyFileUris(value)) return { kind: "files" };
    return { kind: "text", text: value };
  }
  const types = data.types.map((t) => t.toLowerCase());
  if ((data.files?.length ?? 0) > 0 || types.includes("files")) {
    return { kind: "files" };
  }
  // WebKitGTK hides file paths: a file-manager drop advertises text/uri-list but
  // getData returns "" and `files` is empty (seen with a real X11 drag in v0.3).
  if (types.includes("text/uri-list")) return { kind: "files" };
  return { kind: "empty" };
}

/** True if every non-comment line is a `file://` URI (a file manager drag). */
export function onlyFileUris(text: string): boolean {
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l !== "" && !l.startsWith("#"));
  return (
    lines.length > 0 && lines.every((l) => l.toLowerCase().startsWith("file:"))
  );
}
