import { expect, test } from "vitest";

import { Fingers } from "../web/src/input.ts";
import { fit } from "../web/src/view.ts";

const view = fit(390, 844, 1);

/** Fingers on a stand-in for the canvas, and a way to touch it. */
function touch() {
  const canvas = Object.assign(new EventTarget(), { setPointerCapture: () => {} });
  const fingers = new Fingers(canvas as unknown as HTMLCanvasElement, () => view);
  const send = (type: "down" | "move" | "up", pointerId: number, x = 0, y = 0) =>
    canvas.dispatchEvent(
      Object.assign(new Event(`pointer${type}`), { pointerId, clientX: x, clientY: y }),
    );
  return { fingers, send };
}

test("one finger pours where it is", () => {
  const { fingers, send } = touch();
  send("down", 1, 10 * view.scale, 20 * view.scale);
  expect(fingers.pouring()).toStrictEqual([{ x: 10 + view.margin, y: 20 + view.margin }]);
  send("up", 1);
  expect(fingers.pouring()).toStrictEqual([]);
});

test("a finger pours along from where it last did, until lifted", () => {
  const { fingers, send } = touch();
  const cell = (x: number) => ({ x: x + view.margin, y: view.margin });
  send("down", 1, 10 * view.scale, 0);
  expect(fingers.takePour()).toStrictEqual([{ from: cell(10), to: cell(10) }]);
  send("move", 1, 20 * view.scale, 0);
  send("move", 1, 40 * view.scale, 0);
  expect(fingers.takePour()).toStrictEqual([{ from: cell(10), to: cell(40) }]);
  expect(fingers.takePour()).toStrictEqual([{ from: cell(40), to: cell(40) }]);
  // A mouse keeps its number from one click to the next.
  send("up", 1);
  send("down", 1, 90 * view.scale, 0);
  expect(fingers.takePour()).toStrictEqual([{ from: cell(90), to: cell(90) }]);
  // As when the view moves under it.
  send("move", 1, 95 * view.scale, 0);
  fingers.restroke();
  expect(fingers.takePour()).toStrictEqual([{ from: cell(95), to: cell(95) }]);
});

test("one finger drags the world when moving, by whole cells", () => {
  const { fingers, send } = touch();
  fingers.moveAlone = () => true;
  send("down", 1, 100, 100);
  send("move", 1, 100 - 2.5 * view.scale, 100);
  expect(fingers.takeDrag()).toStrictEqual([2, 0]);
  // The half cell left over counts towards the next.
  send("move", 1, 100 - 3 * view.scale, 100);
  expect(fingers.takeDrag()).toStrictEqual([1, 0]);
});

test("two fingers pinch, and pour nothing until both are lifted", () => {
  const { fingers, send } = touch();
  send("down", 1, 100, 200);
  send("down", 2, 200, 200);
  send("move", 2, 300, 200);
  expect(fingers.takePinch()).toStrictEqual({
    by: 2,
    from: { x: 150, y: 200 },
    at: { x: 200, y: 200 },
  });
  // Only what is new since.
  expect(fingers.takePinch()).toBeUndefined();
  send("move", 2, 300, 300);
  expect(fingers.takePinch()?.from).toStrictEqual({ x: 200, y: 200 });
  expect(fingers.pouring()).toStrictEqual([]);
  send("up", 2);
  expect(fingers.pouring()).toStrictEqual([]);
  send("up", 1);
  send("down", 3);
  expect(fingers.pouring().length).toBe(1);
});

test("a drag runs from where one finger went down to where it was lifted", () => {
  const { fingers, send } = touch();
  const cell = (x: number) => ({ x: x + view.margin, y: view.margin });
  send("down", 1, 10 * view.scale, 0);
  send("move", 1, 30 * view.scale, 0);
  expect(fingers.stroking).toStrictEqual({ from: cell(10), to: cell(30) });
  expect(fingers.takeStroke()).toBeUndefined();
  send("up", 1, 40 * view.scale, 0);
  expect(fingers.takeStroke()).toStrictEqual({ from: cell(10), to: cell(40) });
  expect(fingers.takeStroke()).toBeUndefined();
});

test("a second finger calls a drag off", () => {
  const { fingers, send } = touch();
  send("down", 1, 100, 100);
  send("down", 2, 200, 100);
  expect(fingers.stroking).toBeUndefined();
  send("up", 2);
  send("up", 1);
  expect(fingers.takeStroke()).toBeUndefined();
});
