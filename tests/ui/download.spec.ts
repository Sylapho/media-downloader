import { expect, test, type Page } from "@playwright/test";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json" with { type: "json" };

/**
 * Mocks the Tauri IPC, including `transformCallback`, which backs the
 * `Channel` Rust uses to push status snapshots. `plan` lists the snapshots
 * pushed after `create_download`, with their delay in milliseconds.
 */
async function mockTauri(
  page: Page,
  plan: { delay: number; status: Record<string, unknown> }[],
) {
  await page.addInitScript(
    ({ media, plan }) => {
      const requests: unknown[] = [];
      const callbacks = new Map<number, (message: unknown) => void>();
      let nextCallback = 1;
      const base = {
        id: "opaque-rust-id",
        phase: "preparing",
        profile: "best_video",
        outputPath: null,
        error: null,
        progress: null,
      };
      Object.defineProperty(window, "__downloadRequests", { value: requests });
      Object.defineProperty(window, "__TAURI_INTERNALS__", {
        value: {
          transformCallback: (callback: (message: unknown) => void) => {
            const id = nextCallback++;
            callbacks.set(id, callback);
            return id;
          },
          invoke: async (command: string, args: unknown) => {
            // JSON form: a Channel serializes to its `__CHANNEL__:<id>` handle.
            const sent = JSON.parse(JSON.stringify(args ?? null));
            requests.push({ command, args: sent });
            if (command === "get_media_info")
              return { ...media, thumbnail: null };
            if (command === "create_download") {
              const channel = callbacks.get(
                Number(String(sent.onEvent).split(":")[1]),
              )!;
              plan.forEach(({ delay, status }, index) =>
                setTimeout(
                  () => channel({ index, message: { ...base, ...status } }),
                  delay,
                ),
              );
              return base;
            }
            if (command === "cancel_download")
              return { ...base, phase: "cancelled" };
            if (command === "get_download_status") return base;
            throw new Error("unexpected command");
          },
        },
      });
    },
    { media: fixture, plan },
  );
}

async function startDownload(page: Page) {
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: "Download selected output" }),
  ).toHaveCount(0);
  await page.getByRole("textbox").fill("https://media.example.org/watch");
  await page.getByRole("textbox").press("Enter");
  await page.getByRole("button", { name: "Download selected output" }).click();
}

const requestsOf = async (page: Page, command: string) =>
  (
    (await page.evaluate(() => Reflect.get(window, "__downloadRequests"))) as {
      command: string;
      args: unknown;
    }[]
  ).filter((request) => request.command === command);

test("explicit download and its pushed status survive navigation under production CSP", async ({
  page,
}) => {
  await page.setViewportSize({ width: 800, height: 600 });
  await mockTauri(page, [
    { delay: 400, status: { phase: "post_processing" } },
    {
      delay: 1200,
      status: {
        phase: "completed",
        outputPath: "C:\\Téléchargements 日本語 avec espaces\\Sample.mkv",
      },
    },
  ]);
  await startDownload(page);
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
  const created = await requestsOf(page, "create_download");
  expect(created).toHaveLength(1);
  expect(created[0].args).toEqual({
    request: { url: "https://media.example.org/watch", profile: "best_video" },
    onEvent: expect.stringMatching(/^__CHANNEL__:\d+$/),
  });
  // Events replace polling: no status request was needed to reach the end.
  expect(await requestsOf(page, "get_download_status")).toHaveLength(0);
  await page.screenshot({
    path: "test-results/download-completed-800x600.png",
    fullPage: true,
  });
});

for (const size of [
  { width: 800, height: 600 },
  { width: 320, height: 640 },
]) {
  test(`live progress and cancellation at ${size.width}x${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    const progress = {
      downloadedBytes: 3.5 * 1024 ** 2,
      totalBytes: 14 * 1024 ** 2,
      totalIsEstimate: false,
      speedBytesPerSecond: 1.2 * 1024 ** 2,
      etaSeconds: 9,
      stream: 1,
      streams: 2,
    };
    await mockTauri(page, [
      { delay: 200, status: { phase: "downloading", progress } },
      // Arrives after cancellation: must not revive the task.
      { delay: 2500, status: { phase: "downloading", progress } },
    ]);
    await startDownload(page);
    const bar = page.getByRole("progressbar", { name: "Download progress" });
    await expect(bar).toBeVisible();
    await expect(bar).toHaveAttribute(
      "value",
      String(progress.downloadedBytes),
    );
    await expect(
      page.getByText(
        "Stream 1 of 2 · 3.5 MiB of 14 MiB (25%) · 1.2 MiB/s · about 0:09 left",
      ),
    ).toBeVisible();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.screenshot({
      path: `test-results/download-progress-${size.width}x${size.height}.png`,
      fullPage: true,
    });
    await page.getByRole("button", { name: "Cancel download" }).click();
    await expect(
      page.getByText("Download cancelled", { exact: true }),
    ).toBeVisible();
    await expect(bar).toHaveCount(0);
    await page.waitForTimeout(2600);
    await expect(
      page.getByText("Download cancelled", { exact: true }),
    ).toBeVisible();
    await expect(page.getByRole("progressbar")).toHaveCount(0);
    expect(await requestsOf(page, "cancel_download")).toEqual([
      { command: "cancel_download", args: { downloadId: "opaque-rust-id" } },
    ]);
    await expect(
      page.getByRole("button", { name: "Download selected output" }),
    ).toBeEnabled();
  });
}
