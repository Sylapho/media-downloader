import { Channel, invoke } from "@tauri-apps/api/core";
import type { DownloadProfile } from "./download-profiles";
import { t, type MessageKey } from "./i18n.svelte";

export type DownloadPhase =
  | "queued"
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
  url: string;
  /** Known once the task has revalidated the media. */
  title: string | null;
  outputPath: string | null;
  error: { code: string; message: string } | null;
  progress: DownloadProgress | null;
}
/** Rust's queue: its concurrency limit and every task, oldest first. */
export interface DownloadList {
  limit: number;
  tasks: DownloadStatus[];
}
/** Read on render so the label follows the current language. */
export const phaseLabel = (phase: DownloadPhase): string =>
  t(`download.phase.${phase}`);
export const terminal = (status: DownloadStatus | null | undefined) =>
  status?.phase === "completed" ||
  status?.phase === "failed" ||
  status?.phase === "cancelled";
export const running = (status: DownloadStatus) =>
  status.phase === "preparing" ||
  status.phase === "downloading" ||
  status.phase === "post_processing";

/** Phases only move forward, so an older snapshot can never undo a newer one. */
const rank: Record<DownloadPhase, number> = {
  queued: 0,
  preparing: 1,
  downloading: 2,
  post_processing: 3,
  completed: 4,
  failed: 4,
  cancelled: 4,
};

/** Events are the primary channel; this slow check only covers a lost event. */
const FALLBACK_CHECK_MS = 5000;

export type TaskAction = "cancel" | "retry";

/**
 * Mirrors the Rust-owned queue. One channel bound to this window receives
 * every task change; the initial list rebuilds the state after a reload.
 */
export function createDownloads() {
  const tasks = $state<DownloadStatus[]>([]);
  let limit = $state(0);
  let latest = $state<string | null>(null);
  let starting = $state(false);
  let error = $state<MessageKey | null>(null);
  const actions = $state<Record<string, TaskAction>>({});
  const failures = $state<Record<string, MessageKey>>({});
  let connected = false;
  let connecting: Promise<void> | null = null;
  let channel: Channel<DownloadStatus> | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let checking = false;
  let disposed = false;

  /** Applies a snapshot unless it is older than the state already shown. */
  function apply(next: DownloadStatus) {
    if (disposed) return;
    const index = tasks.findIndex((task) => task.id === next.id);
    if (index < 0) tasks.push(next);
    else {
      const current = tasks[index];
      if (terminal(current) || rank[next.phase] < rank[current.phase]) return;
      tasks[index] = next;
    }
    schedule();
  }
  function schedule() {
    clearTimeout(timer);
    if (!disposed && tasks.some((task) => !terminal(task)))
      timer = setTimeout(() => void check(), FALLBACK_CHECK_MS);
  }
  async function check() {
    if (checking || disposed) return;
    checking = true;
    try {
      const list = await invoke<DownloadList>("list_downloads");
      limit = list.limit;
      list.tasks.forEach(apply);
      if (error === "download.error.refresh") error = null;
    } catch {
      if (!disposed) error = "download.error.refresh";
    } finally {
      checking = false;
      schedule();
    }
  }
  function connect(): Promise<void> {
    if (disposed || connected) return Promise.resolve();
    connecting ??= (async () => {
      // Changes can arrive before the initial list; they are newer than it.
      let pending: DownloadStatus[] | null = [];
      let own: Channel<DownloadStatus> | null = null;
      try {
        own = new Channel<DownloadStatus>();
        own.onmessage = (next) => {
          if (channel !== own) return;
          if (pending) pending.push(next);
          else apply(next);
        };
        channel = own;
        const list = await invoke<DownloadList>("watch_downloads", {
          onEvent: own,
        });
        if (disposed || channel !== own) return;
        limit = list.limit;
        list.tasks.forEach(apply);
        const early = pending;
        pending = null;
        early.forEach(apply);
        connected = true;
        if (error === "download.error.connect") error = null;
      } catch {
        if (!disposed) error = "download.error.connect";
        if (channel === own) channel = null;
      } finally {
        connecting = null;
      }
    })();
    return connecting;
  }
  async function act(
    id: string,
    action: TaskAction,
    command: string,
    failure: MessageKey,
  ): Promise<DownloadStatus | null> {
    if (disposed || actions[id]) return null;
    actions[id] = action;
    delete failures[id];
    try {
      const result = await invoke<DownloadStatus>(command, { downloadId: id });
      apply(result);
      return result;
    } catch {
      if (!disposed) failures[id] = failure;
      return null;
    } finally {
      delete actions[id];
    }
  }
  return {
    /** Oldest first, as Rust runs them. */
    get tasks() {
      return tasks;
    },
    get limit() {
      return limit;
    },
    /** The task most recently started from this window, if still listed. */
    get latest() {
      return tasks.find((task) => task.id === latest) ?? null;
    },
    get starting() {
      return starting;
    },
    get error() {
      return error ? t(error) : "";
    },
    action(id: string): TaskAction | null {
      return actions[id] ?? null;
    },
    failure(id: string): string {
      const key = failures[id];
      return key ? t(key) : "";
    },
    connect,
    check,
    async start(url: string, profile: DownloadProfile) {
      if (disposed || starting) return;
      starting = true;
      error = null;
      try {
        await connect();
        const created = await invoke<DownloadStatus>("create_download", {
          request: { url: url.trim(), profile },
        });
        if (disposed) return;
        apply(created);
        latest = created.id;
      } catch (reason) {
        if (!disposed)
          error =
            (reason as { code?: string } | null)?.code === "busy"
              ? "download.error.busy"
              : "download.error.start";
      } finally {
        starting = false;
      }
    },
    async cancel(id: string) {
      const task = tasks.find((task) => task.id === id);
      if (!task || terminal(task)) return;
      await act(id, "cancel", "cancel_download", "download.error.cancel");
    },
    async retry(id: string) {
      const task = tasks.find((task) => task.id === id);
      if (task?.phase !== "failed" && task?.phase !== "cancelled") return;
      const result = await act(
        id,
        "retry",
        "retry_download",
        "download.error.retry",
      );
      if (result && latest === id) latest = result.id;
    },
    dispose() {
      disposed = true;
      channel = null;
      clearTimeout(timer);
    },
  };
}
