import { expect, test } from "@playwright/test";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json" with { type: "json" };

test("explicit download and its stable status survive navigation under production CSP", async ({
  page,
}) => {
  await page.setViewportSize({ width: 800, height: 600 });
  await page.addInitScript((media) => {
    let checks = 0;
    const requests: unknown[] = [];
    Object.defineProperty(window, "__downloadRequests", { value: requests });
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        invoke: async (command: string, args: unknown) => {
          requests.push({ command, args });
          if (command === "get_media_info")
            return { ...media, thumbnail: null };
          const status = {
            id: "opaque-rust-id",
            phase: "preparing",
            profile: "best_video",
            outputPath: null,
            error: null,
          };
          if (command === "create_download") return status;
          if (command === "get_download_status")
            return {
              ...status,
              phase: ++checks === 1 ? "post_processing" : "completed",
              outputPath:
                checks > 1
                  ? "C:\\Téléchargements 日本語 avec espaces\\Sample.mkv"
                  : null,
            };
          throw new Error("unexpected command");
        },
      },
    });
  }, fixture);
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: "Download selected output" }),
  ).toHaveCount(0);
  await page.getByRole("textbox").fill("https://media.example.org/watch");
  await page.getByRole("textbox").press("Enter");
  await page.getByRole("button", { name: "Download selected output" }).click();
  await expect(
    page.getByRole("button", { name: "Download selected output" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Downloads", exact: true }).click();
  await expect(
    page.getByText("Processing output", { exact: true }),
  ).toBeVisible();
  await expect(
    page.getByText("Download completed", { exact: true }),
  ).toBeVisible();
  await expect(
    page.getByText("C:\\Téléchargements 日本語 avec espaces\\Sample.mkv"),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  const requests = await page.evaluate(() =>
    Reflect.get(window, "__downloadRequests"),
  );
  expect(
    requests.filter(
      (request: { command: string }) => request.command === "create_download",
    ),
  ).toEqual([
    {
      command: "create_download",
      args: {
        request: {
          url: "https://media.example.org/watch",
          profile: "best_video",
        },
      },
    },
  ]);
  expect(
    requests
      .filter(
        (request: { command: string }) =>
          request.command === "get_download_status",
      )
      .every(
        (request: { args: unknown }) =>
          JSON.stringify(request.args) ===
          JSON.stringify({ downloadId: "opaque-rust-id" }),
      ),
  ).toBe(true);
  await page.screenshot({
    path: "test-results/download-completed-800x600.png",
    fullPage: true,
  });
});
