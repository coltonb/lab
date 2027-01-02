// @vitest-environment happy-dom
// What is drawn over the sandbox: players, the inspector's bubble, and dialogs.
import { beforeEach, expect, test, vi } from "vitest";

import { setUpDialogs, toast } from "#/web/src/overlays.ts";
import { Inspector } from "#/web/src/inspect.ts";
import { colour, Players } from "#/web/src/players.ts";
import { playerId, saveName, savedName } from "#/web/src/profile.ts";
import { fit } from "#/web/src/view.ts";
import { type Reading, Sandbox } from "#/test/fake-sand.ts";
import { $, load } from "#/test/page.ts";

const view = fit(1024, 768, 1);

beforeEach(() => {
  load();
  localStorage.clear();
});

test("each player is marked by name, as text only, until gone", () => {
  const players = new Players($("#players"));
  const other = (id: number, name: string, x: number, y: number) => ({
    id,
    name,
    x,
    y,
    free: vi.fn(),
    [Symbol.dispose]: () => {},
  });
  const [near, far] = [other(1, "<b>Ada</b>", 100, 100), other(2, "Grace", -900, 100)];
  players.show([near, far], view);
  const marks = document.querySelectorAll<HTMLElement>(".player");
  expect([...marks].map((each) => each.textContent)).toStrictEqual(["<b>Ada</b>", "Grace"]);
  expect(marks[0]?.querySelector("b")).toBeNull();
  expect(marks[0]?.classList.contains("away")).toBe(false);
  expect(marks[1]?.classList.contains("away")).toBe(true);
  expect(marks[1]?.dataset["side"]).toBe("left");
  expect(near.free).toHaveBeenCalled();
  expect(colour(1)).not.toBe(colour(2));
  players.show([near], view);
  expect(document.querySelectorAll(".player")).toHaveLength(1);
});

const reading = (over: Partial<Reading>): Reading => ({
  title: "Stone",
  colour: "rgb(1 2 3)",
  temperature: 20.4,
  ore: undefined,
  more: false,
  x: 100,
  y: 100,
  free: () => {},
  ...over,
});

test("the bubble says what is there, and goes with it", () => {
  const sand = new Sandbox();
  const inspector = new Inspector(sand as never);
  const bubble = $("#bubble");
  inspector.point({ x: 100, y: 100 });
  // A finger held still asks once.
  inspector.point({ x: 100, y: 100 });
  expect(sand.inspect).toHaveBeenCalledOnce();
  sand.reading.mockReturnValue(reading({}));
  inspector.show(1000, view);
  expect(bubble.hidden).toBe(false);
  expect(bubble.textContent).toBe("Stone20\u00b0C");
  const name = bubble.firstChild;
  inspector.show(2000, view);
  // Unchanged, so not said again.
  expect(bubble.firstChild).toBe(name);
  sand.reading.mockReturnValue(reading({ title: "Copper deposit", ore: 15493, more: true }));
  inspector.show(3000, view);
  expect(bubble.textContent).toBe("Copper deposit\u25c615.4k+20\u00b0C");
  sand.reading.mockReturnValue(undefined);
  inspector.show(4000, view);
  expect(bubble.hidden).toBe(true);
  inspector.clear();
  expect(sand.uninspect).toHaveBeenCalled();
});

test("a dialog closes by its button or a touch outside, but the start menu stays", () => {
  setUpDialogs();
  const touch = (target: Element, from = target, x = 500) => {
    from.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    target.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: x, clientY: 500 }));
  };
  const menu = $<HTMLDialogElement>("#menu");
  menu.showModal();
  touch($("#menu h2"));
  // A drag that ends outside, as on a slider.
  touch(menu, $("#menu h2"));
  expect(menu.open).toBe(true);
  touch(menu);
  expect(menu.open).toBe(false);
  menu.showModal();
  touch($("#menu [data-close]"));
  expect(menu.open).toBe(false);
  const start = $<HTMLDialogElement>("#start");
  start.showModal();
  touch(start);
  expect(start.open).toBe(true);
});

test("a message goes after a while, unless it is for good", () => {
  vi.useFakeTimers();
  toast("brief");
  vi.advanceTimersByTime(6000);
  expect($("#message").textContent).toBe("");
  toast("for good", 0);
  vi.advanceTimersByTime(60_000);
  expect($("#message").textContent).toBe("for good");
  vi.useRealTimers();
});

test("a browser keeps its number and nickname, and manages without storage", () => {
  const id = playerId();
  expect(playerId()).toBe(id);
  saveName("Ada");
  expect(savedName()).toBe("Ada");
  vi.spyOn(localStorage, "getItem").mockImplementation(() => {
    throw new Error("refused");
  });
  vi.spyOn(localStorage, "setItem").mockImplementation(() => {
    throw new Error("refused");
  });
  expect(savedName()).toBe("");
  expect(() => saveName("Grace")).not.toThrow();
  expect(playerId()).toEqual(expect.any(Number));
});
