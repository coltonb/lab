// The page with the real server: offline, then two players online.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as wait } from "node:timers/promises";
import { type Ui, uiTest } from "ui-test";

const server = new URL("../../../target/release/sand-server", import.meta.url).pathname;
const site = {
  dist: new URL("../dist", import.meta.url),
  // Where the built page expects the server, and where this test runs it.
  replace: [["wss://lab.coltonb.net", "ws://localhost:8081"]] as [string, string][],
};

/** Run the server until the test ends. */
function serve(ui: Ui) {
  const running = spawn(server, { stdio: "inherit" });
  // Gone before the next test's takes the port.
  ui.after(async () => {
    running.kill();
    await once(running, "exit");
  });
}

uiTest("the tools and menus work offline", site, async (ui) => {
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
      await ui.shot(phone, name);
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
  await ui.shot(phone, "phone-machines");
  // A second tap on the button lands outside the menu, and keeps the tool.
  const spot = await builder.boundingBox();
  assert.ok(spot);
  await phone.mouse.click(spot.x + spot.width / 2, spot.y + spot.height / 2);
  assert.equal(await machines.isVisible(), false);
  assert.equal(await isPressed(builder), "true");
  await ui.shot(phone, "phone-unpicked");
  await builder.click();
  await phone.locator("[data-pick=belt-left]").click();
  await ui.shot(phone, "phone-picked");
  // Each tool keeps what it picked, through Move and the other one.
  await move.click();
  assert.equal(await isPressed(builder), "false");
  await builder.click();
  assert.equal(await machines.isVisible(), false);
  assert.equal(await builder.getAttribute("aria-label"), "Build: ◀ Belt");
  await builder.click();
  await phone.locator("[data-pick=wall]").click();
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
  const picker = phone.locator("#open-picker");
  await picker.click();
  await ui.shot(phone, "phone-materials");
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
  await ui.shot(phone, "phone-brush-most");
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
  await ui.shot(phone, "phone-swiped");
  await phone.locator("#open-menu").click();
  await ui.shot(phone, "phone-menu");
  // Stats stay over the world once the menu is closed.
  await phone.locator("#show-stats").click();
  await phone.locator("#menu [data-close]").click();
  await phone.locator("#stats", { hasText: "tick" }).waitFor();
  await ui.shot(phone, "phone-stats");
});

uiTest("the shared world shows what others do, and resyncs", site, async (ui) => {
  serve(ui);
  const phone = await ui.open("phone");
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
  const desktop = await ui.open("desktop");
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

uiTest("players online see where each other looks", site, async (ui) => {
  serve(ui);
  const phone = await ui.open("phone");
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
  await ui.shot(phone, "phone-nickname");
  await name.press("Enter");
  await phone.locator("#mode", { hasText: "Online" }).waitFor();
  assert.equal(await phone.locator("#start").isVisible(), false);
  assert.equal(await phone.evaluate(() => localStorage.getItem("sand.nickname")), "Ada b");

  const desktop = await ui.open("desktop");
  await desktop.locator("[data-play=online]:enabled").click();
  await desktop.locator("#name").fill("Grace Hopper");
  await desktop.locator("#name").press("Enter");
  // Each sees the other, by name, in the middle of the same view.
  const marked = (page: typeof phone, who: string) =>
    page.locator(".player span", { hasText: who }).waitFor();
  await marked(phone, "Grace Hopper");
  await marked(desktop, "Ada b");
  await ui.shot(phone, "phone-players");
  await ui.shot(desktop, "desktop-players");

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
  await ui.shot(phone, "phone-player-away");
  await ui.shot(desktop, "desktop-player-moved");

  // A new name shows to the others, and the old one goes.
  await phone.locator("#open-menu").click();
  await phone.locator("#rename").click();
  assert.equal(await name.inputValue(), "Ada b");
  await ui.shot(phone, "phone-rename");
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

async function joinWithStats(ui: Ui, device: "phone" | "desktop", name: string) {
  const page = await ui.open(device);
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
async function dropGlass(phone: Awaited<ReturnType<Ui["open"]>>) {
  await phone.locator("#open-picker").click();
  await phone.locator("[data-pick=glass]").click();
  await phone.mouse.move(80, 180);
  await phone.mouse.down();
  await phone.mouse.move(310, 200, { steps: 10 });
  await wait(100);
  await phone.mouse.up();
  await wait(500);
}

/** Wait for the glass to settle and every chunk to be checked: none may differ. */
async function assertSameGlass(pages: Awaited<ReturnType<Ui["open"]>>[]) {
  await wait(5000);
  for (const page of pages) {
    await page.locator("#stats", { hasText: "refetched 0" }).waitFor({ timeout: 1000 });
  }
}

uiTest("glass falls alike for everyone online", site, async (ui) => {
  serve(ui);
  const phone = await joinWithStats(ui, "phone", "Ada");
  const desktop = await joinWithStats(ui, "desktop", "Grace Hopper");
  await wait(1000);
  await dropGlass(phone);
  await ui.shot(phone, "phone-online-glass-falling");
  await assertSameGlass([phone, desktop]);
  await ui.shot(phone, "phone-online-glass");
  await ui.shot(desktop, "desktop-online-glass");
});

uiTest("one who joins while glass falls gets it as it is", site, async (ui) => {
  serve(ui);
  const phone = await joinWithStats(ui, "phone", "Ada");
  await wait(1000);
  await dropGlass(phone);
  const late = await joinWithStats(ui, "phone", "Lin");
  await assertSameGlass([phone, late]);
  await ui.shot(late, "late-online-glass");
});

uiTest("the machines that pour, heat and drain work", site, async (ui) => {
  const phone = await ui.open("phone");
  await phone.locator("[data-play=offline]:enabled").click();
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
  await ui.shot(phone, "phone-working");
  await builder.click();
  await phone.locator("[data-pick=deconstruct]").click();
  await phone.mouse.move(40, 180);
  await phone.mouse.down();
  await phone.mouse.move(360, 360, { steps: 5 });
  await phone.mouse.up();
});
