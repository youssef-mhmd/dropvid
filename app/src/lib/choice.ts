/**
 * Options for the quality and format pickers (PRD story 5, DL-4, §6.5). The
 * chosen defaults are saved in the settings file.
 */

import type { AudioFormat, Container, Quality } from "./engine";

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

export const CONCURRENCY = [1, 2, 3, 4] as const;

/** Which format list the Format picker shows for this quality. */
export function formatsFor(quality: Quality) {
  return quality === "audio" ? AUDIO_FORMATS : CONTAINERS;
}
