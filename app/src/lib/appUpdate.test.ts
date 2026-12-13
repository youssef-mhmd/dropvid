import { describe, expect, it } from "vitest";
import { readyVersion, updateBusy, updateLine } from "./appUpdate";
import type { AppUpdateStatus } from "./engine";

const s = (x: object) => ({ current: "0.5.0", ...x }) as AppUpdateStatus;

describe("app update wording", () => {
  it.each([
    [null, "Updates come from DropVid's GitHub releases."],
    [s({ state: "idle" }), "You have DropVid 0.5.0."],
    [s({ state: "up_to_date" }), "DropVid 0.5.0 is the latest version."],
    [
      s({ state: "downloading", version: "0.6.0", downloaded: 5, total: 20 }),
      "Downloading DropVid 0.6.0… 25%",
    ],
    [
      s({ state: "downloading", version: "0.6.0", downloaded: 5, total: null }),
      "Downloading DropVid 0.6.0…",
    ],
    [
      s({ state: "ready", version: "0.6.0", notes: null }),
      "DropVid 0.6.0 is ready. Restart to finish updating.",
    ],
    [s({ state: "failed", message: "Nope" }), "Nope"],
  ])("%j", (status, line) => expect(updateLine(status)).toBe(line));

  it("knows when it's busy and what's ready", () => {
    expect(updateBusy(s({ state: "checking" }))).toBe(true);
    expect(updateBusy(s({ state: "up_to_date" }))).toBe(false);
    expect(updateBusy(null)).toBe(false);
    expect(
      readyVersion(s({ state: "ready", version: "1.0.0", notes: null })),
    ).toBe("1.0.0");
    expect(readyVersion(s({ state: "idle" }))).toBe(null);
  });
});
