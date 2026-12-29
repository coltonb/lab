// The page with the real server: offline, then two players online.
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
async function playSeeded(page: Page): Promise<void> {
  await page.addInitScript(() => {
    crypto.getRandomValues = <T extends ArrayBufferView | null>(array: T): T => array;
  });
  await page.reload();
  await page.locator("[data-play=offline]:enabled").click();
  await settled(page);
}

test("the tools and menus work offline", async ({ open, shot }) => {
  // For a world to settle.
  test.slow();
  const phone = await open("phone");
  await phone.locator("[data-play=offline]:enabled").waitFor();
  await shot(phone, "phone-start");
  await phone.locator("[data-play=offline]").click();
  await shot(phone, "phone-loading");
  await settled(phone);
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
  // A tool with nothing picked opens its menu on the first tap.
  const builder = phone.locator("#open-builder");
  const move = phone.locator("#move");
  const machines = phone.locator("#builder");
  const isPressed = (button: typeof move) => button.getAttribute("aria-pressed");
  assert.equal(await isPressed(move), "true");
  await builder.click();
  assert.equal(await machines.isVisible(), true);
  await shot(phone, "phone-machines");
  // A second tap on the button lands outside the menu, and keeps the tool.
  const spot = await builder.boundingBox();
  assert.ok(spot);
  await phone.mouse.click(spot.x + spot.width / 2, spot.y + spot.height / 2);
  assert.equal(await machines.isVisible(), false);
  assert.equal(await isPressed(builder), "true");
  await shot(phone, "phone-unpicked");
  // Belts are in Logistics, which has a menu of its own.
  const logistics = phone.locator("#open-logistics");
  await logistics.click();
  await shot(phone, "phone-logistics");
  await phone.locator("[data-pick=belt-left]").click();
  await shot(phone, "phone-picked");
  // Each tool keeps what it picked, through Move and the other one.
  await move.click();
  assert.equal(await isPressed(logistics), "false");
  await logistics.click();
  assert.equal(await phone.locator("#logistics").isVisible(), false);
  assert.equal(await logistics.getAttribute("aria-label"), "Logistics: ◀ Belt");
  // Pipes have a menu of their own too.
  await phone.locator("#open-pipes").click();
  await shot(phone, "phone-pipes");
  await phone.locator("[data-pick=pipe]").click();
  await builder.click();
  await phone.locator("[data-pick=wall]").click();
  // A drag shows the line it would build, and builds it when let go.
  await builder.click();
  await phone.locator("[data-pick=wall]").click();
  await phone.mouse.move(60, 300);
  await phone.mouse.down();
  await phone.mouse.move(320, 330, { steps: 5 });
  await wait(100);
  await shot(phone, "phone-dragging");
  await phone.mouse.up();
  await wait(100);
  await shot(phone, "phone-built");
  // A belt under the wall, which the Logistics deconstruction takes down alone.
  const sweep = async (x: number, y: number, to: number, down: number) => {
    await phone.mouse.move(x, y);
    await phone.mouse.down();
    await phone.mouse.move(to, down, { steps: 5 });
    await phone.mouse.up();
    await wait(100);
  };
  await logistics.click();
  await sweep(60, 420, 320, 420);
  await shot(phone, "phone-belt");
  await logistics.click();
  await phone.locator("[data-pick=deconstruct-logistics]").click();
  await sweep(40, 270, 340, 450);
  await shot(phone, "phone-belt-deconstructed");
  // And the Machines one takes the wall down, a rectangle at a time.
  await builder.click();
  await builder.click();
  await phone.locator("[data-pick=deconstruct]").click();
  await phone.mouse.move(40, 270);
  await phone.mouse.down();
  await phone.mouse.move(250, 360, { steps: 5 });
  await wait(100);
  await shot(phone, "phone-deconstructing");
  await phone.mouse.up();
  await wait(100);
  await shot(phone, "phone-deconstructed");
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
  // A swipe that crosses the screen between two ticks leaves a whole line, and
  // the next one doesn't join on to it.
  for (const [from, to] of [
    [180, 260],
    [320, 340],
  ] as const) {
    await phone.mouse.move(40, from);
    await phone.mouse.down();
    await wait(100);
    await phone.mouse.move(350, to);
    await wait(100);
    await phone.mouse.up();
  }
  await shot(phone, "phone-swiped");
  await phone.locator("#open-menu").click();
  await shot(phone, "phone-menu");
  // Stats stay over the world once the menu is closed.
  await phone.locator("#show-stats").click();
  await phone.locator("#menu [data-close]").click();
  await phone.locator("#stats", { hasText: "tick" }).waitFor();
  await shot(phone, "phone-stats");
});

online("the shared world shows what others do, and resyncs", async ({ open, shot }) => {
  const phone = await open("phone");
  await phone.locator("[data-play=offline]:enabled").click();
  // Something to pour, for the other player to see.
  await phone.locator("#open-picker").click();
  await phone.locator("[data-pick=metal]").click();
  await phone.locator("#open-menu").click();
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
  // Joining asks for a nickname, the first time.
  await phone.locator("#name").fill("Ada");
  await phone.locator("#name").press("Enter");
  await phone.locator("#mode", { hasText: "Online" }).waitFor();
  const desktop = await open("desktop");
  await desktop.locator("[data-play=online]:enabled").click();
  await desktop.locator("#name").fill("Grace Hopper");
  await desktop.locator("#name").press("Enter");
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
  await hold(phone);
  await phone.mouse.up();
  await wait(500);
  await shot(phone, "phone-online");
  await shot(desktop, "desktop-online");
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
  await shot(phone, "phone-back");
  // Inspecting reads this page's copy of the shared world.
  await phone.locator("#inspect").click();
  await phone.mouse.click(60, 540);
  // Whatever is there: every new shared world differs.
  await phone.locator("#bubble").waitFor();
  await shot(phone, "phone-online-inspect");
});

online("players online see where each other looks", async ({ open, shot }) => {
  const phone = await open("phone");
  await phone.locator("[data-play=online]:enabled").click();
  const nickname = phone.locator("#nickname");
  const name = phone.locator("#name");
  await name.fill("?!");
  await nickname.locator("[type=submit]").click();
  assert.equal(await nickname.isVisible(), true, "a name of punctuation was taken");
  // Cancelling goes back to the choice of how to play.
  await nickname.locator("[data-close]").click();
  assert.equal(await phone.locator("#start").isVisible(), true);
  await phone.locator("[data-play=online]").click();
  await name.fill("  Ada <b>  ");
  await shot(phone, "phone-nickname");
  await name.press("Enter");
  await phone.locator("#mode", { hasText: "Online" }).waitFor();
  assert.equal(await phone.locator("#start").isVisible(), false);
  assert.equal(await phone.evaluate(() => localStorage.getItem("sand.nickname")), "Ada b");

  const desktop = await open("desktop");
  await desktop.locator("[data-play=online]:enabled").click();
  await desktop.locator("#name").fill("Grace Hopper");
  await desktop.locator("#name").press("Enter");
  // Each sees the other, by name, in the middle of the same view.
  const marked = (page: Page, who: string) =>
    page.locator(".player span", { hasText: who }).waitFor();
  await marked(phone, "Grace Hopper");
  await marked(desktop, "Ada b");
  await shot(phone, "phone-players");
  await shot(desktop, "desktop-players");

  // Looking far off leaves the other's dot at the edge, pointing back.
  const away = phone.locator(".player.away span", { hasText: "Grace Hopper" });
  assert.equal(await away.count(), 0);
  for (let drag = 0; drag < 2; drag++) {
    await phone.mouse.move(40, 250);
    await phone.mouse.down();
    await phone.mouse.move(380, 700, { steps: 3 });
    await phone.mouse.up();
    await wait(100);
  }
  await away.waitFor();
  await shot(phone, "phone-player-away");
  await shot(desktop, "desktop-player-moved");

  // A new name shows to the others, and the old one goes.
  await phone.locator("#open-menu").click();
  await phone.locator("#rename").click();
  assert.equal(await name.inputValue(), "Ada b");
  await shot(phone, "phone-rename");
  await name.fill("Ada");
  await name.press("Enter");
  await desktop.locator(".player span", { hasText: /^Ada$/ }).waitFor();
  await desktop.locator(".player span", { hasText: "Ada b" }).waitFor({ state: "detached" });
  assert.equal(await desktop.locator(".player").count(), 1);

  // The name is remembered, and leaving takes the dot away.
  await phone.reload();
  await desktop.locator(".player").waitFor({ state: "detached" });
  await phone.locator("[data-play=online]:enabled").click();
  await phone.locator("#mode", { hasText: "Online" }).waitFor();
  assert.equal(await nickname.isVisible(), false);
  await marked(desktop, "Ada");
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

online("glass falls alike for everyone online", async ({ open, shot }) => {
  const phone = await joinWithStats(open, "phone", "Ada");
  const desktop = await joinWithStats(open, "desktop", "Grace Hopper");
  await wait(1000);
  await dropGlass(phone);
  await shot(phone, "phone-online-glass-falling");
  await assertSameGlass([phone, desktop]);
  await shot(phone, "phone-online-glass");
  await shot(desktop, "desktop-online-glass");
});

online("one who joins while glass falls gets it as it is", async ({ open, shot }) => {
  const phone = await joinWithStats(open, "phone", "Ada");
  await wait(1000);
  await dropGlass(phone);
  const late = await joinWithStats(open, "phone", "Lin");
  await assertSameGlass([phone, late]);
  await shot(late, "late-online-glass");
});

test("the machines that pour, heat and drain work", async ({ open, shot }) => {
  test.slow();
  const phone = await open("phone");
  await phone.locator("[data-play=offline]:enabled").click();
  await settled(phone);
  const builder = phone.locator("#open-builder");
  const machines = phone.locator("#builder");
  // Spouts over a heater, a cooler and a drain.
  const place = async (machine: string, x: number, to: number, y: number) => {
    await builder.click();
    if (!(await machines.isVisible())) await builder.click();
    await phone.locator(`[data-pick=${machine}]`).click();
    await phone.mouse.move(x, y);
    await phone.mouse.down();
    await phone.mouse.move(to, y, { steps: 5 });
    await phone.mouse.up();
  };
  await place("water-spout", 80, 100, 200);
  await place("sand-spout", 280, 300, 200);
  await place("heater", 60, 130, 330);
  await place("cooler", 160, 220, 330);
  await place("drain", 260, 330, 330);
  await wait(4000);
  await shot(phone, "phone-working");
  await builder.click();
  await phone.locator("[data-pick=deconstruct]").click();
  await phone.mouse.move(40, 180);
  await phone.mouse.down();
  await phone.mouse.move(360, 360, { steps: 5 });
  await phone.mouse.up();
  // The world is still there after the page is closed, so isn't made again.
  await phone.waitForFunction(() => localStorage.getItem("sand.world"));
  await phone.reload();
  await phone.locator("[data-play=offline]:enabled").click();
  assert.equal(await phone.locator("#loading").isVisible(), false);
  await shot(phone, "phone-kept");
});

test("inspecting says what is there", async ({ open, shot }) => {
  test.slow();
  const phone = await open("phone");
  await playSeeded(phone);
  const inspect = phone.locator("#inspect");
  const bubble = phone.locator("#bubble");
  const tap = async (x: number, y: number) => {
    await phone.mouse.click(x, y);
    await wait(400);
  };
  // A drill just above the ground, with time to drill down to it.
  await phone.locator("#open-builder").click();
  await phone.locator("[data-pick=drill]").click();
  await tap(100, 360);
  await wait(4000);
  await inspect.click();
  assert.equal(await inspect.getAttribute("aria-pressed"), "true");
  await tap(100, 360);
  await bubble.getByText("Drill mk I").waitFor();
  await shot(phone, "phone-inspect-drill");
  await tap(250, 420);
  await bubble.getByText("Stone").waitFor();
  await shot(phone, "phone-inspect-ground");
  // A vein of ore.
  await tap(355, 415);
  await bubble.getByText("Copper deposit").waitFor();
  await shot(phone, "phone-inspect-vein");
  await tap(200, 150);
  await bubble.getByText("Air").waitFor();
  // Another tool puts it away.
  await phone.locator("#move").click();
  await wait(400);
  assert.equal(await bubble.isVisible(), false);
});

test("inspecting shows how cold or hot it is", async ({ open, shot }) => {
  test.slow();
  const phone = await open("phone");
  await playSeeded(phone);
  // Held still, so that it stays to be looked at.
  await phone.locator("#open-menu").click();
  await phone.locator("#pause").click();
  await phone.locator("#menu [data-close]").click();
  const picker = phone.locator("#open-picker");
  for (const [material, name, x] of [
    ["ice", "Ice", 90],
    ["lava", "Lava", 280],
  ] as const) {
    await picker.click();
    if (!(await phone.locator("#picker").isVisible())) await picker.click();
    await phone.locator(`[data-pick=${material}]`).click();
    await phone.mouse.move(x, 300);
    await phone.mouse.down();
    await hold(phone);
    await phone.mouse.up();
    await phone.locator("#inspect").click();
    await phone.mouse.click(x, 300);
    await phone.locator("#bubble", { hasText: name }).waitFor();
    await shot(phone, `phone-inspect-${material}`);
  }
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
