// The browser test that every UI in the repo has. It serves the built site,
// opens it at phone and desktop sizes, and fails on errors in the page.
// Screenshots go beside the site, in screenshots/, for a person or an agent to
// look at. They aren't compared with old ones.
//
// CI gives each test a job of its own: UI_LIST=<file> adds each test's name to
// the file instead of running it, and UI_TEST=<name> runs only that one.
import assert from "node:assert/strict";
import { appendFileSync } from "node:fs";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";
import { test, type TestContext } from "node:test";
import { chromium, devices, type Page } from "playwright";

const TYPES: Record<string, string> = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
};
const SIZES = {
  phone: devices["iPhone 13"],
  desktop: { viewport: { width: 1280, height: 720 } },
};
// A test that takes longer has to be split. Its CI job has 50s, setup included,
// and the same test can take a third longer from one run to the next.
const TIMEOUT = 30_000;
// Without a GPU, a page that draws WebGL on every frame takes most of the
// machine, and everything else in the test waits for it. Longer between frames
// than 50ms would slow sand's world down.
const FRAME = 40;

export type Ui = {
  /** A new visitor, at the site's front page or `path`. */
  open(size: keyof typeof SIZES, path?: string): Promise<Page>;
  /** Save screenshots/<name>.png. */
  shot(page: Page, name: string): Promise<void>;
  /** For whatever the test starts, to stop it afterwards. */
  after: TestContext["after"];
};

export type Site = {
  /** The directory that the build writes. */
  dist: URL;
  /** Text to replace in what is served, such as a live server's address. */
  replace?: [string, string][];
};

const names = new Set<string>();
const { UI_LIST: list, UI_TEST: only } = process.env;
// A name that matches no test must not pass.
process.on("exit", () => {
  if (only && !names.has(only)) {
    console.error(`no browser test is called ${only}`);
    process.exitCode = 1;
  }
});

export function uiTest(name: string, site: Site, drive: (ui: Ui) => Promise<void>): void {
  assert.ok(!names.has(name), `two browser tests are called ${name}`);
  names.add(name);
  if (list) return appendFileSync(list, `${name}\n`);
  if (only && name !== only) return;
  void test(name, { timeout: TIMEOUT }, async (t) => {
    const server = createServer((request, response) => {
      let path = normalize(new URL(request.url ?? "/", "http://site").pathname);
      if (path.endsWith("/")) path += "index.html";
      void readFile(join(site.dist.pathname, path)).then(
        (file) => {
          let body: Buffer | string = file;
          if (/\.(html|js)$/.test(path)) {
            body = file.toString();
            for (const [from, to] of site.replace ?? []) body = body.replaceAll(from, to);
          }
          response.setHeader("content-type", TYPES[extname(path)] ?? "text/plain");
          response.end(body);
        },
        () => response.writeHead(404).end(),
      );
    });
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
    t.after(() => server.close());
    const address = server.address();
    assert.ok(address && typeof address === "object", "the server has no port");

    // WebGL without a GPU.
    const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader"] });
    t.after(() => browser.close());
    const shots = new URL("../screenshots/", new URL(`${site.dist.href}/`)).pathname;
    await mkdir(shots, { recursive: true });
    const errors: string[] = [];

    await drive({
      async open(size, path = "") {
        const context = await browser.newContext(SIZES[size]);
        await context.addInitScript((wait) => {
          window.requestAnimationFrame = (frame) =>
            window.setTimeout(() => frame(performance.now()), wait);
        }, FRAME);
        const page = await context.newPage();
        page.on("pageerror", (error) => errors.push(error.message));
        page.on("console", (message) => {
          if (message.type() === "error") errors.push(message.text());
        });
        // localhost, so that the page gets what only secure ones do.
        await page.goto(`http://localhost:${address.port}/${path}`);
        return page;
      },
      async shot(page, name) {
        await page.screenshot({ path: join(shots, `${name}.png`) });
      },
      after: t.after.bind(t),
    });
    assert.deepEqual(errors, []);
  });
}
