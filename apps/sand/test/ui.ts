// What only a real browser, the WebAssembly and the server can show: layout,
// touch, drawing and players sharing a world. The page's controls are tested
// without them, in the .test.ts files.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { connect } from "node:net";
import { setTimeout as wait } from "node:timers/promises";
import { type Page, type Ui, test } from "ui-test";

const server = new URL("../../../target/release/sand-server", import.meta.url).pathname;
// Where the built page expects the server, and where these tests run it.
test.use({ replace: [["wss://lab.coltonb.net", "ws://localhost:8081"]] });

/** Wait for the server to listen, which it does once its world has settled. */
async function listening(): Promise<void> {
  for (;;) {
    const socket = connect(8081, "127.0.0.1");
    try {
      await once(socket, "connect");
      return;
    } catch {
      await wait(200);
    } finally {
      socket.destroy();
    }
  }
}

/** A test with the server running, a new one so that its world is empty. */
const online = test.extend<{ server: void }>({
  server: [
    // oxlint-disable-next-line no-empty-pattern -- Playwright reads the pattern.
    async ({}, use) => {
      const running = spawn(server, { stdio: "inherit" });
      await listening();
      await use();
      // Gone before the next test's takes the port.
      running.kill();
      await once(running, "exit");
    },
    // Settling takes longer than a test is given.
    { auto: true, timeout: 150_000 },
  ],
});

/**
 * Keep a finger down until it has surely poured. It pours only as frames are
 * drawn, which a busy machine may not do for a while, and each pour of a loose
 * material fills only some of the brush's cells, so wait for several frames.
 */
const hold = (page: Page) =>
  page.evaluate(async () => {
    for (let frame = 0; frame < 8; frame++) await new Promise(requestAnimationFrame);
  });

/** Wait for a new world to settle, which nothing can be done in until then. */
const settled = (page: Page) =>
  page.locator("#loading").waitFor({ state: "hidden", timeout: 150_000 });

/** Play offline in the same world each time, to tap what is at known places. */
async function playSeeded(page: Page, loading?: () => Promise<void>): Promise<void> {
  await page.addInitScript(() => {
    crypto.getRandomValues = <T extends ArrayBufferView | null>(array: T): T => array;
  });
  await page.reload();
  await page.locator("[data-play=offline]:enabled").click();
  await loading?.();
  await settled(page);
}

test("the page works offline, by touch", async ({ open, shot }) => {
  // For a world to settle.
  test.slow();
  const phone = await open("phone");
  await phone.locator("[data-play=offline]:enabled").waitFor();
  await shot(phone, "phone-start");
  await playSeeded(phone, () => shot(phone, "phone-loading"));
  // Inspecting reads the world, before anything is done to it.
  const inspect = phone.locator("#inspect");
  const bubble = phone.locator("#bubble");
  await inspect.click();
  await phone.mouse.click(250, 420);
  await bubble.getByText("Stone").waitFor();
  await shot(phone, "phone-inspect-ground");
  await phone.mouse.click(355, 415);
  await bubble.getByText("Copper deposit").waitFor();
  await shot(phone, "phone-inspect-vein");
  await phone.locator("#move").click();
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
              { x: 195 - apart, y: 450, id: 1 },
              { x: 195 + apart, y: 450, id: 2 },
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
      await shot(phone, name);
    }
  }
  assert.equal(await scale(), fitted, "pinching did not zoom back");
  const builder = phone.locator("#open-builder");
  await builder.click();
  await shot(phone, "phone-machines");
  await phone.locator("[data-pick=wall]").click();
  // A drag shows the line it would build, and builds it when let go.
  await phone.mouse.move(60, 300);
  await phone.mouse.down();
  await phone.mouse.move(320, 330, { steps: 5 });
  await wait(100);
  await shot(phone, "phone-dragging");
  await phone.mouse.up();
  await wait(100);
  await shot(phone, "phone-built");
  for (const menu of ["logistics", "pipes"]) {
    await phone.locator(`#open-${menu}`).click();
    await shot(phone, `phone-${menu}`);
    await phone.mouse.click(40, 200);
  }
  // Machines, for their shaders to draw.
  for (const [machine, x, y] of [
    ["water-spout", 80, 180],
    ["heater", 60, 420],
    ["drain", 260, 420],
  ] as const) {
    await builder.click();
    if (!(await phone.locator("#builder").isVisible())) await builder.click();
    await phone.locator(`[data-pick=${machine}]`).click();
    await phone.mouse.move(x, y);
    await phone.mouse.down();
    await phone.mouse.move(x + 60, y, { steps: 5 });
    await phone.mouse.up();
  }
  await wait(2000);
  await shot(phone, "phone-working");
  const picker = phone.locator("#open-picker");
  await picker.click();
  await shot(phone, "phone-materials");
  await phone.locator("[data-pick=metal]").click();
  // The brush's slider is in Pour's menu, with the most at the top.
  await picker.click();
  const brush = phone.locator("#brush");
  const track = await brush.boundingBox();
  assert.ok(track && track.height > 3 * track.width, "the slider is not upright");
  // A drag past its end, ending outside, leaves it open.
  const middle = track.x + track.width / 2;
  await phone.mouse.move(middle, track.y + track.height / 2);
  await phone.mouse.down();
  await phone.mouse.move(middle, track.y - 200, { steps: 5 });
  await phone.mouse.up();
  assert.equal(await brush.inputValue(), "12");
  assert.equal(await phone.locator("#picker").isVisible(), true);
  await shot(phone, "phone-brush-most");
  // And a finger drags it, without moving the page or the world.
  const finger = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) =>
    session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: y === undefined ? [] : [{ x: middle, y, id: 1 }],
    });
  await finger("touchStart", track.y + track.height / 2);
  for (let step = 1; step <= 5; step++) {
    await finger("touchMove", track.y + track.height * (0.5 + step / 10));
  }
  await finger("touchEnd");
  assert.equal(await brush.inputValue(), "1");
  await phone.mouse.click(40, 200);
  assert.equal(await phone.locator("#picker").isVisible(), false);
  await phone.locator("#open-menu").click();
  await shot(phone, "phone-menu");
  // Stats stay over the world once the menu is closed.
  await phone.locator("#show-stats").click();
  await phone.locator("#menu [data-close]").click();
  await phone.locator("#stats", { hasText: "tick" }).waitFor();
  await shot(phone, "phone-stats");
  // The world is still there after the page is closed, so isn't made again.
  await phone.waitForFunction(() => localStorage.getItem("sand.world"));
  await phone.reload();
  await phone.locator("[data-play=offline]:enabled").click();
  assert.equal(await phone.locator("#loading").isVisible(), false);
  await shot(phone, "phone-kept");
});

online("players online share the world, and see where each looks", async ({ open, shot }) => {
  const phone = await open("phone");
  await phone.locator("[data-play=online]:enabled").click();
  await phone.locator("#name").fill("Ada");
  await shot(phone, "phone-nickname");
  await phone.locator("#name").press("Enter");
  await phone.locator("#mode", { hasText: "Online" }).waitFor();
  // Something to pour, for the other player to see.
  await phone.locator("#open-picker").click();
  await phone.locator("[data-pick=metal]").click();
  const desktop = await open("desktop");
  await desktop.locator("[data-play=online]:enabled").click();
  await desktop.locator("#name").fill("Grace Hopper");
  await desktop.locator("#name").press("Enter");
  await desktop.locator("#mode", { hasText: "Online" }).waitFor();
  // Each sees the other, by name, in the middle of the same view.
  const marked = (page: Page, who: string) =>
    page.locator(".player span", { hasText: who }).waitFor();
  await marked(phone, "Grace Hopper");
  await marked(desktop, "Ada");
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
  await hold(phone);
  await phone.mouse.up();
  await wait(500);
  await shot(phone, "phone-online");
  await shot(desktop, "desktop-online");
  assert.ok(
    !before.equals(await desktop.screenshot({ clip: sky })),
    "the other player saw nothing",
  );

  // Inspecting reads this page's copy of the shared world.
  await phone.locator("#inspect").click();
  await phone.mouse.click(60, 540);
  // Whatever is there: every new shared world differs.
  await phone.locator("#bubble").waitFor();
  await shot(phone, "phone-online-inspect");
  // Looking far off leaves the other's dot at the edge, pointing back.
  await phone.locator("#move").click();
  for (let drag = 0; drag < 2; drag++) {
    await phone.mouse.move(40, 250);
    await phone.mouse.down();
    await phone.mouse.move(380, 700, { steps: 3 });
    await phone.mouse.up();
    await wait(100);
  }
  await phone.locator(".player.away span", { hasText: "Grace Hopper" }).waitFor();
  await shot(phone, "phone-player-away");
  await shot(desktop, "desktop-player-moved");
});

async function joinWithStats(open: Ui["open"], device: "phone" | "desktop", name: string) {
  const page = await open(device);
  await page.locator("[data-play=online]:enabled").click();
  await page.locator("#name").fill(name);
  await page.locator("#name").press("Enter");
  await page.locator("#mode", { hasText: "Online" }).waitFor();
  // The stats count how often a copy came out different, and was sent again.
  await page.locator("#open-menu").click();
  await page.locator("#show-stats").click();
  await page.locator("#menu [data-close]").click();
  return page;
}

/** Pour glass high up on a phone, to have far to fall and break on landing. */
async function dropGlass(phone: Page) {
  await phone.locator("#open-picker").click();
  await phone.locator("[data-pick=glass]").click();
  await phone.mouse.move(80, 180);
  await phone.mouse.down();
  await phone.mouse.move(310, 200, { steps: 10 });
  await hold(phone);
  await phone.mouse.up();
  await wait(500);
}

/** Wait for the glass to settle and every chunk to be checked: none may differ. */
async function assertSameGlass(pages: Page[]) {
  await wait(5000);
  for (const page of pages) {
    await page.locator("#stats", { hasText: "refetched 0" }).waitFor({ timeout: 1000 });
  }
}

// The WebAssembly has to come to the same as the server, and each copy that
// comes out different counts as refetched.
online("glass falls alike for one who saw it go and one who joins late", async ({ open, shot }) => {
  const phone = await joinWithStats(open, "phone", "Ada");
  await wait(1000);
  await dropGlass(phone);
  const late = await joinWithStats(open, "phone", "Lin");
  await assertSameGlass([phone, late]);
  await shot(late, "late-online-glass");
});

test("pipes run behind what is in front of them", async ({ open, shot }) => {
  test.slow();
  const phone = await open("phone");
  await playSeeded(phone);
  // Only as long as it takes to be seen, as every frame is slow to draw here.
  const drag = async (x: number, y: number, to: number, down: number, pour = false) => {
    await phone.mouse.move(x, y);
    await phone.mouse.down();
    await phone.mouse.move(to, down);
    if (pour) await hold(phone);
    else await phone.evaluate(() => new Promise(requestAnimationFrame));
    await phone.mouse.up();
  };
  const take = async (menu: string, pick: string) => {
    await phone.locator(`#open-${menu}`).click();
    await phone.locator(`[data-pick=${pick}]`).click();
  };
  // A pipe through two tanks, with an intake in the one.
  await take("builder", "wall");
  await drag(60, 330, 330, 330);
  for (const x of [60, 195, 330]) await drag(x, 240, x, 330);
  await take("pipes", "pipe");
  await drag(30, 300, 360, 300);
  await take("pipes", "intake");
  await drag(90, 300, 90, 300);
  await take("picker", "water");
  await drag(100, 270, 160, 270, true);
  await take("picker", "sand");
  await drag(235, 270, 295, 270, true);
  // Another run of pipe, with a lift in front of it.
  await take("logistics", "lift");
  await drag(195, 120, 195, 180);
  // A menu opens by itself only until something is picked from it.
  await phone.locator("#open-pipes").click();
  await phone.locator("#open-pipes").click();
  await phone.locator("[data-pick=pipe]").click();
  await drag(60, 150, 330, 150);
  await phone.locator("#move").click();
  await shot(phone, "phone-pipes-behind");
  await phone.locator("#open-pipes").click();
  await shot(phone, "phone-pipes-overlay");
});
