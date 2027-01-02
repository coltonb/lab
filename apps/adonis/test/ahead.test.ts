import { afterEach, expect, test, vi } from "vitest";

import { open } from "../src/db/open.ts";
import { perShelf, writeAhead } from "../src/rpg/ahead.ts";
import { stockUp } from "../src/rpg/shop.ts";
import { stub } from "../playtest/stub.ts";

/** A model that answers only when told to, and notes what it was hung up on. */
function slow(db = open(":memory:")) {
  const asked: { answer: () => void; signal: AbortSignal | undefined }[] = [];
  const complete: typeof stub.complete = (messages, options) =>
    new Promise((resolve, reject) => {
      const { signal } = options;
      asked.push({ answer: () => resolve(stub.complete(messages, options)), signal });
      signal?.addEventListener("abort", () => reject(new Error("hung up")));
    });
  const ahead = writeAhead({ ...stub, complete }, Math.random, db);
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  let answered = 0;
  /** Answers all that is asked, until no more is. */
  const answerAll = async () => {
    await settle();
    for (; answered < asked.length; answered++) {
      asked[answered]?.answer();
      await settle();
      await settle();
    }
  };
  return { db, ahead, asked, settle, answerAll };
}

afterEach(() => {
  vi.restoreAllMocks();
});

test("a few of each are written ahead, and kept over a restart", async () => {
  const first = slow();
  first.ahead.refill();
  await first.answerAll();
  const { ahead, asked } = slow(first.db);
  for (let i = 0; i < perShelf; i++) {
    await expect(ahead.monster()).resolves.toMatchObject({ kind: expect.any(String) });
    await expect(ahead.obstacle()).resolves.toMatchObject({ text: expect.any(Object) });
    // Written for no level in particular, and given that of whoever draws it.
    await expect(ahead.loot("rare", 7)).resolves.toMatchObject({ rarity: "rare", level: 7 });
  }
  expect(ahead.monster()).toBeUndefined();
  expect(ahead.loot("rare", 7)).toBeUndefined();
  for (const moment of ["visit", "sale"] as const) {
    expect(ahead.banter(moment)).toEqual(expect.any(String));
  }
  expect(asked).toHaveLength(0);
});

test("a shop is stocked from what is written, a slot each", async () => {
  const { db, ahead, asked, answerAll } = slow();
  ahead.refill();
  await answerAll();
  const calls = asked.length;
  const game = { db, now: () => 1, rng: Math.random, models: ahead.models, ahead };
  const stock = await stockUp(game, { guildId: "g", userId: "ann" });
  expect(new Set(stock?.offers.map(({ item }) => item.slot)).size).toBe(3);
  expect(asked).toHaveLength(calls);
});

test("a player's request cuts off what is written ahead, which starts again after", async () => {
  const { ahead, asked, settle } = slow();
  ahead.refill();
  await settle();
  const players = ahead.models.complete([{ role: "user", content: "why?" }], { max_tokens: 1 });
  expect(asked[0]?.signal?.aborted).toBe(true);
  await settle();
  // Nothing more ahead while they wait.
  expect(asked).toHaveLength(2);
  asked[1]?.answer();
  await players;
  await settle();
  expect(asked).toHaveLength(3);
});

test("a player who wants what is being written gets it, uncut", async () => {
  const { ahead, asked, settle, answerAll } = slow();
  ahead.refill();
  await settle();
  const monster = ahead.monster();
  const other = ahead.models.complete([{ role: "user", content: "why?" }], { max_tokens: 1 });
  expect(asked[0]?.signal?.aborted).toBe(false);
  await answerAll();
  await expect(monster).resolves.toMatchObject({ name: expect.any(String) });
  await other;
});
