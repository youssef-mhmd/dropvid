/** Typed wrappers around the Tauri commands in `src-tauri/src/lib.rs`. */

import { invoke } from "@tauri-apps/api/core";

export type MediaKind =
  "video" | "playlist" | "channel" | "live" | "not_a_video";

/** Mirrors `dropvid_engine::providers::Validation` + its message. */
export type Validation =
  | {
      result: "supported";
      provider: string;
      provider_name: string;
      url: string;
      message: string;
    }
  | { result: "unsupported_site"; host: string; message: string }
  | {
      result: "unsupported_kind";
      provider_name: string;
      kind: MediaKind;
      message: string;
    }
  | { result: "not_a_link"; message: string };

export type SupportedLink = Extract<Validation, { result: "supported" }>;

export function validateUrl(text: string): Promise<Validation> {
  return invoke<Validation>("validate_url", { text });
}

export type AppInfo = { app: string; engine: string };

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}
