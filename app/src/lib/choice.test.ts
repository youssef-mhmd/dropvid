import { describe, expect, it } from "vitest";
import { AUDIO_FORMATS, CONTAINERS, formatsFor } from "./choice";

describe("choice", () => {
  it("shows audio formats only for audio-only", () => {
    expect(formatsFor("audio")).toBe(AUDIO_FORMATS);
    expect(formatsFor("best")).toBe(CONTAINERS);
    expect(formatsFor("720p")).toBe(CONTAINERS);
  });
});
