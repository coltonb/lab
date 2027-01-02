// @vitest-environment happy-dom
// This page's own world: made, settled, kept and taken up again.
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { OwnWorld } from "#/web/src/own.ts";
import { forgetWorld, loadWorld, saveWorld } from "#/web/src/store.ts";
import { Sandbox } from "#/test/fake-sand.ts";
import { $, load } from "#/test/page.ts";

const world = new TextEncoder().encode("world");
let sand: Sandbox;

function hide(hidden: boolean) {
  Object.defineProperty(document, "hidden", { value: hidden, configurable: true });
  document.dispatchEvent(new Event("visibilitychange"));
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval"] });
  load();
  localStorage.clear();
  hide(false);
  sand = new Sandbox();
});

afterEach(() => {
  vi.useRealTimers();
});

const make = () => new OwnWorld(sand as never, 100);
const kept = () => vi.waitFor(async () => expect(await loadWorld()).toBeDefined());

test("a world is kept with where it was looked at", async () => {
  await expect(saveWorld({ world, x: 3, y: -4 })).resolves.toBe(true);
  await expect(loadWorld()).resolves.toStrictEqual({ world, x: 3, y: -4 });
  forgetWorld();
  await expect(loadWorld()).resolves.toBeUndefined();
});

test("what can't be read is as none", async () => {
  for (const stored of ["not json", "{}", '{"world":"?","x":0,"y":0}']) {
    localStorage.setItem("sand.world", stored);
    await expect(loadWorld()).resolves.toBeUndefined();
  }
});

test("a world forgotten while being saved stays forgotten", async () => {
  const saving = saveWorld({ world, x: 0, y: 0 });
  forgetWorld();
  await saving;
  await expect(loadWorld()).resolves.toBeUndefined();
});

test("the saved world is taken up, and one is made only if it can't be", async () => {
  await saveWorld({ world, x: 3, y: 4 });
  await make().open();
  expect(sand.load).toHaveBeenCalledWith(world);
  expect(sand.look_at).toHaveBeenCalledWith(3, 4);
  expect(sand.generate).not.toHaveBeenCalled();
  sand.load.mockReturnValueOnce(false);
  await make().open();
  expect(sand.generate).toHaveBeenCalledOnce();
});

test("a new world settles while played in, showing how far, and is then kept", async () => {
  const own = make();
  await own.open();
  const loading = $("#loading");
  expect(loading.hidden).toBe(false);
  own.frame(false);
  expect(loading.hidden).toBe(true);
  expect(sand.settle).not.toHaveBeenCalled();
  // More than a frame's worth of work.
  vi.spyOn(performance, "now").mockReturnValueOnce(0).mockReturnValue(1000);
  sand.settle.mockReturnValueOnce(25);
  own.frame(true);
  expect(loading.hidden).toBe(false);
  expect($<HTMLProgressElement>("#progress").value).toBe(0.75);
  own.frame(true);
  expect(loading.hidden).toBe(true);
  await kept();
});

test("it is saved while played in and in sight, and on leaving", async () => {
  await saveWorld({ world, x: 0, y: 0 });
  const own = make();
  await own.open();
  hide(true);
  vi.advanceTimersByTime(15_000);
  expect(sand.save).not.toHaveBeenCalled();
  hide(false);
  own.frame(true);
  vi.advanceTimersByTime(15_000);
  expect(sand.save).toHaveBeenCalledTimes(1);
  hide(true);
  expect(sand.save).toHaveBeenCalledTimes(2);
  hide(false);
  // Going to the shared world, after which its own can't change.
  own.frame(false);
  expect(sand.save).toHaveBeenCalledTimes(3);
  vi.advanceTimersByTime(15_000);
  expect(sand.save).toHaveBeenCalledTimes(3);
  await kept();
});

test("a browser that won't keep the world is told of", async () => {
  vi.spyOn(localStorage, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  const own = make();
  await own.open();
  own.frame(true);
  await vi.waitFor(() => expect($("#message").textContent).toContain("won't keep"));
});
