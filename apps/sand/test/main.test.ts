// @vitest-environment happy-dom
// The page's controls, against a fake of what they drive.
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { fit, MAX_ZOOM } from "#/web/src/view.ts";
import { message, Sandbox } from "#/test/fake-sand.ts";
import { $, load, pressed } from "#/test/page.ts";
import { FakeSocket } from "#/test/socket.ts";

let now = 0;
let draw: FrameRequestCallback;
let sand: Sandbox;
let view = fit(1024, 768, 1);

/** Draw so many frames, a tick apart. */
function frames(count = 1) {
  for (let i = 0; i < count; i++) draw((now += 17));
}

/** Touch the canvas at a cell of the view. */
function finger(type: "down" | "move" | "up", x: number, y: number, pointerId = 1) {
  $("#canvas").dispatchEvent(
    new PointerEvent(`pointer${type}`, {
      pointerId,
      clientX: (x - view.margin) * view.scale + 0.1,
      clientY: (y - view.margin) * view.scale + 0.1,
    }),
  );
}

async function start() {
  vi.resetModules();
  load();
  await import("#/web/src/main.ts");
  await vi.waitFor(() => expect(draw).toBeDefined());
  sand = (await import("#/test/fake-sand.ts")).Sandbox.made;
  view = fit(window.innerWidth, window.innerHeight, 1);
  now = performance.now();
}

function choose(menu: string, pick: string) {
  $(`#open-${menu}`).click();
  $(`[data-pick=${pick}]`).click();
}

beforeEach(async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "setInterval", "clearTimeout"] });
  vi.stubGlobal("requestAnimationFrame", (frame: FrameRequestCallback) => (draw = frame));
  vi.stubGlobal("WebSocket", FakeSocket);
  HTMLCanvasElement.prototype.setPointerCapture = () => {};
  FakeSocket.made = [];
  draw = undefined as unknown as FrameRequestCallback;
  localStorage.clear();
  await start();
});

afterEach(() => {
  vi.useRealTimers();
});

test("starts offline, once a way to play is chosen", () => {
  expect($<HTMLDialogElement>("#start").open).toBe(true);
  expect($<HTMLButtonElement>("[data-play=offline]").disabled).toBe(false);
  expect($("#message").textContent).toBe("");
  $("[data-play=offline]").click();
  expect($<HTMLDialogElement>("#start").open).toBe(false);
  expect(FakeSocket.made).toHaveLength(0);
});

test("a tool with nothing picked opens its menu, and keeps what it picked", () => {
  expect(pressed("#move")).toBe(true);
  $("#open-logistics").click();
  expect($<HTMLDialogElement>("#logistics").open).toBe(true);
  expect(pressed("#open-logistics")).toBe(true);
  $("[data-pick=belt]").click();
  expect($<HTMLDialogElement>("#logistics").open).toBe(false);
  expect($("#open-logistics").getAttribute("aria-label")).toBe("Logistics: Belt");
  expect($("#open-logistics .cell").dataset["material"]).toBe("belt");
  $("#move").click();
  expect(pressed("#open-logistics")).toBe(false);
  $("#open-logistics").click();
  expect($<HTMLDialogElement>("#logistics").open).toBe(false);
  // A second tap opens it again.
  $("#open-logistics").click();
  expect($<HTMLDialogElement>("#logistics").open).toBe(true);
});

test("things to pick are drawn as icons, hammers or speckles", () => {
  expect($("[data-pick=drill] canvas.icon")).toBeTruthy();
  expect($("[data-pick=deconstruct] svg.tool")).toBeTruthy();
  expect($("[data-pick=sand] svg")).toBeTruthy();
  expect(sand.draw_icon).toHaveBeenCalledWith("drill");
});

test("a held finger pours what was picked, with the brush's size", () => {
  choose("picker", "metal");
  $<HTMLInputElement>("#brush").value = "7";
  finger("down", 40, 50);
  frames(2);
  finger("up", 40, 50);
  expect(sand.paint).toHaveBeenCalledWith(40, 50, 40, 50, 7, "metal");
  expect(sand.build).not.toHaveBeenCalled();
  expect(sand.pan).not.toHaveBeenCalled();
});

test("a drag shows what it would build, and builds it when let go", () => {
  choose("builder", "wall");
  finger("down", 40, 50);
  finger("move", 90, 52);
  frames();
  expect(sand.plan).toHaveBeenLastCalledWith(40, 50, 90, 52, "wall");
  expect(sand.build).not.toHaveBeenCalled();
  expect(sand.draw).toHaveBeenLastCalledWith(false, true, false);
  finger("up", 90, 52);
  frames();
  expect(sand.build).toHaveBeenCalledExactlyOnceWith(40, 50, 90, 52, "wall");
  expect(sand.paint).not.toHaveBeenCalled();
});

test("pipelines are shown while a pipe tool is in use", () => {
  choose("pipes", "pipe");
  frames();
  expect(sand.draw).toHaveBeenLastCalledWith(false, true, true);
  $("#move").click();
  frames();
  expect(sand.draw).toHaveBeenLastCalledWith(false, false, false);
});

test("with Move, one finger drags the world", () => {
  finger("down", 100, 100);
  finger("move", 90, 100);
  frames();
  finger("up", 90, 100);
  expect(sand.pan).toHaveBeenCalledWith(10, 0);
  expect(sand.paint).not.toHaveBeenCalled();
});

test("two fingers zoom the sandbox as they move", () => {
  const canvas = $("#canvas");
  const fitted = canvas.style.width;
  const pinch = (from: number, to: number) => {
    finger("down", 100 - from, 100, 1);
    finger("down", 100 + from, 100, 2);
    finger("move", 100 - to, 100, 1);
    finger("move", 100 + to, 100, 2);
    frames();
    finger("up", 100 - to, 100, 1);
    finger("up", 100 + to, 100, 2);
  };
  // Before either lifts.
  finger("down", 90, 100, 1);
  finger("down", 110, 100, 2);
  finger("move", 80, 100, 1);
  frames();
  expect(sand.resize).toHaveBeenCalled();
  finger("up", 80, 100, 1);
  finger("up", 110, 100, 2);
  sand.resize.mockClear();
  pinch(10, 30);
  expect(sand.resize).toHaveBeenCalled();
  expect(canvas.style.width).not.toBe(fitted);
  pinch(60, 5);
  expect(canvas.style.width).toBe(fitted);
});

test("a trackpad's pinch zooms, and a plain wheel doesn't", () => {
  const wheel = (ctrlKey: boolean) =>
    $("#canvas").dispatchEvent(
      Object.assign(new WheelEvent("wheel", { deltaY: -1000, cancelable: true }), { ctrlKey }),
    );
  wheel(false);
  expect(sand.resize).not.toHaveBeenCalled();
  wheel(true);
  const zoomed = fit(window.innerWidth, window.innerHeight, MAX_ZOOM);
  expect(sand.resize).toHaveBeenLastCalledWith(zoomed.width, zoomed.height);
});

test("a turned screen shows other cells, and pours no line across the change", () => {
  choose("picker", "sand");
  finger("down", 40, 50);
  frames();
  vi.stubGlobal("innerWidth", 400);
  window.dispatchEvent(new Event("resize"));
  expect(sand.resize).toHaveBeenCalledOnce();
  view = fit(window.innerWidth, window.innerHeight, 1);
  finger("move", 80, 90);
  sand.paint.mockClear();
  frames();
  expect(sand.paint).toHaveBeenLastCalledWith(80, 90, 80, 90, 4, "sand");
});

test("the brush's dot follows its slider", () => {
  choose("picker", "sand");
  $("#open-picker").click();
  const brush = $<HTMLInputElement>("#brush");
  const cells = () => $("#dot rect") && document.querySelectorAll("#dot rect").length;
  const before = cells();
  brush.value = "12";
  brush.dispatchEvent(new Event("input"));
  expect(cells()).toBeGreaterThan(before);
});

test("the menu pauses, shows heat and stats, and resets", () => {
  $("#open-menu").click();
  expect($<HTMLDialogElement>("#menu").open).toBe(true);
  $("#pause").click();
  frames(3);
  expect(sand.step).not.toHaveBeenCalled();
  $("#pause").click();
  frames(3);
  expect(sand.step).toHaveBeenCalled();
  $("#heat").click();
  frames();
  expect(sand.draw).toHaveBeenLastCalledWith(true, false, false);
  $("#show-stats").click();
  expect($("#stats").hidden).toBe(false);
  expect($("#stats").textContent).toContain("at 0, 0");
  sand.generate.mockClear();
  $("#reset").click();
  expect(sand.generate).toHaveBeenCalledOnce();
  expect($<HTMLDialogElement>("#menu").open).toBe(false);
});

test("inspecting follows the finger, until another tool is taken up", () => {
  $("#inspect").click();
  expect(pressed("#inspect")).toBe(true);
  finger("down", 60, 70);
  frames();
  finger("move", 61, 70);
  frames();
  finger("up", 61, 70);
  frames();
  expect(sand.inspect.mock.calls).toStrictEqual([
    [60, 70],
    [61, 70],
  ]);
  expect(sand.pan).not.toHaveBeenCalled();
  $("#move").click();
  expect(sand.uninspect).toHaveBeenCalled();
});

function submit(name: string) {
  $<HTMLInputElement>("#name").value = name;
  $<HTMLFormElement>("#name-form").requestSubmit();
}

test("joining asks for a nickname once, which is cleaned and remembered", async () => {
  const nickname = $<HTMLDialogElement>("#nickname");
  $("[data-play=online]").click();
  expect(nickname.open).toBe(true);
  submit("?!");
  expect(nickname.open).toBe(true);
  expect(FakeSocket.made).toHaveLength(0);
  // Cancelling goes back to the choice of how to play.
  $("#nickname [data-close]").click();
  expect($<HTMLDialogElement>("#start").open).toBe(true);
  $("[data-play=online]").click();
  submit("  Ada <b>  ");
  expect(nickname.open).toBe(false);
  expect($<HTMLDialogElement>("#start").open).toBe(false);
  expect(localStorage.getItem("sand.nickname")).toBe("Ada b");
  expect(sand.name).toHaveBeenCalledWith(expect.any(Number), "Ada b");

  // The next visit remembers it.
  draw = undefined as unknown as FrameRequestCallback;
  await start();
  $("[data-play=online]").click();
  expect($<HTMLDialogElement>("#nickname").open).toBe(false);
  expect(FakeSocket.made).toHaveLength(2);
});

test("online, the server runs the world, until switched back", () => {
  $("[data-play=online]").click();
  submit("Ada");
  expect($("#mode").textContent).toBe("Connecting…");
  FakeSocket.last().open();
  expect($("#mode").textContent).toBe("Online");
  expect($<HTMLButtonElement>("#pause").disabled).toBe(true);
  expect($<HTMLButtonElement>("#reset").disabled).toBe(true);
  expect($("#switch").textContent).toBe("Play offline");

  // What the fingers do is told to the server.
  choose("builder", "wall");
  finger("down", 40, 50);
  finger("up", 40, 50);
  sand.outbox.mockReturnValueOnce(message("again"));
  frames();
  expect(FakeSocket.last().sent).toStrictEqual(["look", "build", "again"]);

  $("#open-menu").click();
  $("#rename").click();
  expect($<HTMLInputElement>("#name").value).toBe("Ada");
  submit("Grace");
  expect($<HTMLDialogElement>("#menu").open).toBe(false);
  expect(sand.name).toHaveBeenLastCalledWith(expect.any(Number), "Grace");
  expect(FakeSocket.made).toHaveLength(2);

  $("#open-menu").click();
  $("#switch").click();
  expect($("#mode").textContent).toBe("Offline");
  expect($<HTMLButtonElement>("#pause").disabled).toBe(false);
});

test("a device that can't keep up goes back to its own world", () => {
  $("[data-play=online]").click();
  submit("Ada");
  FakeSocket.last().open();
  sand.too_slow.mockReturnValueOnce(true);
  frames();
  expect($("#mode").textContent).toBe("Offline");
  expect($("#message").textContent).toContain("can't keep up");
});
