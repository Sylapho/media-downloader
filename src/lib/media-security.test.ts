import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { expect, it, vi } from "vitest";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json";
import { thumbnailUrl } from "./media-display";
import Page from "../routes/+page.svelte";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it.each([
  "file:///C:/secret",
  "http://i.ytimg.com/cover.jpg",
  "https://127.0.0.1/private",
  "https://[::1]/private",
  "https://metadata.google.internal/private",
  "https://localhost/private",
  "https://i.ytimg.com.evil.example/cover.jpg",
  "https://i.ytimg.com:8443/cover.jpg",
  "https://user:secret@i.ytimg.com/cover.jpg",
  "javascript:alert(1)",
  "data:image/svg+xml,evil",
  "blob:https://i.ytimg.com/evil",
  "https://i.ytimg.com/\ncover.jpg",
])("rejects unsafe thumbnail %s", (url) => {
  expect(thumbnailUrl(url)).toBeNull();
});

it.each([
  "https://i.ytimg.com/vi/id/hqdefault.jpg",
  "https://i.vimeocdn.com/video/123.jpg",
  "https://I.YTIMG.COM:443/cover.jpg",
])("allows approved HTTPS thumbnail %s", (url) => {
  expect(thumbnailUrl(url)).toBe(new URL(url).href);
});

it("renders hostile metadata as text and never creates commands, links, frames or executable content", async () => {
  vi.mocked(invoke).mockReset();
  const hostile =
    '<script>invoke("plugin:shell|execute",{program:"cmd"})</script><a href="file:///C:/secret">open</a>';
  vi.mocked(invoke).mockResolvedValueOnce({
    ...fixture,
    title: hostile,
    uploader: hostile,
    thumbnail: "https://localhost/private.svg",
    formats: [
      {
        ...fixture.formats[0],
        formatId: hostile,
        formatNote: hostile,
        audioCodec: hostile,
        extension: hostile,
      },
    ],
  });
  render(Page);
  const input = screen.getByRole("textbox");
  await fireEvent.input(input, {
    target: { value: "https://www.youtube.com/watch?v=fixture" },
  });
  await fireEvent.submit(input.closest("form")!);
  expect(await screen.findByRole("heading", { name: hostile })).toBeTruthy();
  const preview = screen.getByRole("region", { name: "Media preview" });
  expect(preview.querySelectorAll("script,iframe,object,a,img")).toHaveLength(
    0,
  );
  expect(within(preview).getByText("Thumbnail unavailable")).toBeTruthy();
  expect(invoke).toHaveBeenCalledExactlyOnceWith("get_media_info", {
    url: "https://www.youtube.com/watch?v=fixture",
  });
});
