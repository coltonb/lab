// The app list, the wiki, and encrypting a secret.
import assert from "node:assert/strict";
import { test } from "ui-test";

test("the pages work", async ({ open, shot }) => {
  for (const size of ["phone", "desktop"] as const) {
    const page = await open(size);
    await shot(page, `${size}-apps`);
    await page.getByRole("link", { name: "Adonis RPG wiki" }).click();
    await shot(page, `${size}-adonis`);
    await page.getByRole("navigation").getByRole("link", { name: "Obstacles" }).click();
    await shot(page, `${size}-adonis-obstacles`);
    await page.getByRole("link", { name: "All apps" }).click();
    await page.getByRole("link", { name: "Encrypt a secret" }).click();
    await page.locator("#value").fill("not-a-real-secret");
    await page.getByRole("button", { name: "Encrypt" }).click();
    await page.locator("#message", { hasText: "Encrypted" }).waitFor();
    // An age file, in base64.
    assert.match(await page.locator("#output").inputValue(), /^YWdlLWVuY3J5cHRpb24/);
    assert.equal(await page.locator("#value").inputValue(), "");
    await shot(page, `${size}-encrypt`);
  }
});
