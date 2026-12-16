import { Channel, invoke } from "@tauri-apps/api/core";
import type { DownloadProfile } from "./download-profiles";
import { t, type MessageKey } from "./i18n.svelte";

export type DownloadPhase =
  | "preparing"
  | "downloading"
  | "post_processing"
  | "completed"
  | "failed"
  | "cancelled";
/** Values reported by yt-dlp. A null total means the size is unknown. */
export interface DownloadProgress {
  downloadedBytes: number;
  totalBytes: number | null;
  totalIsEstimate: boolean;
  speedBytesPerSecond: number | null;
  etaSeconds: number | null;
  stream: number | null;
  streams: number;
}
export interface DownloadStatus {
  id: string;
  phase: DownloadPhase;
  profile: DownloadProfile;
  outputPath: string | null;
  error: { code: string; message: string } | null;
  progress: DownloadProgress | null;
}
/** Read on render so the label follows the current language. */
export const phaseLabel = (phase: DownloadPhase): string =>
  t(`download.phase.${phase}`);
export const terminal = (status: DownloadStatus | null) =>
  status?.phase === "completed" ||
  status?.phase === "failed" ||
  status?.phase === "cancelled";

/** Events are the primary channel; this slow check only covers a lost event. */
const FALLBACK_CHECK_MS = 5000;

/**
 * The backend owns execution. Rust pushes status snapshots for the single
 * opaque task ID through a channel bound to this window.
 */
export function createDownload() {
  let status = $state<DownloadStatus | null>(null);
  let starting = $state(false);
  let cancelling = $state(false);
  let error = $state<MessageKey | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;
  let checking = false;
  let channel: Channel<DownloadStatus> | null = null;

  /** Applies a snapshot of the current task; a terminal state is final. */
  function apply(next: DownloadStatus) {
    if (disposed || status?.id !== next.id || terminal(status)) return;
    status = next;
    error = null;
    if (terminal(next)) clearTimeout(timer);
  }
  function schedule() {
    clearTimeout(timer);
    if (!disposed && status && !terminal(status))
      timer = setTimeout(() => void check(), FALLBACK_CHECK_MS);
  }
  async function check() {
    if (!status || checking || disposed) return;
    const id = status.id;
    checking = true;
    try {
      apply(
        await invoke<DownloadStatus>("get_download_status", {
          downloadId: id,
        }),
      );
    } catch {
      if (!disposed && status?.id === id) error = "download.error.refresh";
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
    get cancelling() {
      return cancelling;
    },
    get active() {
      return starting || (status !== null && !terminal(status));
    },
    get error() {
      return error ? t(error) : "";
    },
    check,
    async start(url: string, profile: DownloadProfile) {
      if (disposed || starting || (status && !terminal(status))) return;
      starting = true;
      error = null;
      // Snapshots can arrive before `create_download` resolves; keep the latest.
      let early: DownloadStatus | null = null;
      const own = new Channel<DownloadStatus>();
      own.onmessage = (next) => {
        if (channel !== own) return;
        if (status?.id === next.id) apply(next);
        else early = next;
      };
      channel = own;
      try {
        const result = await invoke<DownloadStatus>("create_download", {
          request: { url: url.trim(), profile },
          onEvent: own,
        });
        if (!disposed && channel === own) {
          // Assigned by the channel callback, which TypeScript cannot track.
          const first = early as DownloadStatus | null;
          status = first?.id === result.id ? first : result;
          schedule();
        }
      } catch {
        if (!disposed) error = "download.error.start";
        if (channel === own) channel = null;
      } finally {
        starting = false;
      }
    },
    async cancel() {
      if (disposed || cancelling || !status || terminal(status)) return;
      const id = status.id;
      cancelling = true;
      try {
        const result = await invoke<DownloadStatus>("cancel_download", {
          downloadId: id,
        });
        apply(result);
      } catch {
        if (!disposed && status?.id === id) error = "download.error.cancel";
      } finally {
        cancelling = false;
      }
    },
    dispose() {
      disposed = true;
      channel = null;
      clearTimeout(timer);
    },
  };
}
