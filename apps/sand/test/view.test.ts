import assert from "node:assert/strict";
import { test } from "node:test";

import { clampZoom, fit, mark, MAX_ZOOM } from "../web/src/view.ts";

const screens = [
  [320, 568],
  [390, 844],
  [1280, 720],
  [3840, 2160],
] as const;

test("the view covers the screen and its margins, within what the server sends", () => {
  for (const [width, height] of screens) {
    for (const zoom of [1, 2.5, MAX_ZOOM]) {
      const view = fit(width, height, zoom);
      for (const [cells, pixels] of [
        [view.width, width],
        [view.height, height],
      ] as const) {
        assert.ok(cells <= 720, `${cells} cells`);
        assert.ok((cells - 2 * view.margin) * view.scale >= pixels - 1e-6);
      }
    }
  }
});

test("zooming in shows less", () => {
  assert.ok(fit(390, 844, 2).width < fit(390, 844, 1).width);
});

test("zoom keeps to its range", () => {
  assert.deepEqual([0.5, 2, 100].map(clampZoom), [1, 2, MAX_ZOOM]);
});

test("a mark keeps to the screen, and says when it is for something off it", () => {
  const view = fit(390, 844, 1);
  const screen = { width: 390, height: 844 };
  const edges = { top: 70, right: 20, bottom: 110, left: 20 };
  const middle = mark(view, { x: view.width / 2, y: view.height / 2 }, screen, edges);
  assert.ok(!middle.away);
  assert.ok(Math.abs(middle.x - 195) < 2 * view.scale);
  assert.ok(Math.abs(middle.y - 422) < 2 * view.scale);
  assert.deepEqual(mark(view, { x: -1000, y: 5000 }, screen, edges), { x: 20, y: 734, away: true });
  assert.deepEqual(mark(view, { x: 5000, y: -1000 }, screen, edges), { x: 370, y: 70, away: true });
});
