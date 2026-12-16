import { expect, test } from "@playwright/test";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json" with { type: "json" };

test("output radios work by keyboard without execution and retain selection across views", async ({
  page,
}) => {
  await page.addInitScript((media) => {
    const commands: string[] = [];
    Object.defineProperty(window, "__outputCommands", { value: commands });
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        invoke: async (command: string) => {
          commands.push(command);
          return { ...media, thumbnail: null };
        },
      },
    });
  }, fixture);
  await page.goto("/");
  await page.getByRole("textbox").fill("https://media.example.org/watch");
  await page.getByRole("textbox").press("Enter");
  const best = page.getByRole("radio", { name: /Original video/ });
  await expect(best).toBeChecked();
  await best.focus();
  await best.press("ArrowDown");
  await expect(page.getByRole("radio", { name: /Source audio/ })).toBeChecked();
  await expect(page.getByRole("status")).toContainText("M4A · Audio only");
  await page.getByRole("button", { name: "Downloads", exact: true }).click();
  await page.getByRole("button", { name: "New media", exact: true }).click();
  await expect(page.getByRole("radio", { name: /Source audio/ })).toBeChecked();
  expect(
    await page.evaluate(() => Reflect.get(window, "__outputCommands")),
  ).toEqual(["get_media_info"]);
  await page.getByRole("textbox").fill("https://media.example.org/other");
  await expect(page.getByRole("group", { name: "Output choices" })).toHaveCount(
    0,
  );
});

test("unavailable conversions cannot be selected under the production CSP", async ({
  page,
}) => {
  await page.addInitScript(
    (media) =>
      Object.defineProperty(window, "__TAURI_INTERNALS__", {
        value: {
          invoke: async () => ({
            ...media,
            thumbnail: null,
            downloadChoices: media.downloadChoices.map((choice) =>
              choice.profile.endsWith("_audio") &&
              choice.profile !== "source_audio"
                ? {
                    ...choice,
                    intent: null,
                    error: {
                      code: "processing_required",
                      message: "Install FFmpeg and ffprobe to use this output.",
                    },
                  }
                : choice,
            ),
          }),
        },
      }),
    fixture,
  );
  await page.goto("/");
  await page.getByRole("textbox").fill("https://media.example.org/watch");
  await page.getByRole("textbox").press("Enter");
  await expect(page.getByRole("radio", { name: /MP3 audio/ })).toBeDisabled();
  await expect(page.getByRole("radio", { name: /WAV audio/ })).toBeDisabled();
  await expect(page.getByRole("radio", { name: /Source audio/ })).toBeEnabled();
  await expect(
    page.getByText("Install FFmpeg and ffprobe to use this output."),
  ).toHaveCount(2);
});
