import { describe, expect, it } from "vitest";
import {
  AUDIO_FORMATS,
  CONTAINERS,
  DEFAULT_CHOICE,
  formatsFor,
  parseChoice,
} from "./choice";

describe("choice", () => {
  it("shows audio formats only for audio-only", () => {
    expect(formatsFor("audio")).toBe(AUDIO_FORMATS);
    expect(formatsFor("best")).toBe(CONTAINERS);
    expect(formatsFor("720p")).toBe(CONTAINERS);
  });

  it("restores a saved choice", () => {
    const c = { quality: "720p", container: "mkv", audioFormat: "mp3" };
    expect(parseChoice(JSON.stringify(c))).toEqual(c);
  });

  it("falls back to defaults for missing, invalid or corrupt values", () => {
    expect(parseChoice(null)).toEqual(DEFAULT_CHOICE);
    expect(parseChoice("{not json")).toEqual(DEFAULT_CHOICE);
    expect(parseChoice('"best"')).toEqual(DEFAULT_CHOICE);
    expect(parseChoice('{"quality":"4k","container":"mkv"}')).toEqual({
      ...DEFAULT_CHOICE,
      container: "mkv",
    });
  });
});
