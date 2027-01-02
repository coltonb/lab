import { beforeEach, expect, test, vi } from "vitest";

import { open, type Db } from "../src/db/open.ts";
import type { Models } from "../src/models.ts";
import { character, setHealth } from "../src/rpg/character.ts";
import { msPerHealth } from "../src/rpg/rules.ts";
import { makeWish, wishEvery } from "../src/rpg/wishes.ts";

const ann = { guildId: "g", userId: "ann" };

let db: Db;
let time: number;
const now = () => time;

let models: Models;
/** The decision model picks this; the writer says the same each time. */
const picking = (choice: string, probability = 0.9) => {
  models = {
    complete: async () => "you fool",
    babble: async () => "you fool",
    choose: async () => ({ choice, probability }),
  };
};

const wish = (roll: number) => makeWish({ db, now, rng: () => roll, models }, ann, "please");

beforeEach(() => {
  db = open(":memory:");
  time = 1_000_000_000;
});

test("a granted wish gives what was asked for, then cools down", async () => {
  picking("weapon");
  expect(await wish(0)).toContain("Wish granted!");
  expect(character(db, ann, time).pack).toMatchObject([{ slot: "weapon" }]);
  expect(await wish(0)).toContain("You can wish again");
  time += wishEvery;
  expect(await wish(0)).toContain("Wish granted!");
});

test("a wish for money gives a set amount of gold", async () => {
  picking("gold");
  expect(await wish(0)).toContain("You gain 25 gold.");
  expect(character(db, ann, time).gold).toBe(25);
});

test("a wish is logged with how it went", async () => {
  picking("weapon");
  const lines = vi.spyOn(console, "log");
  await wish(0.99);
  expect(JSON.parse(lines.mock.lastCall?.[0] as string)).toMatchObject({
    event: "wish",
    words: "please",
    wish: "weapon",
    probability: 0.9,
    outcome: "failed",
  });
});

test("a failed wish hurts, and still costs with no health left", async () => {
  picking("experience");
  setHealth(db, ann, 0, time);
  expect(await wish(0.99)).toContain("Wish failed!");
  expect(character(db, ann, time + 50 * msPerHealth).health).toBe(0);
  expect(character(db, ann, time + 60 * msPerHealth).health).toBe(10);
});

test("a wish the model is unsure of is forbidden", async () => {
  picking("weapon", 0.2);
  expect(await wish(0)).toContain("no wish the genie grants");
  expect(character(db, ann, time).health).toBe(50);
});

test("a wasted wish costs nothing", async () => {
  picking("health");
  expect(await wish(0)).toBe("You're already in full health.");
  expect(character(db, ann, time).wishedAt).toBe(0);
});

test("a wish for potions adds them to the pack", async () => {
  picking("potion");
  expect(await wish(0)).toContain("Two Health potions");
  expect(character(db, ann, time).bag).toStrictEqual([{ kind: "potion", count: 2 }]);
});
