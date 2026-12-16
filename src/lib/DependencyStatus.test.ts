import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import StatusView from "./DependencyStatus.svelte";
import type { DependencyStatus } from "./dependencies";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const statuses: DependencyStatus[] = [
  { tool: "yt-dlp", available: true, version: "2026.10.01", error: null },
  { tool: "ffmpeg", available: true, version: "8.0.1", error: null },
  { tool: "ffprobe", available: true, version: "8.0.1", error: null },
  { tool: "deno", available: true, version: "2.3.0", error: null },
  { tool: "node", available: true, version: "22.0.0", error: null },
];

describe("dependency status", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("displays every tool, version and availability from typed IPC", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(statuses);
    render(StatusView);
    expect(await screen.findByRole("table")).toBeTruthy();
    for (const status of statuses) {
      expect(screen.getByRole("rowheader", { name: status.tool })).toBeTruthy();
    }
    expect(screen.getByText("2026.10.01")).toBeTruthy();
    expect(screen.getAllByText("8.0.1")).toHaveLength(2);
    expect(screen.getAllByText("Available")).toHaveLength(5);
    expect(invoke).toHaveBeenCalledExactlyOnceWith("check_dependencies");
  });

  it("shows actionable missing/unsupported errors and preserves detected versions", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([
      {
        ...statuses[0],
        available: false,
        version: null,
        error: {
          code: "not_found",
          message: "Install yt-dlp and add it to PATH.",
        },
      },
      statuses[1],
      {
        ...statuses[2],
        available: false,
        version: "5.1",
        error: {
          code: "unsupported_version",
          message: "Install ffprobe >= 6.0.",
        },
      },
    ]);
    render(StatusView);
    expect(
      await screen.findByText("Install yt-dlp and add it to PATH."),
    ).toBeTruthy();
    expect(screen.getByText("Not detected")).toBeTruthy();
    expect(screen.getByText("5.1")).toBeTruthy();
    expect(screen.getAllByText("Unavailable")).toHaveLength(2);
    expect(
      screen.getByRole("link", { name: "FFmpeg package" }).getAttribute("href"),
    ).toBe("https://ffmpeg.org/download.html");
  });

  it("handles IPC errors and allows retrying", async () => {
    vi.mocked(invoke)
      .mockRejectedValueOnce(new Error("IPC unavailable"))
      .mockResolvedValueOnce(statuses);
    render(StatusView);
    expect(await screen.findByRole("alert")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(await screen.findByRole("table")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it("opens setup guides through fixed help topics without navigating the WebView", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([{ ...statuses[0], available: false }])
      .mockResolvedValue(undefined);
    render(StatusView);
    const ytDlp = await screen.findByRole("link", { name: "yt-dlp" });
    const event = new MouseEvent("click", { bubbles: true, cancelable: true });
    await fireEvent(ytDlp, event);
    expect(event.defaultPrevented).toBe(true);
    expect(invoke).toHaveBeenLastCalledWith("open_help", { topic: "yt_dlp" });
    await fireEvent.click(screen.getByRole("link", { name: "FFmpeg package" }));
    expect(invoke).toHaveBeenLastCalledWith("open_help", { topic: "ffmpeg" });
  });

  it("sanitizes native help failures and preserves the dependency results", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([{ ...statuses[0], available: false }])
      .mockRejectedValueOnce(new Error("private executable path and secret"));
    render(StatusView);
    await fireEvent.click(await screen.findByRole("link", { name: "yt-dlp" }));
    expect((await screen.findByRole("alert")).textContent).toContain(
      "See the README for installation instructions",
    );
    expect(screen.queryByText(/private executable/)).toBeNull();
    expect(screen.getByRole("table")).toBeTruthy();
  });

  it("shows an explicit empty response and allows a manual recheck", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]).mockResolvedValueOnce(statuses);
    render(StatusView);
    expect(
      await screen.findByText(
        "No tool information returned. Select Check again to retry.",
      ),
    ).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(await screen.findByRole("table")).toBeTruthy();
  });

  it("disables rechecks until the current request finishes and refreshes old results", async () => {
    let resolve!: (value: DependencyStatus[]) => void;
    vi.mocked(invoke).mockImplementationOnce(
      () =>
        new Promise((done) => {
          resolve = done;
        }),
    );
    render(StatusView);
    const button = screen.getByRole("button", {
      name: "Checking dependencies…",
    }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(screen.getByRole("status").textContent).toBe(
      "Checking local tools…",
    );
    await fireEvent.click(button);
    expect(invoke).toHaveBeenCalledTimes(1);
    resolve(statuses);
    await waitFor(() => expect(button.disabled).toBe(false));
    vi.mocked(invoke).mockResolvedValueOnce(
      statuses.map((status) => ({ ...status, version: "9.0" })),
    );
    await fireEvent.click(button);
    await waitFor(() => expect(screen.getAllByText("9.0")).toHaveLength(5));
    expect(screen.queryByText("2026.10.01")).toBeNull();
  });

  it.each(["deno", "node"])(
    "accepts a %s-only runtime setup without asking to install the alternative",
    async (tool) => {
      const alternative = tool === "deno" ? "node" : "deno";
      vi.mocked(invoke).mockResolvedValueOnce(
        statuses.map((status) =>
          status.tool === alternative
            ? {
                ...status,
                available: false,
                version: null,
                error: {
                  code: "not_found",
                  message: "Install the missing alternative runtime.",
                },
              }
            : status,
        ),
      );
      render(StatusView);
      expect(await screen.findByRole("table")).toBeTruthy();
      expect(screen.getByRole("rowheader", { name: tool })).toBeTruthy();
      expect(
        screen.getByText(/An unavailable alternative does not block analysis/),
      ).toBeTruthy();
      expect(
        screen.queryByText("Install the missing alternative runtime."),
      ).toBeNull();
    },
  );

  it("shows explicit invalid runtime configuration even when the alternative is available", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(
      statuses.map((status) =>
        status.tool === "node"
          ? {
              ...status,
              available: false,
              version: null,
              error: {
                code: "invalid_configuration",
                message: "Fix MEDIA_DOWNLOADER_NODE_PATH.",
              },
            }
          : status,
      ),
    );
    render(StatusView);
    expect(
      await screen.findByText("Fix MEDIA_DOWNLOADER_NODE_PATH."),
    ).toBeTruthy();
  });
});
