import { beforeEach, expect, test } from "vitest";

import { stub } from "../playtest/stub.ts";
import { type Db, open } from "../src/db/open.ts";
import { items } from "../src/db/schema.ts";
import type { Game } from "../src/game.ts";
import { start } from "../src/rpg/adventure.ts";
import { addGold, addXp, character, equip, packSize } from "../src/rpg/character.ts";
import { sellPercent, sellPrice, worth, xpFor } from "../src/rpg/rules.ts";
import { buy, restockEvery, sell, stockUp } from "../src/rpg/shop.ts";

const ann = { guildId: "g", userId: "ann" };
let db: Db;
let time: number;
const now = () => time;
const game = (): Game => ({ db, now, rng: () => 0, models: stub });

beforeEach(() => {
  db = open(":memory:");
  time = 1_000_000_000;
});

const stocked = async () => {
  const stock = await stockUp(game(), ann);
  if (!stock) throw new Error("no stock");
  return stock;
};

test("the stock is three slots, priced by level, and kept for an hour", async () => {
  addXp(db, ann, xpFor(4), time);
  const stock = await stocked();
  expect(new Set(stock.offers.map(({ item }) => item.slot)).size).toBe(3);
  for (const { item, price } of stock.offers) expect(price).toBe(worth(item.rarity, 4));
  time += restockEvery - 1;
  expect((await stocked()).stockedAt).toBe(stock.stockedAt);
  time += 1;
  expect((await stocked()).stockedAt).toBe(time);
});

test("one stock is written at a time", async () => {
  const both = await Promise.all([stockUp(game(), ann), stockUp(game(), ann)]);
  expect(both[1]).toBeUndefined();
});

test("each offer is bought once, and paid for", async () => {
  const { stockedAt } = await stocked();
  expect(buy(db, ann, stockedAt, 0, time)).toMatchObject({
    done: false,
    why: "That costs 30 gold, and you have 0.",
  });
  addGold(db, ann, 100, time);
  expect(buy(db, ann, stockedAt, 0, time).done).toBe(true);
  expect(buy(db, ann, stockedAt, 0, time).done).toBe(false);
  expect(buy(db, ann, stockedAt, 1, time).done).toBe(true);
  expect(buy(db, ann, stockedAt, 2, time).done).toBe(true);
  expect(character(db, ann, time)).toMatchObject({ gold: 10, pack: { length: 3 } });
  expect((await stocked()).offers.every(({ sold }) => sold)).toBe(true);
});

test("an old stock's button buys nothing", async () => {
  const { stockedAt } = await stocked();
  addGold(db, ann, 1000, time);
  time += restockEvery;
  expect(buy(db, ann, stockedAt, 0, time).done).toBe(false);
  await stocked();
  expect(buy(db, ann, stockedAt, 0, time).done).toBe(false);
  expect(character(db, ann, time).gold).toBe(1000);
});

const hat = {
  ...ann,
  slot: "head",
  rarity: "rare",
  name: "HAT",
  description: "A HAT!",
  attack: 0,
  defence: 7,
} as const;

test("a full pack buys nothing", async () => {
  const { stockedAt } = await stocked();
  addGold(db, ann, 1000, time);
  db.insert(items)
    .values(Array.from({ length: packSize }, () => hat))
    .run();
  expect(buy(db, ann, stockedAt, 0, time)).toMatchObject({ done: false });
  expect(character(db, ann, time).gold).toBe(1000);
});

test("there is no trading on an adventure", async () => {
  const { stockedAt } = await stocked();
  addGold(db, ann, 1000, time);
  db.insert(items).values(hat).run();
  await start(game(), ann);
  expect(buy(db, ann, stockedAt, 0, time).done).toBe(false);
  expect(sell(db, ann, 1, time).done).toBe(false);
  expect(character(db, ann, time)).toMatchObject({ gold: 1000, pack: { length: 1 } });
});

test("an item in the pack is sold once, and a worn one not at all", () => {
  character(db, ann, time);
  db.insert(items)
    .values([{ ...hat, level: 5 }, hat])
    .run();
  equip(db, ann, 2);
  expect(sell(db, ann, 2, time).done).toBe(false);
  expect(sell(db, ann, 1, time).done).toBe(true);
  expect(sell(db, ann, 1, time).done).toBe(false);
  // A quarter of a level 5 rare's 600.
  expect(character(db, ann, time).gold).toBe(150);
});

test("charisma raises the price, but never to the item's worth", () => {
  expect(sellPercent(10)).toBe(25);
  expect(sellPercent(15)).toBe(35);
  expect(sellPercent(100)).toBe(75);
  expect(sellPrice("common", 1, 10)).toBe(7);
});
