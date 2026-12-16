import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json";
import Page from "../routes/+page.svelte";
import type { DownloadStatus } from "./download.svelte";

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
/** Simulates a snapshot pushed by Rust through the latest channel. */
const push = (status: DownloadStatus) => channels.at(-1)!.onmessage(status);
const initial: DownloadStatus = {
  id: "opaque-id",
  phase: "preparing",
  profile: "source_audio",
  outputPath: null,
  error: null,
  progress: null,
};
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

describe("single managed download", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    channels.length = 0;
  });

  it("shows pushed progress without inventing a percentage, then cancels", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(fixture)
      .mockResolvedValueOnce(initial)
      .mockResolvedValueOnce({ ...initial, phase: "cancelled" });
    await preview();
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    await screen.findByText("Preparing download");
    const transfer = {
      downloadedBytes: 512 * 1024,
      totalBytes: null,
      totalIsEstimate: false,
      speedBytesPerSecond: 256 * 1024,
      etaSeconds: null,
      stream: 1,
      streams: 2,
    };
    push({ ...initial, phase: "downloading", progress: transfer });
    await screen.findByText(/512 KiB received, total size unknown/);
    expect(screen.queryByText(/%/)).toBeNull();
    const bar = screen.getByRole("progressbar", { name: "Download progress" });
    expect(bar.hasAttribute("value")).toBe(false); // indeterminate
    expect(screen.getByText(/Stream 1 of 2/).textContent).toContain(
      "256 KiB/s",
    );
    push({
      ...initial,
      phase: "downloading",
      progress: {
        ...transfer,
        totalBytes: 2048 * 1024,
        etaSeconds: 65,
      },
    });
    await screen.findByText(/512 KiB of 2 MiB \(25%\)/);
    expect(screen.getByText(/about 1:05 left/)).toBeTruthy();
    // A snapshot for another task is ignored.
    push({ ...initial, id: "other", phase: "failed" });
    expect(screen.queryByText("Download failed")).toBeNull();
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
    // Cancelled is terminal: another download can start.
    expect(
      (
        screen.getByRole("button", {
          name: "Download selected output",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
  });

  it("keeps a snapshot pushed before create_download resolves", async () => {
    let resolve!: (status: DownloadStatus) => void;
    vi.mocked(invoke)
      .mockResolvedValueOnce(fixture)
      .mockImplementationOnce(
        () => new Promise((done) => (resolve = done as typeof resolve)),
      );
    await preview();
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    push({ ...initial, phase: "post_processing" });
    resolve(initial);
    await screen.findByText("Processing output");
    expect(screen.queryByText("Preparing download")).toBeNull();
  });

  it("starts only on an explicit click, sends a profile and URL, and preserves tracking across views", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(fixture)
      .mockResolvedValueOnce(initial)
      .mockResolvedValueOnce({
        ...initial,
        phase: "completed",
        outputPath: "C:\\Téléchargements 日本語\\source.m4a",
      });
    await preview();
    expect(invoke).toHaveBeenCalledTimes(1);
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    await screen.findByText("Preparing download");
    expect(invoke).toHaveBeenCalledWith("create_download", {
      request: {
        url: "https://media.example.org/watch?a=1&b=2",
        profile: "source_audio",
      },
      onEvent: channels.at(-1),
    });
    expect(
      (
        screen.getByRole("button", {
          name: "Download selected output",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Downloads" }));
    expect(screen.getByText("Preparing download")).toBeTruthy();
    expect(screen.queryByText("Download completed")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Check status" }));
    await screen.findByText("Download completed");
    expect(invoke).toHaveBeenCalledWith("get_download_status", {
      downloadId: "opaque-id",
    });
    expect(
      screen.getByText("C:\\Téléchargements 日本語\\source.m4a"),
    ).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "New media" }));
    expect(
      (
        screen.getByRole("button", {
          name: "Download selected output",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
    await fireEvent.input(screen.getByRole("textbox"), {
      target: { value: "https://media.example.org/other" },
    });
    expect(
      screen.queryByRole("button", { name: "Download selected output" }),
    ).toBeNull();
  });

  it("keeps download and processing distinct and never presents failure as complete", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(fixture)
      .mockResolvedValueOnce(initial)
      .mockResolvedValueOnce({ ...initial, phase: "downloading" })
      .mockResolvedValueOnce({ ...initial, phase: "post_processing" })
      .mockResolvedValueOnce({
        ...initial,
        phase: "failed",
        error: {
          code: "process_failed",
          message: "The process failed. No file was published.",
        },
      });
    await preview();
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    await screen.findByText("Preparing download");
    for (const label of [
      "Downloading",
      "Processing output",
      "Download failed",
    ]) {
      await fireEvent.click(
        screen.getByRole("button", { name: "Check status" }),
      );
      await screen.findByText(label);
      expect(screen.queryByText("Download completed")).toBeNull();
    }
    expect(screen.getByRole("alert").textContent).toContain(
      "No file was published",
    );
  });

  it("bounds unknown IPC errors and allows retry after a rejected start", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(fixture)
      .mockRejectedValueOnce(
        new Error("https://signed.example?token=secret Cookie=secret"),
      )
      .mockResolvedValueOnce(initial);
    await preview();
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    await screen.findByRole("alert");
    expect(screen.getByRole("alert").textContent).not.toMatch(/secret|signed/);
    await fireEvent.click(
      screen.getByRole("button", { name: "Download selected output" }),
    );
    await waitFor(() =>
      expect(screen.getByText("Preparing download")).toBeTruthy(),
    );
  });
});
