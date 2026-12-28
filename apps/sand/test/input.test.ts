import assert from "node:assert/strict";
import { test } from "node:test";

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
  assert.deepEqual(fingers.pouring(), [{ x: 10 + view.margin, y: 20 + view.margin }]);
  send("up", 1);
  assert.deepEqual(fingers.pouring(), []);
});

test("a finger pours along from where it last did, until lifted", () => {
  const { fingers, send } = touch();
  const cell = (x: number) => ({ x: x + view.margin, y: view.margin });
  send("down", 1, 10 * view.scale, 0);
  assert.deepEqual(fingers.takePour(), [{ from: cell(10), to: cell(10) }]);
  send("move", 1, 20 * view.scale, 0);
  send("move", 1, 40 * view.scale, 0);
  assert.deepEqual(fingers.takePour(), [{ from: cell(10), to: cell(40) }]);
  assert.deepEqual(fingers.takePour(), [{ from: cell(40), to: cell(40) }]);
  // A mouse keeps its number from one click to the next.
  send("up", 1);
  send("down", 1, 90 * view.scale, 0);
  assert.deepEqual(fingers.takePour(), [{ from: cell(90), to: cell(90) }]);
  // As when the view moves under it.
  send("move", 1, 95 * view.scale, 0);
  fingers.restroke();
  assert.deepEqual(fingers.takePour(), [{ from: cell(95), to: cell(95) }]);
});

test("one finger drags the world when moving, by whole cells", () => {
  const { fingers, send } = touch();
  fingers.moveAlone = () => true;
  send("down", 1, 100, 100);
  send("move", 1, 100 - 2.5 * view.scale, 100);
  assert.deepEqual(fingers.takeDrag(), [2, 0]);
  // The half cell left over counts towards the next.
  send("move", 1, 100 - 3 * view.scale, 100);
  assert.deepEqual(fingers.takeDrag(), [1, 0]);
});

test("two fingers pinch, and pour nothing until both are lifted", () => {
  const { fingers, send } = touch();
  send("down", 1, 100, 200);
  send("down", 2, 200, 200);
  send("move", 2, 300, 200);
  assert.deepEqual(fingers.pinching, { by: 2, at: { x: 200, y: 200 } });
  assert.deepEqual(fingers.pouring(), []);
  send("up", 2);
  assert.deepEqual(fingers.pouring(), []);
  assert.equal(fingers.pinching, undefined);
  assert.equal(fingers.takePinch()?.by, 2);
  assert.equal(fingers.takePinch(), undefined);
  send("up", 1);
  send("down", 3);
  assert.equal(fingers.pouring().length, 1);
});

test("a drag runs from where one finger went down to where it was lifted", () => {
  const { fingers, send } = touch();
  const cell = (x: number) => ({ x: x + view.margin, y: view.margin });
  send("down", 1, 10 * view.scale, 0);
  send("move", 1, 30 * view.scale, 0);
  assert.deepEqual(fingers.stroking, { from: cell(10), to: cell(30) });
  assert.equal(fingers.takeStroke(), undefined);
  send("up", 1, 40 * view.scale, 0);
  assert.deepEqual(fingers.takeStroke(), { from: cell(10), to: cell(40) });
  assert.equal(fingers.takeStroke(), undefined);
});

test("a second finger calls a drag off", () => {
  const { fingers, send } = touch();
  send("down", 1, 100, 100);
  send("down", 2, 200, 100);
  assert.equal(fingers.stroking, undefined);
  send("up", 2);
  send("up", 1);
  assert.equal(fingers.takeStroke(), undefined);
});
