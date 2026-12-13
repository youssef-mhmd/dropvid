/**
 * Quality and format pickers under the drop zone (PRD story 5, DL-4). Saved in
 * localStorage until the settings file lands in v0.5 (§6.5).
 */

import type { AudioFormat, Choice, Container, Quality } from "./engine";

export const QUALITIES: { value: Quality; label: string }[] = [
  { value: "best", label: "Best" },
  { value: "1080p", label: "1080p" },
  { value: "720p", label: "720p" },
  { value: "audio", label: "Audio only" },
];

export const CONTAINERS: { value: Container; label: string }[] = [
  { value: "mp4", label: "MP4" },
  { value: "mkv", label: "MKV" },
];

export const AUDIO_FORMATS: { value: AudioFormat; label: string }[] = [
  { value: "m4a", label: "M4A" },
  { value: "mp3", label: "MP3" },
];

export const DEFAULT_CHOICE: Choice = {
  quality: "best",
  container: "mp4",
  audioFormat: "m4a",
};

/** Which format list the Format picker shows for this quality. */
export function formatsFor(quality: Quality) {
  return quality === "audio" ? AUDIO_FORMATS : CONTAINERS;
}

const KEY = "dropvid.choice";

/** Saved choice, with anything missing or invalid replaced by the default. */
export function parseChoice(raw: string | null | undefined): Choice {
  let saved: Partial<Record<keyof Choice, unknown>> = {};
  try {
    const v: unknown = raw ? JSON.parse(raw) : {};
    if (v && typeof v === "object") saved = v;
  } catch {
    // Corrupt: use defaults.
  }
  const pick = <T>(list: { value: T }[], v: unknown, d: T): T =>
    list.some((o) => o.value === v) ? (v as T) : d;
  return {
    quality: pick(QUALITIES, saved.quality, DEFAULT_CHOICE.quality),
    container: pick(CONTAINERS, saved.container, DEFAULT_CHOICE.container),
    audioFormat: pick(
      AUDIO_FORMATS,
      saved.audioFormat,
      DEFAULT_CHOICE.audioFormat,
    ),
  };
}

export function loadChoice(): Choice {
  return parseChoice(globalThis.localStorage?.getItem(KEY));
}

export function saveChoice(choice: Choice): void {
  globalThis.localStorage?.setItem(KEY, JSON.stringify(choice));
}
