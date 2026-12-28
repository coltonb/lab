// The browser test that every UI in the repo has. It serves the built site,
// opens it at phone and desktop sizes, and fails on errors in the page.
// Screenshots go beside the site, in screenshots/, for a person or an agent to
// look at. They aren't compared with old ones.
import assert from "node:assert/strict";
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

export function uiTest(name: string, site: Site, drive: (ui: Ui) => Promise<void>): void {
  test(name, { timeout: 60_000 }, async (t) => {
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
