import { expect, test } from "vitest";

import { compact, warmth } from "../web/src/readout.ts";

test("a count is put short, and never rounded up", () => {
  expect([940, 1000, 15493, 123456, 1299999].map(compact)).toStrictEqual([
    "940",
    "1k",
    "15.4k",
    "123k",
    "1.2M",
  ]);
});

test("cold is blue, the room white and heat red", () => {
  expect(warmth(-100)).toBe("rgb(80 150 255)");
  expect(warmth(20)).toBe("rgb(244 241 255)");
  expect(warmth(60)).toBe("rgb(250 206 168)");
  expect(warmth(2000)).toBe("rgb(255 70 60)");
});
