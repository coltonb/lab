import { afterEach, expect, test, vi } from "vitest";

import { writeAhead } from "../src/rpg/ahead.ts";
import { stub } from "../playtest/stub.ts";

/** A model that answers only when told to, and notes what it was hung up on. */
function slow() {
  const asked: { answer: () => void; signal: AbortSignal | undefined }[] = [];
  const complete: typeof stub.complete = (messages, options) =>
    new Promise((resolve, reject) => {
      const { signal } = options;
      asked.push({ answer: () => resolve(stub.complete(messages, options)), signal });
      signal?.addEventListener("abort", () => reject(new Error("hung up")));
    });
  const ahead = writeAhead({ ...stub, complete }, () => 0);
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  /** Answers all that is asked, until no more is. */
  const answerAll = async () => {
    await settle();
    for (let next = 0; next < asked.length; next++) {
      asked[next]?.answer();
      await settle();
      await settle();
    }
  };
  return { ahead, asked, settle, answerAll };
}

afterEach(() => {
  vi.restoreAllMocks();
});

test("what is written ahead is ready once, then written again", async () => {
  const { ahead, asked, answerAll } = slow();
  ahead.refill(1);
  await answerAll();
  const calls = asked.length;
  await expect(ahead.monster()).resolves.toMatchObject({ kind: expect.any(String) });
  await expect(ahead.obstacle()).resolves.toMatchObject({ text: expect.any(Object) });
  await expect(ahead.loot(1)).resolves.toMatchObject({ name: expect.any(String) });
  expect(ahead.monster()).toBeUndefined();
  expect(ahead.loot(2)).toBeUndefined();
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
