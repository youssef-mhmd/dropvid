import { describe, expect, it } from "vitest";
import {
  add,
  addWithBacklog,
  announcement,
  apply,
  barPercent,
  counts,
  fileName,
  formatBytes,
  formatDuration,
  matches,
  newItem,
  newPending,
  remove,
  setChoice,
  statusLine,
  title,
} from "./downloads";
import type { Progress } from "./engine";

const URL = "https://www.youtube.com/watch?v=abc";

const progress = (p: Partial<Progress> = {}): Progress => ({
  stage: "downloading_video",
  percent: 42.7,
  downloaded_bytes: 10,
  total_bytes: 52_428_800,
  speed: 2_097_152,
  eta: 75,
  ...p,
});

describe("apply", () => {
  it("follows a job from start to done", () => {
    let items = add([], newItem(1, URL));
    expect(statusLine(items[0])).toBe("Checking engine updates…");
    expect(barPercent(items[0])).toBeNull();

    items = apply(items, {
      type: "info",
      id: 1,
      info: {
        title: "Cats",
        duration: 61,
        thumbnail: "https://i.ytimg.com/x.jpg",
      },
    });
    expect(title(items[0])).toBe("Cats");

    items = apply(items, {
      type: "progress",
      id: 1,
      stage: "downloading_video",
      progress: progress(),
    });
    expect(statusLine(items[0])).toBe(
      "Downloading video 42% · 50.0 MB · 2.0 MB/s · 1:15 left",
    );
    expect(barPercent(items[0])).toBe(42.7);

    // A stage change without numbers resets the bar.
    items = apply(items, {
      type: "progress",
      id: 1,
      stage: "merging",
      progress: null,
    });
    expect(statusLine(items[0])).toBe("Merging video and audio…");
    expect(barPercent(items[0])).toBeNull();

    items = apply(items, {
      type: "done",
      id: 1,
      path: "C:\\Users\\me\\Downloads\\Cats.mp4",
    });
    expect(items[0].state).toBe("done");
    expect(statusLine(items[0])).toBe("Saved · Cats.mp4");
    expect(barPercent(items[0])).toBe(100);
    expect(announcement(items[0])).toBe("Downloaded Cats");
  });

  it("records failures and cancellation", () => {
    let items = add(add([], newItem(1, URL)), newItem(2, URL));
    expect(items.map((i) => i.id)).toEqual([2, 1]);
    items = apply(items, {
      type: "error",
      id: 1,
      failure: {
        kind: "download",
        message: "Video unavailable",
        details: "ERROR: x",
      },
    });
    items = apply(items, { type: "cancelled", id: 2 });
    expect(items.map((i) => i.state)).toEqual(["cancelled", "failed"]);
    expect(statusLine(items[1])).toBe("Video unavailable");
    expect(announcement(items[1])).toBe("Download failed: Video unavailable");
    expect(barPercent(items[0])).toBeNull();
  });

  it("ignores unknown ids and events after the end", () => {
    let items = add([], newItem(1, URL));
    items = apply(items, { type: "cancelled", id: 1 });
    const after = apply(items, { type: "done", id: 1, path: "/x.mp4" });
    expect(after[0].state).toBe("cancelled");
    expect(apply(items, { type: "cancelled", id: 9 })).toEqual(items);
  });

  it("removes items and falls back to the URL as title", () => {
    const items = add([], newItem(1, URL));
    expect(title(items[0])).toBe(URL);
    expect(remove(items, 1)).toEqual([]);
  });
});

describe("pending items (auto-start off)", () => {
  const choice = {
    quality: "best",
    container: "mp4",
    audioFormat: "m4a",
  } as const;

  it("wait for Start with their own choice", () => {
    let items = add([], newPending(-1, URL, choice));
    expect(items[0].state).toBe("pending");
    expect(statusLine(items[0])).toBe("Choose quality, then Start");
    expect(barPercent(items[0])).toBeNull();
    expect(announcement(items[0])).toBeNull();
    items = setChoice(items, -1, { ...choice, quality: "720p" });
    expect(items[0].choice?.quality).toBe("720p");
    // Engine events never touch them.
    expect(apply(items, { type: "cancelled", id: -1 })).toEqual(items);
  });
});

describe("queue", () => {
  it("labels a waiting job", () => {
    const items = apply(add([], newItem(1, URL)), {
      type: "progress",
      id: 1,
      stage: "queued",
      progress: null,
    });
    expect(statusLine(items[0])).toBe("Waiting for a free slot…");
  });
});

describe("addWithBacklog", () => {
  it("replays events that arrived before the id was known", () => {
    const { items, backlog } = addWithBacklog([], newItem(3, URL), [
      { type: "progress", id: 4, stage: "fetching_info", progress: null },
      {
        type: "error",
        id: 3,
        failure: {
          kind: "engine_unavailable",
          message: "No engine",
          details: null,
        },
      },
    ]);
    expect(items[0].state).toBe("failed");
    expect(backlog.map((e) => e.id)).toEqual([4]);
  });
});

describe("formatting", () => {
  it.each([
    [0, "0 B"],
    [1023, "1023 B"],
    [1536, "1.5 KB"],
    [150 * 1024 * 1024, "150 MB"],
    [3.25 * 1024 ** 3, "3.3 GB"],
  ])("bytes %d → %s", (n, s) => expect(formatBytes(n)).toBe(s));

  it.each([
    [5, "0:05"],
    [75, "1:15"],
    [3725, "1:02:05"],
  ])("duration %d → %s", (n, s) => expect(formatDuration(n)).toBe(s));

  it("takes the file name from Windows and Unix paths", () => {
    expect(fileName("C:\\a\\b\\v.mp4")).toBe("v.mp4");
    expect(fileName("/home/me/v (1).mkv")).toBe("v (1).mkv");
  });
});

describe("filters", () => {
  const choice = {
    quality: "best",
    container: "mp4",
    audioFormat: "m4a",
  } as const;
  const active = newItem(1, "u1");
  const pending = newPending(-1, "u2", choice);
  const done = { ...newItem(2, "u3"), state: "done" as const };
  const failed = { ...newItem(3, "u4"), state: "failed" as const };
  const cancelled = { ...newItem(4, "u5"), state: "cancelled" as const };
  const items = [active, pending, done, failed, cancelled];

  it("counts each view", () => {
    expect(counts(items)).toEqual({ all: 5, active: 2, done: 1, failed: 1 });
  });

  it("shows cancelled items only under all", () => {
    expect(matches(cancelled, "all")).toBe(true);
    expect(matches(cancelled, "failed")).toBe(false);
    expect(matches(pending, "active")).toBe(true);
  });
});
