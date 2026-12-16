import { expect, test } from "@playwright/test";

test("destination selection, cancellation, missing-folder recovery and inert idle IPC", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const calls: { command: string; args: unknown }[] = [];
    Object.defineProperty(window, "destinationCalls", { value: calls });
    let status = {
      path: "C:\\Users\\Test\\Downloads",
      source: "default",
      available: true,
      freeBytes: 1024 ** 3,
      warning: null,
      error: null as { code: string; message: string } | null,
    };
    let selections = 0;
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {
        invoke: async (command: string, args: unknown) => {
          calls.push({ command, args });
          if (command === "check_dependencies") return [];
          if (command === "get_destination") return status;
          if (command === "choose_destination") {
            selections++;
            if (selections === 2) return null;
            status = {
              ...status,
              path: "C:\\Vidéos 日本語 avec espaces <script>alert(1)</script>",
              source: "selected",
              available: true,
              error: null,
            };
            return status;
          }
          if (command === "use_default_destination") {
            status = {
              ...status,
              path: "C:\\Users\\Test\\Downloads",
              source: "default",
              available: false,
              error: {
                code: "missing",
                message:
                  "The destination folder no longer exists. Choose another folder.",
              },
            };
            return status;
          }
          throw new Error("Unexpected command");
        },
      },
    });
  });
  await page.goto("/");
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as unknown as { destinationCalls: unknown[] })
            .destinationCalls.length,
      ),
    )
    .toBe(0);
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  const section = page.getByRole("region", { name: "Download destination" });
  await expect(section.getByText(/Ready to use/)).toBeVisible();
  await section.getByRole("button", { name: "Choose folder" }).click();
  await expect(
    section.getByText(/Vidéos 日本語 avec espaces <script>/),
  ).toBeVisible();
  expect(await section.locator("script").count()).toBe(0);
  await section.getByRole("button", { name: "Choose folder" }).click();
  await expect(section.getByText(/Vidéos 日本語/)).toBeVisible();
  await section.getByRole("button", { name: "Use Downloads" }).click();
  await expect(section.getByRole("alert")).toContainText("no longer exists");
  await expect(section.getByText(/Ready to use/)).toHaveCount(0);
  await section.getByRole("button", { name: "Choose folder" }).click();
  await expect(section.getByText(/Ready to use/)).toBeVisible();
  const calls = await page.evaluate(
    () =>
      (
        window as unknown as {
          destinationCalls: { command: string; args: unknown }[];
        }
      ).destinationCalls,
  );
  expect(calls.map((call) => call.command)).toEqual([
    "get_destination",
    "check_dependencies",
    "choose_destination",
    "choose_destination",
    "use_default_destination",
    "choose_destination",
  ]);
  expect(calls.every((call) => Object.keys(call.args ?? {}).length === 0)).toBe(
    true,
  );
  // Observe an idle interval: no automatic IPC/filesystem polling.
  await page.waitForTimeout(300);
  expect(
    await page.evaluate(
      () =>
        (window as unknown as { destinationCalls: unknown[] }).destinationCalls
          .length,
    ),
  ).toBe(calls.length);
});
