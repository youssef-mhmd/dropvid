/** Playlist and channel browsing state (DL-9, DL-10). Pure, tested. */

import type {
  ChannelTab,
  CollectionInfo,
  CollectionPage,
  Entry,
} from "./engine";

/** Entries per page. */
export const PAGE_SIZE = 30;

export const TABS: { value: ChannelTab; label: string }[] = [
  { value: "videos", label: "Videos" },
  { value: "shorts", label: "Shorts" },
  { value: "streams", label: "Past streams" },
];

export type Listing = {
  info: CollectionInfo | null;
  entries: Entry[];
  /** 1-based position of the next page. */
  next: number;
  hasMore: boolean;
  /** Unavailable videos left out so far (private, deleted, live…). */
  hidden: number;
};

export const emptyListing: Listing = {
  info: null,
  entries: [],
  next: 1,
  hasMore: true,
  hidden: 0,
};

/** Adds a page; skips videos already listed (lists can shift while paging). */
export function addPage(l: Listing, page: CollectionPage): Listing {
  const seen = new Set(l.entries.map((e) => e.url));
  const fresh = page.entries.filter((e) => !seen.has(e.url));
  return {
    info: page.info,
    entries: [...l.entries, ...fresh],
    next: page.start + PAGE_SIZE,
    hasMore: page.has_more,
    hidden: l.hidden + page.hidden,
  };
}

export function toggle(sel: ReadonlySet<string>, url: string): Set<string> {
  const next = new Set(sel);
  if (next.has(url)) next.delete(url);
  else next.add(url);
  return next;
}

/**
 * Shift-click: sets every entry between `from` and `to` (inclusive,
 * either order) to `on`.
 */
export function selectRange(
  sel: ReadonlySet<string>,
  entries: Entry[],
  from: string,
  to: string,
  on: boolean,
): Set<string> {
  const a = entries.findIndex((e) => e.url === from);
  const b = entries.findIndex((e) => e.url === to);
  const next = new Set(sel);
  if (a < 0 || b < 0) return next;
  for (const e of entries.slice(Math.min(a, b), Math.max(a, b) + 1)) {
    if (on) next.add(e.url);
    else next.delete(e.url);
  }
  return next;
}

/**
 * "Select all" picks the loaded videos that aren't in Downloads yet. Returns
 * the state of that checkbox.
 */
export function allState(
  sel: ReadonlySet<string>,
  entries: Entry[],
  added: ReadonlySet<string>,
): "none" | "some" | "all" {
  const candidates = entries.filter((e) => !added.has(e.url));
  const picked = candidates.filter((e) => sel.has(e.url)).length;
  if (sel.size === 0) return "none";
  return picked === candidates.length && picked > 0 ? "all" : "some";
}

export function selectAll(
  entries: Entry[],
  added: ReadonlySet<string>,
): Set<string> {
  return new Set(entries.filter((e) => !added.has(e.url)).map((e) => e.url));
}

/** Selected urls in list order, so downloads queue in the order shown. */
export function inOrder(sel: ReadonlySet<string>, entries: Entry[]): string[] {
  return entries.filter((e) => sel.has(e.url)).map((e) => e.url);
}

const compact = new Intl.NumberFormat("en", {
  notation: "compact",
  maximumFractionDigits: 1,
});

/** "1.2M views". */
export function formatViews(n: number | null): string | null {
  if (n === null || !Number.isFinite(n) || n < 0) return null;
  return `${compact.format(n)} ${n === 1 ? "view" : "views"}`;
}

/** "Linus Tech Tips · 182 videos" (playlist) or "32 loaded" (channel). */
export function subtitle(info: CollectionInfo, loaded: number): string {
  const parts: string[] = [];
  if (info.kind === "playlist" && info.channel) parts.push(info.channel);
  if (info.count !== null) {
    parts.push(`${info.count} ${info.count === 1 ? "video" : "videos"}`);
  } else if (loaded > 0) {
    parts.push(`${loaded} loaded`);
  }
  return parts.join(" · ");
}

/** "3 unavailable videos hidden". */
export function hiddenNote(n: number): string | null {
  if (n <= 0) return null;
  return `${n} unavailable ${n === 1 ? "video" : "videos"} hidden`;
}

/** "Download 3 videos"; just "Download" when nothing is picked. */
export function downloadLabel(n: number): string {
  if (n === 0) return "Download";
  return `Download ${n} ${n === 1 ? "video" : "videos"}`;
}
