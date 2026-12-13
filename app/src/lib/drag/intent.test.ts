import { describe, expect, it } from "vitest";
import { acceptsDrop, classifyDrag } from "./intent";

describe("classifyDrag", () => {
  it.each([
    // Link from a browser's address bar or an <a> (Chromium / WebView2).
    [["text/uri-list", "text/plain"], "link-likely"],
    // Firefox.
    [
      ["text/x-moz-url", "text/x-moz-url-data", "text/uri-list", "text/plain"],
      "link-likely",
    ],
    // Linked thumbnail: link types and an image file.
    [["text/uri-list", "text/html", "Files"], "link-likely"],
    // Chrome link on Windows/WebView2: Chrome adds a .url shortcut file (spike, v0.3).
    [["text/plain", "text/uri-list", "Files"], "link-likely"],
    // Legacy IE-style type names.
    [["URL", "Text"], "link-likely"],
    [["Files"], "file"],
    [["text/plain"], "text-maybe-link"],
    [["Text"], "text-maybe-link"],
    [["text/html"], "unknown"],
    [[], "unknown"],
  ] as const)("%j → %s", (types, want) => {
    expect(classifyDrag(types)).toBe(want);
  });

  it("handles missing types", () => {
    expect(classifyDrag(null)).toBe("unknown");
    expect(classifyDrag(undefined)).toBe("unknown");
  });

  it("only accepts drops that may contain a link", () => {
    expect(acceptsDrop("link-likely")).toBe(true);
    expect(acceptsDrop("text-maybe-link")).toBe(true);
    expect(acceptsDrop("file")).toBe(false);
    expect(acceptsDrop("unknown")).toBe(false);
  });
});
