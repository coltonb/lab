import { expect, test } from "vitest";

import { fit, type View } from "../web/src/view.ts";
import { zoomShift } from "../web/src/zoom.ts";

/** The cell under a point, counted from where the world's view starts. */
const under = (view: View, camera: number, point: number, axis: "x" | "y") =>
  camera + point / view.scale + view.margin + view.off[axis];

test("what is under the fingers goes with them, however small the steps", () => {
  const from = { x: 61, y: 700 };
  const at = { x: 64, y: 690 };
  let view = fit(390, 844, 1);
  const camera = { x: 0, y: 0 };
  const start = { x: under(view, 0, from.x, "x"), y: under(view, 0, from.y, "y") };
  let finger = from;
  for (let step = 1; step <= 50; step++) {
    const next = { x: from.x + ((at.x - from.x) * step) / 50, y: from.y - step / 5 };
    const after = fit(390, 844, 1 + step / 10);
    const { pan, off } = zoomShift(view, after, { by: 1, from: finger, at: next });
    // Resizing keeps the middle cell, and then the view moves.
    camera.x += Math.trunc((view.width - after.width) / 2) + pan[0];
    camera.y += Math.trunc((view.height - after.height) / 2) + pan[1];
    view = { ...after, off };
    finger = next;
  }
  expect(under(view, camera.x, at.x, "x")).toBeCloseTo(start.x);
  expect(under(view, camera.y, at.y, "y")).toBeCloseTo(start.y);
});
