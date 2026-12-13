import { describe, expect, it } from "vitest";
import {
  PAGE_SIZE,
  addPage,
  allState,
  downloadLabel,
  emptyListing,
  formatViews,
  inOrder,
  selectAll,
  selectRange,
  subtitle,
  toggle,
} from "./collection";
import type { CollectionInfo, CollectionPage, Entry } from "./engine";

const entry = (id: string, live = false): Entry => ({
  id,
  url: `https://www.youtube.com/watch?v=${id}`,
  title: id,
  duration: 60,
  thumbnail: null,
  channel: null,
  view_count: null,
  live,
});

const info: CollectionInfo = {
  kind: "playlist",
  title: "Mix",
  channel: "Someone",
  count: 3,
  thumbnail: null,
};

const page = (
  start: number,
  entries: Entry[],
  more = true,
): CollectionPage => ({
  info,
  entries,
  start,
  has_more: more,
});

const [a, b, c, d] = ["a", "b", "c", "d"].map((id) => entry(id));
const live = entry("live", true);
const urls = (s: Iterable<string>) => [...s].map((u) => u.split("=")[1]);

describe("addPage", () => {
  it("appends pages and skips repeats", () => {
    let l = addPage(emptyListing, page(1, [a, b]));
    expect(l.next).toBe(1 + PAGE_SIZE);
    l = addPage(l, page(l.next, [b, c], false));
    expect(urls(l.entries.map((e) => e.url))).toEqual(["a", "b", "c"]);
    expect(l.hasMore).toBe(false);
    expect(l.info).toBe(info);
  });
});

describe("selection", () => {
  const list = [a, live, b, c, d];

  it("toggles", () => {
    const s = toggle(new Set(), a.url);
    expect(s.has(a.url)).toBe(true);
    expect(toggle(s, a.url).size).toBe(0);
  });

  it("selects a range in either direction, skipping live streams", () => {
    expect(urls(selectRange(new Set(), list, c.url, a.url, true))).toEqual([
      "a",
      "b",
      "c",
    ]);
    const all = new Set(list.map((e) => e.url));
    expect(urls(selectRange(all, list, a.url, b.url, false))).toEqual([
      "live",
      "c",
      "d",
    ]);
  });

  it("select all leaves out live streams and videos already added", () => {
    const added = new Set([d.url]);
    const s = selectAll(list, added);
    expect(urls(s)).toEqual(["a", "b", "c"]);
    expect(allState(s, list, added)).toBe("all");
    expect(allState(toggle(s, a.url), list, added)).toBe("some");
    expect(allState(new Set(), list, added)).toBe("none");
  });

  it("keeps list order for downloads", () => {
    const s = new Set([d.url, a.url]);
    expect(urls(inOrder(s, list))).toEqual(["a", "d"]);
  });
});

describe("wording", () => {
  it.each([
    [null, null],
    [1, "1 view"],
    [950, "950 views"],
    [1_234_567, "1.2M views"],
  ])("views %s → %s", (n, s) => expect(formatViews(n)).toBe(s));

  it("subtitles", () => {
    expect(subtitle(info, 2)).toBe("Someone · 3 videos");
    expect(subtitle({ ...info, kind: "channel", count: null }, 32)).toBe(
      "32 loaded",
    );
  });

  it("labels the button", () => {
    expect(downloadLabel(0)).toBe("Download");
    expect(downloadLabel(1)).toBe("Download 1 video");
    expect(downloadLabel(12)).toBe("Download 12 videos");
  });
});
