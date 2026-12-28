// What the browser test of every UI starts from: pages at phone and desktop
// sizes, and failure on errors in them. Screenshots go in the app's
// screenshots/, for a person or an agent to look at. They aren't compared with
// old ones.
import { dirname, join } from "node:path";
import { test as base, devices, expect, type Page } from "@playwright/test";

const SIZES = {
  phone: devices["iPhone 13"],
  desktop: { viewport: { width: 1280, height: 720 } },
};
// Without a GPU, a page that draws WebGL on every frame takes most of the
// machine, and everything else in the test waits for it. Longer between frames
// than 50ms would slow sand's world down.
const FRAME = 40;

export type { Page };

export type Ui = {
  /** Text to replace in what is served, such as a live server's address. */
  replace: [string, string][];
  /** A new visitor, at the site's front page. */
  open: (size: keyof typeof SIZES) => Promise<Page>;
  /** Save screenshots/<name>.png. */
  shot: (page: Page, name: string) => Promise<void>;
};

export const test = base.extend<Ui>({
  replace: [[], { option: true }],
  open: async ({ browser, replace }, use) => {
    const errors: string[] = [];
    const contexts: Awaited<ReturnType<typeof browser.newContext>>[] = [];
    await use(async (size) => {
      const context = await browser.newContext(SIZES[size]);
      contexts.push(context);
      await context.addInitScript((wait) => {
        window.requestAnimationFrame = (frame) =>
          window.setTimeout(() => frame(performance.now()), wait);
      }, FRAME);
      if (replace.length > 0) {
        // Chrome doesn't count a page served from here as local, and asks
        // before it reaches a server on this machine.
        await context.grantPermissions(["local-network-access"]);
        await context.route(/(\/|\.html|\.js)$/, async (route) => {
          const response = await route.fetch();
          let body = await response.text();
          for (const [from, to] of replace) body = body.replaceAll(from, to);
          await route.fulfill({ response, body });
        });
      }
      const page = await context.newPage();
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => {
        if (message.type() === "error") errors.push(message.text());
      });
      await page.goto("./");
      return page;
    });
    await Promise.all(contexts.map((context) => context.close()));
    expect(errors, "errors in the page").toEqual([]);
  },
  // oxlint-disable-next-line no-empty-pattern -- Playwright reads the pattern.
  shot: async ({}, use, info) => {
    await use(async (page, name) => {
      await page.screenshot({ path: join(dirname(info.file), "../screenshots", `${name}.png`) });
    });
  },
});
