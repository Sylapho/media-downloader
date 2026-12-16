import { invoke } from "@tauri-apps/api/core";

/** Rust maps this enum to fixed setup pages; arbitrary URLs never cross IPC. */
export function openHelp(topic: "yt_dlp" | "ffmpeg"): Promise<void> {
  return invoke("open_help", { topic });
}
