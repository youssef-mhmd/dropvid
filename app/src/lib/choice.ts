/**
 * Options for the quality and format pickers (PRD story 5, DL-4, §6.5). The
 * chosen defaults are saved in the settings file.
 */

import type { AudioFormat, Container, Quality } from "./engine";

/** `hint` is shown in the open list only. */
export const QUALITIES: { value: Quality; label: string; hint?: string }[] = [
  { value: "best", label: "Best", hint: "Highest available" },
  { value: "2160p", label: "4K", hint: "2160p" },
  { value: "1440p", label: "1440p", hint: "2K" },
  { value: "1080p", label: "1080p", hint: "Full HD" },
  { value: "720p", label: "720p", hint: "HD" },
  { value: "480p", label: "480p" },
  { value: "360p", label: "360p", hint: "Smallest files" },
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

/** Which format list the Format picker shows for this quality. */
export function formatsFor(quality: Quality) {
  return quality === "audio" ? AUDIO_FORMATS : CONTAINERS;
}
