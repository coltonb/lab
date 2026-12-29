import assert from "node:assert/strict";
import { test } from "node:test";

import { compact, heat } from "../web/src/readout.ts";

test("a count is put short, and never rounded up", () => {
  assert.deepEqual([940, 1000, 15493, 123456, 1299999].map(compact), [
    "940",
    "1k",
    "15.4k",
    "123k",
    "1.2M",
  ]);
});

test("cold is blue and hot is red", () => {
  assert.deepEqual(heat(-100), { along: 0, colour: "rgb(60 140 255)" });
  assert.deepEqual(heat(2000), { along: 1, colour: "rgb(255 65 55)" });
  assert.equal(heat(20).along, 0.3);
  assert.ok(heat(60).along > 0.3 && heat(60).along < 0.6);
});
