import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests/ui",
  fullyParallel: false,
  workers: 1,
  outputDir: "test-results/playwright",
  reporter: "list",
  use: {
    baseURL: "http://127.0.0.1:4173",
    browserName: "chromium",
    colorScheme: "light",
    viewport: { width: 800, height: 600 },
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "node tests/ui/serve-tauri-assets.mjs",
    url: "http://127.0.0.1:4173",
    reuseExistingServer: false,
  },
});
