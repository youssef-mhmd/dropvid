import { describe, expect, it } from "vitest";
import type { EngineStatus } from "./engine";
import {
  activityPercent,
  activityText,
  footer,
  initialEngine,
  reduce,
  reportSummary,
} from "./engineStatus";

const ready: EngineStatus = {
  ready: true,
  tools: [
    { tool: "yt-dlp", version: "2026.12.12" },
    { tool: "ffmpeg", version: "N-1" },
  ],
};

describe("engine status", () => {
  it("shows install progress, then the version", () => {
    let s = reduce(initialEngine, {
      type: "activity",
      event: {
        kind: "downloading",
        tool: "ffmpeg",
        asset: "f.zip",
        downloaded: 1_048_576 * 10,
        total: 1_048_576 * 40,
      },
    });
    expect(activityText(s.activity!)).toBe(
      "Downloading FFmpeg · 10.0 of 40.0 MB",
    );
    expect(activityPercent(s.activity)).toBe(25);
    expect(footer(s)).toEqual({ text: "Updating FFmpeg…", tone: "busy" });

    s = reduce(s, {
      type: "report",
      status: ready,
      report: {
        tools: [
          { tool: "yt-dlp", status: "updated", from: null, to: "2026.12.12" },
        ],
      },
    });
    expect(s.activity).toBeNull();
    expect(footer(s)).toEqual({
      text: "Engine up to date · yt-dlp 2026.12.12",
      tone: "neutral",
    });
  });

  it("warns when offline or an update failed (EN-5)", () => {
    const offline = reduce(initialEngine, {
      type: "report",
      status: ready,
      report: {
        tools: [
          {
            tool: "yt-dlp",
            status: "check_failed",
            version: "2026.12.12",
            reason: "timeout",
          },
        ],
      },
    });
    expect(footer(offline)).toEqual({
      text: "Offline — using yt-dlp 2026.12.12",
      tone: "warn",
    });

    const failed = reduce(initialEngine, {
      type: "report",
      status: ready,
      report: {
        tools: [
          {
            tool: "ffmpeg",
            status: "update_failed",
            version: "N-1",
            reason: "checksum",
          },
        ],
      },
    });
    expect(footer(failed).text).toBe(
      "FFmpeg update failed — using installed version",
    );
  });

  it("before any check: installed version or not installed", () => {
    expect(footer({ ...initialEngine, status: ready }).text).toBe(
      "Engine · yt-dlp 2026.12.12",
    );
    expect(
      footer({ ...initialEngine, status: { ready: false, tools: [] } }),
    ).toEqual({
      text: "Engine not installed",
      tone: "warn",
    });
    expect(footer(initialEngine).text).toBe("");
  });

  it("describes each step", () => {
    expect(activityText({ kind: "checking", tool: "yt-dlp" })).toBe(
      "Checking yt-dlp…",
    );
    expect(activityText({ kind: "installing", tool: "ffmpeg" })).toBe(
      "Installing FFmpeg…",
    );
    expect(
      activityText({
        kind: "downloading",
        tool: "yt-dlp",
        asset: "a",
        downloaded: 1_048_576,
        total: null,
      }),
    ).toBe("Downloading yt-dlp · 1.0 MB");
    expect(activityPercent({ kind: "checking", tool: "yt-dlp" })).toBeNull();
  });
});

describe("reportSummary", () => {
  it("summarises a check", () => {
    expect(
      reportSummary({
        tools: [
          { tool: "yt-dlp", status: "up_to_date", version: "1" },
          { tool: "ffmpeg", status: "up_to_date", version: "N" },
        ],
      }),
    ).toBe("Everything is up to date");
    expect(
      reportSummary({
        tools: [{ tool: "yt-dlp", status: "updated", from: "1", to: "2" }],
      }),
    ).toBe("Updated: yt-dlp 2");
    expect(
      reportSummary({
        tools: [
          { tool: "yt-dlp", status: "check_failed", version: "1", reason: "x" },
        ],
      }),
    ).toBe("Couldn't reach GitHub — using the installed versions");
    expect(
      reportSummary({
        tools: [
          {
            tool: "ffmpeg",
            status: "update_failed",
            version: "N",
            reason: "x",
          },
        ],
      }),
    ).toBe("FFmpeg update failed — using the installed version");
  });
});
