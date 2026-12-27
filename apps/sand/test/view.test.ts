import assert from "node:assert/strict";
import { test } from "node:test";

import { clampZoom, fit, MAX_ZOOM } from "../web/src/view.ts";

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
