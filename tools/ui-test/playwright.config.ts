// The browser tests of every UI: a project for each app that has test/ui.ts,
// named after it. Each expects the app's site in its dist/.
import { existsSync, readdirSync } from "node:fs";
import { defineConfig } from "@playwright/test";

const apps = new URL("../../apps/", import.meta.url);
// localhost, so that the pages get what only secure ones do.
const server = "http://localhost:4173";

export default defineConfig({
  projects: readdirSync(apps)
    .filter((app) => existsSync(new URL(`${app}/test/ui.ts`, apps)))
    .map((app) => ({
      name: app,
      testDir: new URL(`${app}/test`, apps).pathname,
      testMatch: "ui.ts",
      use: { baseURL: `${server}/${app}/dist/` },
    })),
  // CI shards by test, not by file.
  fullyParallel: true,
  // sand's server listens on a fixed port, and more at once on one machine
  // slow each other down for little gain.
  workers: 1,
  // Only there for hangs.
  timeout: 60_000,
  forbidOnly: !!process.env["CI"],
  // Names each test in CI's log.
  reporter: "list",
  // WebGL without a GPU.
  use: { launchOptions: { args: ["--enable-unsafe-swiftshader"] } },
  // One server for every site. esbuild is here already.
  webServer: {
    command: "pnpm exec esbuild --servedir=../../apps --serve=localhost:4173 --log-level=warning",
    url: server,
  },
});
