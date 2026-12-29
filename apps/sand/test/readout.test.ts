import assert from "node:assert/strict";
import { test } from "node:test";

import { compact, warmth } from "../web/src/readout.ts";

test("a count is put short, and never rounded up", () => {
  assert.deepEqual([940, 1000, 15493, 123456, 1299999].map(compact), [
    "940",
    "1k",
    "15.4k",
    "123k",
    "1.2M",
  ]);
});

test("cold is blue, the room white and heat red", () => {
  assert.equal(warmth(-100), "rgb(80 150 255)");
  assert.equal(warmth(20), "rgb(244 241 255)");
  assert.equal(warmth(60), "rgb(250 206 168)");
  assert.equal(warmth(2000), "rgb(255 70 60)");
});
