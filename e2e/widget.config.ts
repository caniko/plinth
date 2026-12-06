import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:1126";

export default defineConfig({
  testDir: "./tests",
  testMatch: "widget.spec.ts",
  outputDir: "./test-results/widgets",
  use: {
    baseURL,
    browserName: "chromium",
    headless: true,
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    launchOptions: {
      executablePath: process.env.CHROMIUM_PATH || undefined,
      args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
      ignoreDefaultArgs: ["--disable-back-forward-cache"],
    },
  },
  projects: [
    { name: "desktop", use: { viewport: { width: 1440, height: 900 } } },
    { name: "mobile", use: { viewport: { width: 390, height: 844 } } },
  ],
  webServer: {
    command: "cargo run --locked --manifest-path ../Cargo.toml -p plinth-project --bin plinth-project -- dev --config fixtures/widgets/plinth-project.toml --out ../target/widget-e2e --port 1126 --no-open --no-watch",
    url: baseURL,
    timeout: 120_000,
  },
});
