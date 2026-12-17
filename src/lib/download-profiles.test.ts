import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, it, vi } from "vitest";
import rawFixture from "../../src-tauri/tests/fixtures/media-preview.json";
import type { MediaInfo } from "./media-info";
import { outputSummary, processingDescription } from "./download-profiles";
import Page from "../routes/+page.svelte";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage = () => {};
  },
}));
const fixture = rawFixture as MediaInfo;
beforeEach(() => {
  vi.mocked(invoke).mockReset();
});
async function preview(media: MediaInfo = fixture) {
  vi.mocked(invoke).mockResolvedValueOnce(media);
  render(Page);
  const input = screen.getByRole("textbox");
  await fireEvent.input(input, {
    target: { value: "https://media.example.org/watch" },
  });
  await fireEvent.submit(input.closest("form")!);
  await screen.findByRole("heading", { name: fixture.title! });
}

it("renders selectable planned outputs with honest merge, direct and conversion descriptions", async () => {
  await preview();
  const group = screen.getByRole("group", { name: "Output choices" });
  expect(within(group).getAllByRole("radio")).toHaveLength(4);
  expect(
    (
      within(group).getByRole("radio", {
        name: /Original video/,
      }) as HTMLInputElement
    ).checked,
  ).toBe(true);
  await fireEvent.click(
    within(group).getByRole("radio", { name: /Source audio/ }),
  );
  expect(screen.getByRole("status").textContent).toContain("M4A · Audio only");
  expect(screen.getByRole("status").textContent).toContain("No conversion");
  await fireEvent.click(
    within(group).getByRole("radio", { name: /MP3 audio/ }),
  );
  expect(screen.getByRole("status").textContent).toContain(
    "Re-encoding is lossy",
  );
  await fireEvent.click(
    within(group).getByRole("radio", { name: /WAV audio/ }),
  );
  expect(screen.getByRole("status").textContent).toContain(
    "does not restore lost detail",
  );
  expect(invoke).toHaveBeenCalledExactlyOnceWith("get_media_info", {
    url: "https://media.example.org/watch",
  });
  expect(
    screen.queryByRole("button", {
      name: /Download now|Convert now|Start download/,
    }),
  ).toBeNull();
});

it("keeps the profile across local navigation and clears it when the media URL changes", async () => {
  await preview();
  await fireEvent.click(screen.getByRole("radio", { name: /Source audio/ }));
  await fireEvent.click(screen.getByRole("button", { name: "Downloads" }));
  await fireEvent.click(screen.getByRole("button", { name: "New media" }));
  expect(
    (screen.getByRole("radio", { name: /Source audio/ }) as HTMLInputElement)
      .checked,
  ).toBe(true);
  await fireEvent.input(screen.getByRole("textbox"), {
    target: { value: "https://media.example.org/next" },
  });
  expect(screen.queryByRole("group", { name: "Output choices" })).toBeNull();
  // Analysis once, plus the queue subscription made by opening Downloads.
  expect(invoke).toHaveBeenCalledTimes(2);
});

it.each([
  "processing_required",
  "live_unsupported",
  "drm_unsupported",
  "no_formats",
] as const)(
  "disables unavailable outputs and displays %s guidance",
  async (code) => {
    const media = {
      ...fixture,
      downloadChoices: fixture.downloadChoices.map((choice) => ({
        ...choice,
        intent: null,
        error: { code, message: `Unavailable: ${code}` },
      })),
    };
    await preview(media);
    const radios = screen.getAllByRole("radio") as HTMLInputElement[];
    expect(radios.every((radio) => radio.disabled && !radio.checked)).toBe(
      true,
    );
    expect(screen.getAllByText(`Unavailable: ${code}`)).toHaveLength(4);
    expect(screen.queryByRole("status")).toBeNull();
  },
);

it("labels selected silent video without implying sound and distinguishes fallback containers", async () => {
  const output = {
    ...fixture.downloadChoices[0].intent!.alternatives[0],
    processing: "direct" as const,
    hasAudio: false,
    audioCodec: null,
    container: "mp4",
  };
  expect(outputSummary(output)).toContain("Video only — no sound");
  expect(processingDescription(output)).toContain("No conversion");
  const intent = {
    ...fixture.downloadChoices[0].intent!,
    alternatives: [output, { ...output, container: "webm", height: 720 }],
  };
  await preview({
    ...fixture,
    downloadChoices: [{ ...fixture.downloadChoices[0], intent }],
  });
  expect(screen.getByRole("status").textContent).toContain(
    "MP4 · Video only — no sound",
  );
  expect(screen.getByRole("list").textContent).toContain(
    "WEBM · Video only — no sound",
  );
});
