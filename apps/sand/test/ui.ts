// The page with the real server: offline, then two players online.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { setTimeout as wait } from "node:timers/promises";
import { uiTest } from "ui-test";

const server = new URL("../../../target/release/sand-server", import.meta.url).pathname;
const site = {
  dist: new URL("../dist", import.meta.url),
  // Where the built page expects the server, and where this test runs it.
  replace: [["wss://lab.coltonb.net", "ws://localhost:8081"]] as [string, string][],
};

uiTest("the sandbox works offline and online", site, async (ui) => {
  const running = spawn(server, { stdio: "inherit" });
  ui.after(() => void running.kill());

  const phone = await ui.open("phone");
  await phone.locator("[data-play=offline]:enabled").waitFor();
  await ui.shot(phone, "phone-start");
  await phone.locator("[data-play=offline]").click();
  await phone.locator("#open-picker").click();
  await ui.shot(phone, "phone-materials");
  await phone.locator("[data-pick=metal]").click();
  await phone.locator("#open-menu").click();
  await ui.shot(phone, "phone-menu");
  await phone.locator("#switch").click();
  await phone.locator("#mode", { hasText: "Online" }).waitFor();

  const desktop = await ui.open("desktop");
  await desktop.locator("[data-play=online]:enabled").click();
  await desktop.locator("#mode", { hasText: "Online" }).waitFor();
  // For the first chunks to arrive.
  await wait(1000);
  // Open sky on the desktop, around where the phone pours.
  const sky = { x: 440, y: 100, width: 400, height: 300 };
  const before = await desktop.screenshot({ clip: sky });

  // Both views are centred on the same place.
  const size = phone.viewportSize();
  assert.ok(size);
  await phone.mouse.move(size.width / 2, size.height / 2 - 100);
  await phone.mouse.down();
  await wait(500);
  await phone.mouse.up();
  await wait(500);
  await ui.shot(phone, "phone-online");
  await ui.shot(desktop, "desktop-online");
  assert.ok(
    !before.equals(await desktop.screenshot({ clip: sky })),
    "the other player saw nothing",
  );
});
