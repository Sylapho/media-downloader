import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import Page from "./+page.svelte";
import { i18n } from "$lib/i18n.svelte";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage = () => {};
  },
}));

describe("desktop workspace", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    i18n.locale = "en";
    localStorage.clear();
  });

  it("renders named sections and accessible controls without starting media work", async () => {
    render(Page);
    expect(
      screen.getByRole("navigation", { name: "Main navigation" }),
    ).toBeTruthy();
    expect(screen.getByRole("main")).toBeTruthy();
    expect(screen.getByRole("region", { name: "Media preview" })).toBeTruthy();
    expect(screen.getByRole("region", { name: "Downloads" })).toBeTruthy();
    const input = screen.getByRole("textbox", { name: "Public media URL" });
    expect(input.getAttribute("aria-describedby")).toBe("url-help");
    await fireEvent.input(input, {
      target: { value: "https://media.example.org/watch" },
    });
    await fireEvent.keyDown(input, { key: "Enter" });
    const preview = screen.getByRole("button", {
      name: "Preview media",
    }) as HTMLButtonElement;
    expect(preview.disabled).toBe(false);
    expect(invoke).not.toHaveBeenCalled();
    expect(screen.queryByText(/Welcome to Tauri|Greet|Vite Logo/)).toBeNull();
  });

  it("navigates to empty downloads, moves focus and preserves the entered URL", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ limit: 2, tasks: [] });
    render(Page);
    await fireEvent.input(screen.getByRole("textbox"), {
      target: { value: "https://media.example.org/watch" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: "View downloads" }),
    );
    const heading = await screen.findByRole("heading", {
      name: "Downloads",
      level: 1,
    });
    expect(document.activeElement).toBe(heading);
    expect(screen.getByText("Your queue is clear")).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: "Downloads" })
        .getAttribute("aria-current"),
    ).toBe("page");
    await fireEvent.click(
      screen.getByRole("button", { name: "Back to new media" }),
    );
    expect((screen.getByRole("textbox") as HTMLInputElement).value).toBe(
      "https://media.example.org/watch",
    );
    // Opening Downloads only subscribes to the Rust queue.
    expect(invoke).toHaveBeenCalledExactlyOnceWith("watch_downloads", {
      onEvent: expect.anything(),
    });
  });

  it("checks dependencies only when settings opens and announces IPC errors", async () => {
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "get_destination")
        return {
          path: null,
          source: "default",
          available: false,
          freeBytes: null,
          warning: null,
          error: null,
        };
      throw new Error("IPC unavailable");
    });
    render(Page);
    expect(invoke).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("check_dependencies");
    expect(invoke).toHaveBeenCalledWith("get_destination");
    expect(invoke).toHaveBeenCalledTimes(2);
    expect(document.activeElement).toBe(
      screen.getByRole("heading", { name: "Settings", level: 1 }),
    );
    expect(
      screen.getByRole("radio", { name: /English/ }).getAttribute("value"),
    ).toBe("en");
  });

  it("switches the interface language and remembers the choice", async () => {
    vi.mocked(invoke).mockImplementation(async (command) =>
      command === "check_dependencies" ? [] : null,
    );
    render(Page);
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const french = screen.getByRole("radio", { name: /Français/ });
    expect((french as HTMLInputElement).checked).toBe(false);
    await fireEvent.click(french);
    expect(
      await screen.findByRole("heading", { name: "Paramètres", level: 1 }),
    ).toBeTruthy();
    expect(document.documentElement.lang).toBe("fr");
    expect(localStorage.getItem("media-downloader.locale")).toBe("fr");
    expect(
      screen.getByRole("navigation", { name: "Navigation principale" }),
    ).toBeTruthy();
    await fireEvent.click(screen.getByRole("radio", { name: /English/ }));
    expect(
      await screen.findByRole("heading", { name: "Settings", level: 1 }),
    ).toBeTruthy();
    expect(localStorage.getItem("media-downloader.locale")).toBe("en");
  });
});
