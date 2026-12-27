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
  // Two fingers moving apart zoom the sandbox, not the page.
  const session = await phone.context().newCDPSession(phone);
  const scale = () => phone.locator("#canvas").evaluate((canvas) => canvas.style.width);
  const fitted = await scale();
  const touch = (type: "touchStart" | "touchMove" | "touchEnd", apart: number) =>
    session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints:
        type === "touchEnd"
          ? []
          : [
              { x: 195 - apart, y: 585, id: 1 },
              { x: 195 + apart, y: 585, id: 2 },
            ],
    });
  for (const [from, to, name] of [
    [40, 120, "phone-zoomed"],
    [120, 20, undefined],
  ] as const) {
    await touch("touchStart", from);
    for (let step = 1; step <= 5; step++) await touch("touchMove", from + ((to - from) * step) / 5);
    await touch("touchEnd", to);
    await wait(300);
    if (name) {
      assert.notEqual(await scale(), fitted, "pinching did not zoom");
      await ui.shot(phone, name);
    }
  }
  assert.equal(await scale(), fitted, "pinching did not zoom back");
  await phone.locator("#open-builder").click();
  await ui.shot(phone, "phone-machines");
  await phone.locator("[data-pick=lift]").click();
  const builder = phone.locator("#open-builder");
  assert.equal(await builder.getAttribute("aria-pressed"), "true");
  // A second tap on the button lands outside the menu, and puts the lift down.
  const spot = await builder.boundingBox();
  assert.ok(spot);
  const [x, y] = [spot.x + spot.width / 2, spot.y + spot.height / 2];
  await phone.mouse.click(x, y);
  await phone.mouse.click(x, y);
  assert.equal(await builder.getAttribute("aria-pressed"), "false");
  // Move takes over, and puts down whatever is picked when tapped.
  const move = phone.locator("#move");
  assert.equal(await move.getAttribute("aria-pressed"), "true");
  await builder.click();
  await phone.locator("[data-pick=belt-left]").click();
  await ui.shot(phone, "phone-picked");
  await move.click();
  assert.equal(await builder.getAttribute("aria-pressed"), "false");
  // A drag shows the line it would build, and builds it when let go.
  await builder.click();
  await phone.locator("[data-pick=wall]").click();
  await phone.mouse.move(60, 300);
  await phone.mouse.down();
  await phone.mouse.move(320, 330, { steps: 5 });
  await wait(100);
  await ui.shot(phone, "phone-dragging");
  await phone.mouse.up();
  await wait(100);
  await ui.shot(phone, "phone-built");
  // And deconstruction takes it down, a rectangle at a time.
  await builder.click();
  await phone.locator("[data-pick=deconstruct]").click();
  await phone.mouse.move(40, 270);
  await phone.mouse.down();
  await phone.mouse.move(250, 360, { steps: 5 });
  await wait(100);
  await ui.shot(phone, "phone-deconstructing");
  await phone.mouse.up();
  await wait(100);
  await ui.shot(phone, "phone-deconstructed");
  await move.click();
  await phone.locator("#open-picker").click();
  await ui.shot(phone, "phone-materials");
  await phone.locator("[data-pick=metal]").click();
  await phone.locator("#open-menu").click();
  await ui.shot(phone, "phone-menu");
  // Keep hold of the connection, to drop it later.
  await phone.evaluate(() => {
    const Real = WebSocket;
    window.WebSocket = class extends Real {
      constructor(url: string | URL) {
        super(url);
        Object.assign(window, { socket: this });
      }
    };
  });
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
  // The world is there, not only an empty sky.
  const ground = { ...sky, x: 0, y: 500, height: 100 };
  const above = { ...ground, y: 100 };
  assert.ok(
    !(await desktop.screenshot({ clip: ground })).equals(await desktop.screenshot({ clip: above })),
    "the shared world's ground does not show",
  );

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

  // A lost connection, and coming back to a page that was away, both resync.
  const online = () => phone.locator("#mode", { hasText: "Online" }).waitFor();
  let connected = phone.waitForEvent("websocket");
  await phone.evaluate(() => (window as unknown as { socket: WebSocket }).socket.close());
  await connected;
  await online();

  const hide = (hidden: boolean) =>
    phone.evaluate((value) => {
      Object.defineProperty(document, "hidden", { value, configurable: true });
      document.dispatchEvent(new Event("visibilitychange"));
    }, hidden);
  connected = phone.waitForEvent("websocket");
  await hide(true);
  await wait(5500);
  await hide(false);
  await connected;
  await online();
  await wait(1000);
  await ui.shot(phone, "phone-back");
});
