import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json";
import Page from "../routes/+page.svelte";
import type { DownloadStatus } from "./download.svelte";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const initial: DownloadStatus = {
  id: "opaque-id",
  phase: "preparing",
  profile: "source_audio",
  outputPath: null,
  error: null,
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
  beforeEach(() => vi.mocked(invoke).mockReset());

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
