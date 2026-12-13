import { describe, expect, it } from "vitest";
import { resultFor, view } from "./dropzone";
import type { DragIntent } from "./intent";

describe("view", () => {
  it("has distinct text and an announcement for every drag intent", () => {
    const intents: DragIntent[] = [
      "link-likely",
      "text-maybe-link",
      "file",
      "unknown",
    ];
    const titles = intents.map(
      (intent) => view({ name: "dragging", intent }).title,
    );
    expect(new Set(titles).size).toBe(intents.length);
    for (const intent of intents) {
      expect(view({ name: "dragging", intent }).announce).not.toBe("");
    }
  });

  it("link drags invite a drop; files don't", () => {
    expect(view({ name: "dragging", intent: "link-likely" }).title).toBe(
      "Drop to download",
    );
    expect(view({ name: "dragging", intent: "file" }).icon).toBe("block");
  });
});

describe("resultFor", () => {
  it("maps engine results to tones", () => {
    expect(
      resultFor({
        result: "supported",
        provider: "youtube",
        provider_name: "YouTube",
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        message: "YouTube video",
      }),
    ).toEqual({
      name: "result",
      tone: "ok",
      message: "YouTube video",
      detail: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    });
    expect(
      resultFor({
        result: "unsupported_kind",
        provider_name: "YouTube",
        kind: "playlist",
        message: "m",
      }).tone,
    ).toBe("warn");
    expect(
      resultFor({ result: "unsupported_site", host: "vimeo.com", message: "m" })
        .tone,
    ).toBe("warn");
    expect(resultFor({ result: "not_a_link", message: "m" }).tone).toBe(
      "error",
    );
  });
});
