import { defineConfig } from "@playwright/test";

const stubPort = 8790;

export default defineConfig({
  testDir: "./e2e",
  workers: 1,
  fullyParallel: false,
  timeout: 60_000,
  expect: { timeout: 15_000 },
  reporter: [["list"]],
  use: { trace: "retain-on-failure", actionTimeout: 10_000 },
  projects: [
    { name: "go", testMatch: "flows.e2e.ts", use: { baseURL: "http://127.0.0.1:8791", browserName: "chromium" } },
    { name: "rust", testMatch: "flows.e2e.ts", use: { baseURL: "http://127.0.0.1:8792", browserName: "chromium" } },
    { name: "fresh-go", testMatch: "fresh.e2e.ts", use: { baseURL: "http://127.0.0.1:8795", browserName: "chromium" } },
    { name: "fresh-rust", testMatch: "fresh.e2e.ts", use: { baseURL: "http://127.0.0.1:8796", browserName: "chromium" } },
  ],
  webServer: [
    { command: "node e2e/stub-model.mjs", url: `http://127.0.0.1:${stubPort}`, reuseExistingServer: false },
    { command: "node e2e/serve.mjs go", url: "http://127.0.0.1:8791/admin/login", timeout: 600_000, reuseExistingServer: false },
    { command: "node e2e/serve.mjs rust", url: "http://127.0.0.1:8792/admin/login", timeout: 900_000, reuseExistingServer: false },
    { command: "node e2e/fresh.mjs go", url: "http://127.0.0.1:8795/admin/login", timeout: 900_000, reuseExistingServer: false },
    { command: "node e2e/fresh.mjs rust", url: "http://127.0.0.1:8796/admin/login", timeout: 1_800_000, reuseExistingServer: false },
  ],
});
