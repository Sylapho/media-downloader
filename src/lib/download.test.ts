import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json";
import Page from "../routes/+page.svelte";
import type { DownloadList, DownloadStatus } from "./download.svelte";

const channels = vi.hoisted(
  () => [] as { onmessage: (status: unknown) => void }[],
);
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage: (status: unknown) => void = () => {};
    constructor() {
      channels.push(this);
    }
  },
}));
/** Simulates a snapshot pushed by Rust through the watched channel. */
const push = (status: DownloadStatus) => channels.at(-1)!.onmessage(status);
const initial: DownloadStatus = {
  id: "opaque-id",
  phase: "preparing",
  profile: "source_audio",
  url: "https://media.example.org/watch?a=1&b=2",
  title: null,
  outputPath: null,
  error: null,
  progress: null,
};
const empty: DownloadList = { limit: 2, tasks: [] };
type Handler = (args?: Record<string, unknown>) => unknown;
let backend: Record<string, Handler>;

async function preview() {
  render(Page);
  const input = screen.getByRole("textbox");
  await fireEvent.input(input, {
    target: { value: "  https://media.example.org/watch?a=1&b=2  " },
  });
  await fireEvent.submit(input.closest("form")!);
  await screen.findByRole("button", { name: "Download selected output" });
  await fireEvent.click(screen.getByRole("radio", { name: /Source audio/ }));
}
const startButton = () =>
  screen.getByRole("button", {
    name: "Download selected output",
  }) as HTMLButtonElement;

describe("download queue", () => {
  beforeEach(() => {
    channels.length = 0;
    backend = {
      get_media_info: () => fixture,
      watch_downloads: () => empty,
      list_downloads: () => empty,
      create_download: () => initial,
    };
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      const handler = backend[command];
      if (!handler) throw new Error(`unexpected command ${command}`);
      return handler(args as Record<string, unknown>);
    });
  });

  it("shows pushed progress without inventing a percentage, cancels, then retries", async () => {
    backend.cancel_download = () => ({ ...initial, phase: "cancelled" });
    backend.retry_download = () => ({
      ...initial,
      id: "retried-id",
      phase: "queued",
    });
    await preview();
    await fireEvent.click(startButton());
    await screen.findByText("Preparing download");
    // Until the metadata is revalidated, the card is named by its URL.
    expect(
      screen.getByRole("heading", { name: initial.url, level: 3 }),
    ).toBeTruthy();
    const transfer = {
      downloadedBytes: 512 * 1024,
      totalBytes: null,
      totalIsEstimate: false,
      speedBytesPerSecond: 256 * 1024,
      etaSeconds: null,
      stream: 1,
      streams: 2,
    };
    push({
      ...initial,
      phase: "downloading",
      title: "Fixture title",
      progress: transfer,
    });
    await screen.findByText(/512 KiB received, total size unknown/);
    expect(
      screen.getByRole("heading", { name: "Fixture title", level: 3 }),
    ).toBeTruthy();
    expect(screen.queryByText(/%/)).toBeNull();
    const bar = screen.getByRole("progressbar", { name: "Download progress" });
    expect(bar.hasAttribute("value")).toBe(false); // indeterminate
    expect(screen.getByText(/Stream 1 of 2/).textContent).toContain(
      "256 KiB/s",
    );
    push({
      ...initial,
      phase: "downloading",
      progress: { ...transfer, totalBytes: 2048 * 1024, etaSeconds: 65 },
    });
    await screen.findByText(/512 KiB of 2 MiB \(25%\)/);
    expect(screen.getByText(/about 1:05 left/)).toBeTruthy();
    // An older snapshot cannot move the task backwards.
    push({ ...initial, phase: "preparing" });
    expect(screen.queryByText("Preparing download")).toBeNull();
    await fireEvent.click(
      screen.getByRole("button", { name: "Cancel download" }),
    );
    await screen.findByText("Download cancelled");
    expect(invoke).toHaveBeenCalledWith("cancel_download", {
      downloadId: "opaque-id",
    });
    expect(screen.getByText(/No file was published/)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Cancel download" }),
    ).toBeNull();
    // A late progress snapshot cannot revive a cancelled task.
    push({ ...initial, phase: "downloading", progress: transfer });
    expect(screen.getByText("Download cancelled")).toBeTruthy();
    expect(screen.queryByRole("progressbar")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByText("Waiting in queue");
    expect(invoke).toHaveBeenCalledWith("retry_download", {
      downloadId: "opaque-id",
    });
    expect(
      screen.getByText("Starts automatically when a download slot is free."),
    ).toBeTruthy();
  });

  it("keeps a snapshot pushed before create_download resolves", async () => {
    let resolve!: (status: DownloadStatus) => void;
    backend.create_download = () =>
      new Promise((done) => (resolve = done as typeof resolve));
    await preview();
    await fireEvent.click(startButton());
    push({ ...initial, phase: "post_processing" });
    resolve(initial);
    await screen.findByText("Processing output");
    expect(screen.queryByText("Preparing download")).toBeNull();
  });

  it("starts only on an explicit click, sends a profile and URL, queues several and keeps them across views", async () => {
    await preview();
    expect(invoke).not.toHaveBeenCalledWith(
      "create_download",
      expect.anything(),
    );
    // Nothing is watched before downloads are used.
    expect(invoke).toHaveBeenCalledTimes(1);
    await fireEvent.click(startButton());
    await screen.findByText("Preparing download");
    expect(invoke).toHaveBeenCalledWith("watch_downloads", {
      onEvent: channels[0],
    });
    expect(invoke).toHaveBeenCalledWith("create_download", {
      request: {
        url: "https://media.example.org/watch?a=1&b=2",
        profile: "source_audio",
      },
    });
    // A running download does not block queueing another one.
    expect(startButton().disabled).toBe(false);
    backend.create_download = () => ({
      ...initial,
      id: "second-id",
      phase: "queued",
    });
    await fireEvent.click(startButton());
    await screen.findByText("Waiting in queue");
    await fireEvent.click(screen.getByRole("button", { name: "Downloads" }));
    const list = screen.getByRole("list", { name: "Download list" });
    const cards = list.querySelectorAll("li");
    expect(cards).toHaveLength(2);
    expect(cards[0].textContent).toContain("Waiting in queue");
    expect(cards[1].textContent).toContain("Preparing download");
    expect(screen.getByText("1 of 2 running · 1 waiting")).toBeTruthy();
    push({
      ...initial,
      phase: "completed",
      outputPath: "C:\\Téléchargements 日本語\\source.m4a",
    });
    await screen.findByText("Download completed");
    expect(
      screen.getByText("C:\\Téléchargements 日本語\\source.m4a"),
    ).toBeTruthy();
    expect(screen.getByText("0 of 2 running · 1 waiting")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "New media" }));
    expect(startButton().disabled).toBe(false);
    await fireEvent.input(screen.getByRole("textbox"), {
      target: { value: "https://media.example.org/other" },
    });
    expect(
      screen.queryByRole("button", { name: "Download selected output" }),
    ).toBeNull();
  });

  it("rebuilds the queue from Rust after a reload, including changes sent during the request", async () => {
    let resolve!: (list: DownloadList) => void;
    backend.watch_downloads = () =>
      new Promise((done) => (resolve = done as typeof resolve));
    render(Page);
    await fireEvent.click(screen.getByRole("button", { name: "Downloads" }));
    // Sent after the snapshot was taken but received before it.
    push({ ...initial, phase: "downloading" });
    resolve({
      limit: 2,
      tasks: [
        { ...initial, id: "done", phase: "completed", outputPath: "C:\\a.m4a" },
        { ...initial, phase: "preparing" },
        { ...initial, id: "waiting", phase: "queued" },
      ],
    });
    await screen.findByText("1 of 2 running · 1 waiting");
    const cards = screen
      .getByRole("list", { name: "Download list" })
      .querySelectorAll("li");
    expect(
      [...cards].map((card) =>
        card.querySelector("[role=status]")?.textContent?.trim(),
      ),
    ).toEqual(["Waiting in queue", "Downloading", "Download completed"]);
  });

  it("keeps download and processing distinct and never presents failure as complete", async () => {
    await preview();
    await fireEvent.click(startButton());
    await screen.findByText("Preparing download");
    for (const phase of ["downloading", "post_processing"] as const) {
      push({ ...initial, phase });
      await screen.findByText(
        phase === "downloading" ? "Downloading" : "Processing output",
      );
      expect(screen.queryByText("Download completed")).toBeNull();
    }
    push({
      ...initial,
      phase: "failed",
      error: {
        code: "process_failed",
        message: "The process failed. No file was published.",
      },
    });
    await screen.findByText("Download failed");
    expect(screen.queryByText("Download completed")).toBeNull();
    expect(screen.getByRole("alert").textContent).toContain(
      "No file was published",
    );
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Open settings" })).toBeTruthy();
  });

  it("bounds unknown IPC errors, reports a full queue and recovers a lost connection", async () => {
    let connection = 0;
    backend.watch_downloads = () => {
      connection += 1;
      if (connection === 1) throw new Error("bridge unavailable");
      return empty;
    };
    backend.create_download = () => {
      throw new Error("https://signed.example?token=secret Cookie=secret");
    };
    await preview();
    await fireEvent.click(screen.getByRole("button", { name: "Downloads" }));
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain(
        "Could not load the download queue",
      ),
    );
    await fireEvent.click(screen.getByRole("button", { name: "New media" }));
    await fireEvent.click(startButton());
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain(
        "Could not start the download",
      ),
    );
    // Starting retried the lost subscription.
    expect(connection).toBe(2);
    expect(screen.getByRole("alert").textContent).not.toMatch(/secret|signed/);
    backend.create_download = () => {
      throw { code: "busy", message: "full" };
    };
    await fireEvent.click(startButton());
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain(
        "The download queue is full",
      ),
    );
    backend.create_download = () => initial;
    await fireEvent.click(startButton());
    await screen.findByText("Preparing download");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
