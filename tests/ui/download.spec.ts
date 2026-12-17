import { expect, test, type Page } from "@playwright/test";
import fixture from "../../src-tauri/tests/fixtures/media-preview.json" with { type: "json" };

/**
 * Mocks the Tauri IPC, including `transformCallback`, which backs the
 * `Channel` Rust uses to push task snapshots once `watch_downloads` is
 * called. `plan` lists the snapshots pushed after the first
 * `create_download`, with their delay in milliseconds.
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
      let watcher: ((message: unknown) => void) | undefined;
      let created = 0;
      let index = 0;
      const base = {
        id: "opaque-rust-id",
        phase: "preparing",
        profile: "best_video",
        url: "https://media.example.org/watch",
        title: null,
        outputPath: null,
        error: null,
        progress: null,
      };
      const push = (status: Record<string, unknown>) =>
        watcher?.({ index: index++, message: { ...base, ...status } });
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
            if (command === "watch_downloads") {
              watcher = callbacks.get(
                Number(String(sent.onEvent).split(":")[1]),
              );
              return { limit: 2, tasks: [] };
            }
            if (command === "list_downloads") return { limit: 2, tasks: [] };
            if (command === "create_download") {
              created += 1;
              if (created > 1)
                return { ...base, id: `queued-${created}`, phase: "queued" };
              plan.forEach(({ delay, status }) =>
                setTimeout(() => push(status), delay),
              );
              return base;
            }
            if (command === "cancel_download")
              return { ...base, phase: "cancelled" };
            if (command === "retry_download")
              return { ...base, id: "retried-id", phase: "queued" };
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
const fitsWidth = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

for (const size of [
  { width: 800, height: 600 },
  { width: 320, height: 640 },
]) {
  test(`queued downloads and their pushed statuses survive navigation under production CSP at ${size.width}x${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await mockTauri(page, [
      {
        delay: 400,
        status: { phase: "post_processing", title: "Sample title" },
      },
      {
        delay: 1200,
        status: {
          phase: "completed",
          title: "Sample title",
          outputPath: "C:\\Téléchargements 日本語 avec espaces\\Sample.mkv",
        },
      },
      { delay: 1300, status: { id: "queued-2", phase: "preparing" } },
    ]);
    await startDownload(page);
    const start = page.getByRole("button", {
      name: "Download selected output",
    });
    // A running download does not block queueing another one.
    await expect(start).toBeEnabled();
    await start.click();
    await expect(
      page.getByText("Waiting in queue", { exact: true }),
    ).toBeVisible();
    await page.getByRole("button", { name: "Downloads", exact: true }).click();
    const cards = page
      .getByRole("list", { name: "Download list" })
      .getByRole("listitem");
    await expect(cards).toHaveCount(2);
    await expect(cards.nth(1)).toContainText("Processing output");
    await expect(
      cards.nth(1).getByRole("heading", { name: "Sample title" }),
    ).toBeVisible();
    await expect(cards.nth(1)).toContainText("Download completed");
    await expect(
      page.getByText("C:\\Téléchargements 日本語 avec espaces\\Sample.mkv"),
    ).toBeVisible();
    await expect(cards.nth(0)).toContainText("Preparing download");
    await expect(page.getByText("1 of 2 running · 0 waiting")).toBeVisible();
    expect(await fitsWidth(page)).toBe(true);
    const created = await requestsOf(page, "create_download");
    expect(created).toHaveLength(2);
    expect(created[0].args).toEqual({
      request: {
        url: "https://media.example.org/watch",
        profile: "best_video",
      },
    });
    const watched = await requestsOf(page, "watch_downloads");
    expect(watched).toHaveLength(1);
    expect(watched[0].args).toEqual({
      onEvent: expect.stringMatching(/^__CHANNEL__:\d+$/),
    });
    // Events replace polling: no status request was needed to reach the end.
    expect(await requestsOf(page, "get_download_status")).toHaveLength(0);
    await page.screenshot({
      path: `test-results/download-queue-${size.width}x${size.height}.png`,
      fullPage: true,
    });
  });

  test(`live progress, cancellation and retry at ${size.width}x${size.height}`, async ({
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
    expect(await fitsWidth(page)).toBe(true);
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
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(
      page.getByText("Waiting in queue", { exact: true }),
    ).toBeVisible();
    expect(await requestsOf(page, "retry_download")).toEqual([
      { command: "retry_download", args: { downloadId: "opaque-rust-id" } },
    ]);
  });
}
