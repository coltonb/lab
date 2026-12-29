import { expect, test } from "vitest";

import { fit, MAX_ZOOM, type View } from "../web/src/view.ts";
import { previewTransform, zoomShift } from "../web/src/zoom.ts";

/** The cell under a point, counted from where the world's view starts. */
const under = (view: View, camera: number, point: number) =>
  camera + point / view.scale + view.margin;

test("what is under the fingers stays there", () => {
  for (const [from, to] of [
    [1, 2],
    [3, 1],
    [1.3, 1.4],
  ] as const) {
    const before = fit(390, 844, from);
    const after = fit(390, 844, to);
    const at = { x: 61, y: 700 };
    const [dx, dy] = zoomShift(before, after, at);
    // Resizing keeps the middle cell, and then the view moves.
    const x = Math.trunc((before.width - after.width) / 2) + dx;
    const y = Math.trunc((before.height - after.height) / 2) + dy;
    expect(Math.abs(under(after, x, at.x) - under(before, 0, at.x)) <= 0.5).toBeTruthy();
    expect(Math.abs(under(after, y, at.y) - under(before, 0, at.y)) <= 0.5).toBeTruthy();
  }
});

test("the preview stretches no further than the zoom goes", () => {
  const view = fit(390, 844, 1);
  const edge = view.margin * view.scale;
  const at = { x: 10, y: 20 };
  expect(previewTransform(view, { by: 0.5, at })).toStrictEqual({
    origin: `${10 + edge}px ${20 + edge}px`,
    transform: "scale(1)",
  });
  expect(previewTransform(view, { by: 100, at }).transform).toBe(`scale(${MAX_ZOOM})`);
});
