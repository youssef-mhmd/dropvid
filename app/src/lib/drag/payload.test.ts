import { describe, expect, it } from "vitest";
import { onlyFileUris, readPayload, type DataSource } from "./payload";

function source(data: Record<string, string>, files = 0): DataSource {
  return {
    types: [...Object.keys(data), ...(files > 0 ? ["Files"] : [])],
    getData: (f) => data[f] ?? "",
    files: { length: files },
  };
}

describe("readPayload", () => {
  it("prefers uri-list over plain text", () => {
    const p = readPayload(
      source({
        "text/uri-list": "https://youtu.be/abc",
        "text/plain": "Some title",
      }),
    );
    expect(p).toEqual({ kind: "text", text: "https://youtu.be/abc" });
  });

  it("Chrome on Windows: uses the uri-list, not the .url file or bare text", () => {
    // Recorded drop from the v0.3 spike (WebView2 159).
    const p = readPayload(
      source(
        {
          "text/plain": "youtube.com/watch?v=_2xQog4EBzg",
          "text/uri-list": "https://www.youtube.com/watch?v=_2xQog4EBzg",
        },
        1,
      ),
    );
    expect(p).toEqual({
      kind: "text",
      text: "https://www.youtube.com/watch?v=_2xQog4EBzg",
    });
  });

  it("falls back to x-moz-url, then plain text", () => {
    expect(
      readPayload(source({ "text/x-moz-url": "https://a.com\nTitle" })),
    ).toEqual({
      kind: "text",
      text: "https://a.com\nTitle",
    });
    expect(
      readPayload(source({ "text/plain": "look https://youtu.be/x" })),
    ).toEqual({
      kind: "text",
      text: "look https://youtu.be/x",
    });
  });

  it("treats OS files and file:// URIs as files", () => {
    expect(readPayload(source({}, 1))).toEqual({ kind: "files" });
    expect(
      readPayload(source({ "text/uri-list": "file:///home/me/a.mp4" }, 1)),
    ).toEqual({
      kind: "files",
    });
  });

  it("an advertised but unreadable uri-list is files (WebKitGTK hides file paths)", () => {
    const webkitFileDrop: DataSource = {
      types: ["text/uri-list", "text/html"],
      getData: (f) =>
        f === "text/html" ? '<a style="caret-color: rgb(0, 0, 0)">' : "",
      files: { length: 0 },
    };
    expect(readPayload(webkitFileDrop)).toEqual({ kind: "files" });
  });

  it("a linked thumbnail is text, not a file", () => {
    expect(
      readPayload(source({ "text/uri-list": "https://youtu.be/x" }, 1)),
    ).toEqual({
      kind: "text",
      text: "https://youtu.be/x",
    });
  });

  it("survives getData throwing and empty drops", () => {
    const throwing: DataSource = {
      types: ["text/plain"],
      getData: (f) => {
        if (f !== "text/plain") throw new Error("unsupported");
        return "https://youtu.be/x";
      },
    };
    expect(readPayload(throwing)).toEqual({
      kind: "text",
      text: "https://youtu.be/x",
    });
    expect(readPayload(source({ "text/plain": "   " }))).toEqual({
      kind: "empty",
    });
    expect(readPayload(null)).toEqual({ kind: "empty" });
  });
});

describe("onlyFileUris", () => {
  it.each([
    ["file:///a.mp4", true],
    ["# comment\r\nfile:///a.mp4\r\nFILE:///b.mp4", true],
    ["file:///a.mp4\nhttps://youtu.be/x", false],
    ["https://youtu.be/x", false],
    ["", false],
  ])("%j → %s", (text, want) => {
    expect(onlyFileUris(text)).toBe(want);
  });
});
