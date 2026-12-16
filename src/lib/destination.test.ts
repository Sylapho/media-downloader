import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import DestinationSettings from "./components/DestinationSettings.svelte";
import {
  createDestination,
  type DestinationStatus,
} from "./destination.svelte";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ready: DestinationStatus = {
  path: "C:\\Users\\Test\\Downloads",
  source: "default",
  available: true,
  freeBytes: 1024 ** 3,
  warning: null,
  error: null,
};

describe("native download destination", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });
  it("checks once on mount and exposes no arbitrary path argument", async () => {
    vi.mocked(invoke).mockResolvedValue(ready);
    render(DestinationSettings);
    expect(await screen.findByText(ready.path!)).toBeTruthy();
    expect(screen.getByText(/Ready to use.*1 GiB/)).toBeTruthy();
    expect(invoke).toHaveBeenCalledExactlyOnceWith("get_destination");
    expect(screen.queryByRole("textbox")).toBeNull();
    await fireEvent.click(
      screen.getByRole("button", { name: "Choose folder" }),
    );
    expect(invoke).toHaveBeenLastCalledWith("choose_destination");
    await fireEvent.click(
      screen.getByRole("button", { name: "Use Downloads" }),
    );
    expect(invoke).toHaveBeenLastCalledWith("use_default_destination");
  });
  it("keeps the previous folder after cancellation and supports Unicode text", async () => {
    const chosen = {
      ...ready,
      path: "C:\\Vidéos 日本語 avec espaces",
      source: "selected" as const,
    };
    vi.mocked(invoke).mockResolvedValueOnce(chosen).mockResolvedValueOnce(null);
    render(DestinationSettings);
    expect(await screen.findByText(chosen.path)).toBeTruthy();
    await fireEvent.click(
      screen.getByRole("button", { name: "Choose folder" }),
    );
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));
    expect(screen.getByText(chosen.path)).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
  it("displays disappeared folders and low-space guidance without claiming readiness", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({
      ...ready,
      available: false,
      error: {
        code: "missing",
        message: "Folder disappeared. Choose another folder.",
      },
    });
    render(DestinationSettings);
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Folder disappeared",
    );
    expect(screen.queryByText(/Ready to use/)).toBeNull();
    vi.mocked(invoke).mockResolvedValueOnce({
      ...ready,
      freeBytes: 1,
      warning: "Free space before downloading.",
    });
    await fireEvent.click(
      screen.getByRole("button", { name: "Check destination" }),
    );
    expect(
      await screen.findByText("Free space before downloading."),
    ).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
  it("shows actionable native failures and preserves the previous preference on failed selection", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(ready).mockRejectedValueOnce({
      code: "permission_denied",
      message: "Choose a writable folder.",
    });
    render(DestinationSettings);
    await screen.findByText(ready.path!);
    await fireEvent.click(
      screen.getByRole("button", { name: "Choose folder" }),
    );
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Choose a writable folder.",
    );
    expect(screen.getByText(ready.path!)).toBeTruthy();
  });
  it("failed rechecks clear stale readiness and sanitize unexpected IPC errors", async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(ready)
      .mockRejectedValueOnce(new Error("secret diagnostics"));
    render(DestinationSettings);
    await screen.findByText(ready.path!);
    await fireEvent.click(
      screen.getByRole("button", { name: "Check destination" }),
    );
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Open the desktop app",
    );
    expect(screen.queryByText(/secret diagnostics|Ready to use/)).toBeNull();
  });
  it("escapes paths as text, including HTML and control-like metadata", async () => {
    vi.mocked(invoke).mockResolvedValue({
      ...ready,
      path: "C:\\<img src=x onerror=alert(1)> 日本語",
    });
    const { container } = render(DestinationSettings);
    expect(await screen.findByText(/<img src=x/)).toBeTruthy();
    expect(container.querySelector("img")).toBeNull();
  });
  it("prevents concurrent checks and disables controls during the native picker", async () => {
    let resolve!: (value: DestinationStatus | null) => void;
    vi.mocked(invoke)
      .mockResolvedValueOnce(ready)
      .mockImplementationOnce(
        () =>
          new Promise((done) => {
            resolve = done;
          }),
      );
    render(DestinationSettings);
    await screen.findByText(ready.path!);
    await fireEvent.click(
      screen.getByRole("button", { name: "Choose folder" }),
    );
    for (const button of screen.getAllByRole("button"))
      expect((button as HTMLButtonElement).disabled).toBe(true);
    resolve(null);
    await waitFor(() =>
      expect(
        (
          screen.getByRole("button", {
            name: "Choose folder",
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(false),
    );
    expect(invoke).toHaveBeenCalledTimes(2);
  });
  it("the controller ignores simultaneous operations without a polling loop", async () => {
    let resolve!: (value: DestinationStatus) => void;
    vi.mocked(invoke).mockImplementationOnce(
      () =>
        new Promise((done) => {
          resolve = done;
        }),
    );
    const model = createDestination();
    const checking = model.check();
    await model.check();
    await model.choose();
    await model.reset();
    expect(invoke).toHaveBeenCalledExactlyOnceWith("get_destination");
    resolve(ready);
    await checking;
    expect(model.status).toEqual(ready);
    expect(model.busy).toBe(false);
  });
});
