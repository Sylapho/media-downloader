import { invoke } from "@tauri-apps/api/core";
import type { DownloadProfile } from "./download-profiles";

export type DownloadPhase =
  "preparing" | "downloading" | "post_processing" | "completed" | "failed";
export interface DownloadStatus {
  id: string;
  phase: DownloadPhase;
  profile: DownloadProfile;
  outputPath: string | null;
  error: { code: string; message: string } | null;
}
export const phaseLabels: Record<DownloadPhase, string> = {
  preparing: "Preparing download",
  downloading: "Downloading",
  post_processing: "Processing output",
  completed: "Download completed",
  failed: "Download failed",
};
const terminal = (status: DownloadStatus | null) =>
  status?.phase === "completed" || status?.phase === "failed";

/** The backend owns execution. Poll only the single opaque ID returned by Rust. */
export function createDownload() {
  let status = $state<DownloadStatus | null>(null);
  let starting = $state(false);
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;
  let checking = false;
  function schedule() {
    clearTimeout(timer);
    if (!disposed && status && !terminal(status))
      timer = setTimeout(() => void check(), 750);
  }
  async function check() {
    if (!status || checking || disposed) return;
    const id = status.id;
    checking = true;
    try {
      const result = await invoke<DownloadStatus>("get_download_status", {
        downloadId: id,
      });
      if (!disposed && status?.id === id) {
        status = result;
        error = "";
      }
    } catch {
      if (!disposed)
        error =
          "Could not refresh the download status. Check the desktop connection and try again.";
    } finally {
      checking = false;
      schedule();
    }
  }
  return {
    get status() {
      return status;
    },
    get starting() {
      return starting;
    },
    get active() {
      return starting || (status !== null && !terminal(status));
    },
    get error() {
      return error;
    },
    check,
    async start(url: string, profile: DownloadProfile) {
      if (disposed || starting || (status && !terminal(status))) return;
      starting = true;
      error = "";
      try {
        const result = await invoke<DownloadStatus>("create_download", {
          request: { url: url.trim(), profile },
        });
        if (!disposed) {
          status = result;
          schedule();
        }
      } catch {
        if (!disposed)
          error =
            "Could not start the download. Check the media selection, destination and tools in Settings, then try again.";
      } finally {
        starting = false;
      }
    },
    dispose() {
      disposed = true;
      clearTimeout(timer);
    },
  };
}
