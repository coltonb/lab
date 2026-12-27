// The app list, and encrypting a secret.
import assert from "node:assert/strict";
import { uiTest } from "ui-test";

const site = { dist: new URL("../dist", import.meta.url) };

uiTest("the pages work", site, async (ui) => {
  for (const size of ["phone", "desktop"] as const) {
    const page = await ui.open(size);
    await ui.shot(page, `${size}-apps`);
    await page.getByRole("link", { name: "Encrypt a secret" }).click();
    await page.locator("#value").fill("not-a-real-secret");
    await page.getByRole("button", { name: "Encrypt" }).click();
    await page.locator("#message", { hasText: "Encrypted" }).waitFor();
    // An age file, in base64.
    assert.match(await page.locator("#output").inputValue(), /^YWdlLWVuY3J5cHRpb24/);
    assert.equal(await page.locator("#value").inputValue(), "");
    await ui.shot(page, `${size}-encrypt`);
  }
});
