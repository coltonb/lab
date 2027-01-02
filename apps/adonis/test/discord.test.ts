// Messages keep their buttons for good, so these IDs must go on meaning the
// same.
import { expect, test } from "vitest";

import { decode, encode } from "../src/discord/ids.ts";

test.each([
  "adventure:ann:1799999999999:go",
  "adventure:ann:4:daring",
  "adventure:ann:4:item",
  "duel:accept:ann:bob:1799999999999",
  "duel:decline:ann:bob:1799999999999",
  "stats:spend:ann",
  "stats:reset:ann",
  "inventory:equip",
  "inventory:drop",
  "inventory:drink:potion",
  "shop:buy:ann:1799999999999:2",
  "sell:item:ann",
  "duel:move:42:attack",
])("%s is read, and written the same", (id) => {
  const command = decode(id);
  expect(command && encode(command)).toBe(id);
});

test("a menu's value goes with its command", () => {
  expect(decode("adventure:ann:4:item", "potion")).toStrictEqual({
    name: "step",
    player: "ann",
    step: 4,
    action: "item",
    value: "potion",
  });
  expect(decode("other:thing")).toBeUndefined();
});
