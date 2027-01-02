// Writes what the game will want next while players are busy reading, as the
// model takes seconds. A few of each are held, for when several play at once,
// and saved, as a deploy restarts the bot.
import { asc, count, eq } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { spares } from "../db/schema.ts";
import { failed } from "../log.ts";
import type { Models } from "../models.ts";
import { findLoot, type Loot, writeMonster, writeObstacle } from "./adventure.ts";
import { type LootKind, lootKinds, pickKind, type Rarity, rarityNames, type Rng } from "./rules.ts";
import { banterText, type Moment } from "./text.ts";

type Complete = Models["complete"];

export type Monster = Awaited<ReturnType<typeof writeMonster>>;
export type Obstacle = Awaited<ReturnType<typeof writeObstacle>>;
/** A row of the pool, which holds one of these. */
export type Written = { monster?: Monster; obstacle?: Obstacle; loot?: Loot; banter?: string };

export const perShelf = 3;
type Spare<K extends keyof Written> = NonNullable<Written[K]>;

export type Ahead = ReturnType<typeof writeAhead>;

export function writeAhead(models: Models, rng: Rng, db: Db) {
  // How many of the players' requests the model has.
  let waiting = 0;
  // What is being written ahead, and whether a player has since asked for it.
  let writing: { abort: AbortController; taken: boolean } | undefined;
  // After a failure, until a player does something, so as not to hammer it.
  let paused = false;

  /**
   * The spares of one kind of thing. Its writer is given what it depends on and
   * the key is made of just that, so that a spare serves whoever wants the same.
   */
  function shelf<K extends keyof Written, D extends string[]>(
    kind: K,
    make: (complete: Complete, held: Spare<K>[], ...needs: D) => Promise<Spare<K>>,
  ) {
    // Kept, as each remembers what is being written for it.
    const shelves = new Map<string, ReturnType<typeof open>>();
    function open(key: string, needs: D) {
      let job: { abort: AbortController; taken: boolean; done: Promise<Spare<K>> } | undefined;
      const rows = () =>
        db.select().from(spares).where(eq(spares.key, key)).orderBy(asc(spares.id)).all();
      const values = () => rows().flatMap(({ value }) => value[kind] ?? []);
      const remove = (id: number) => void db.delete(spares).where(eq(spares.id, id)).run();

      return {
        size: () =>
          db.select({ held: count() }).from(spares).where(eq(spares.key, key)).get()?.held ?? 0,
        write(): void {
          const abort = new AbortController();
          const writer: Complete = (messages, options) =>
            models.complete(messages, { ...options, signal: abort.signal });
          const mine = { abort, taken: false, done: make(writer, values(), ...needs) };
          job = mine;
          writing = mine;
          const settle = async () => {
            try {
              const value = await mine.done;
              if (!mine.taken)
                db.insert(spares)
                  .values({ key, value: { [kind]: value } })
                  .run();
            } catch (error) {
              // Cut off, it is written later.
              if (!abort.signal.aborted) {
                paused = true;
                failed("ahead", error);
              }
            }
            if (job === mine) job = undefined;
            if (writing === mine) writing = undefined;
            soon();
          };
          void settle();
        },
        /** The oldest, or the writing of one if that is under way. */
        take(): Promise<Spare<K>> | undefined {
          for (const row of rows()) {
            remove(row.id);
            const value = row.value[kind];
            if (value !== undefined) return Promise.resolve(value);
          }
          if (!job || job.taken || job.abort.signal.aborted) return undefined;
          job.taken = true;
          return job.done;
        },
        /** The oldest of those already written that fits. */
        takeWritten(fits: (value: Spare<K>) => boolean): Spare<K> | undefined {
          for (const row of rows()) {
            const value = row.value[kind];
            if (value === undefined || !fits(value)) continue;
            remove(row.id);
            return value;
          }
          return undefined;
        },
      };
    }
    return (...needs: D) => {
      const key = [kind, ...needs].join(":");
      const known = shelves.get(key) ?? open(key, needs);
      shelves.set(key, known);
      return known;
    };
  }

  const monsters = shelf("monster", (writer) => writeMonster(writer, rng))();
  const obstacles = shelf("obstacle", (writer) => writeObstacle(writer, rng))();
  // The level is no need of the writing, and is set when one is taken.
  const loot = shelf("loot", (writer, held, rarity: Rarity) => {
    // A slot not held yet, as a shop offers a different one in each.
    const free = lootKinds.filter((slot) => held.every((item) => item.slot !== slot));
    return findLoot(writer, rng, 1, pickKind(rng, free), rarity);
  });

  const banter = shelf("banter", (writer, _, moment: Moment) => banterText(writer, moment));

  let obstacleFaced = false;

  /** Writes one of whatever there is least of. */
  function next(): void {
    if (waiting || writing || paused) return;
    const stocks = rarityNames.map((rarity) => loot(rarity));
    const encounters = [monsters, obstacles];
    // A choice at an obstacle can win loot, so that goes before what follows.
    const play = obstacleFaced ? [...stocks, ...encounters] : [...encounters, ...stocks];
    // Banter last, as a stock line does without it.
    const order = [...play, banter("visit"), banter("sale")];
    order
      .map((stock) => ({ stock, size: stock.size() }))
      .filter(({ size }) => size < perShelf)
      // Stable, so that the order above settles ties.
      .toSorted((a, b) => a.size - b.size)[0]
      ?.stock.write();
  }
  // Later, as a player's next request follows straight on the one before.
  const soon = () => setImmediate(next);

  /** For players, who go first. */
  const complete: Complete = async (messages, options) => {
    waiting++;
    // The server takes one at a time, and stops what is hung up on.
    if (writing && !writing.taken) {
      writing.abort.abort();
      writing = undefined;
    }
    try {
      return await models.complete(messages, options);
    } finally {
      waiting--;
      soon();
    }
  };

  return {
    models: { ...models, complete },
    monster: () => monsters.take(),
    obstacle: () => obstacles.take(),
    loot: (rarity: Rarity, level: number) =>
      loot(rarity)
        .take()
        ?.then((item) => ({ ...item, level })),
    /** For what a shop says, if that is written. */
    banter: (moment: Moment) => banter(moment).takeWritten(() => true),
    /** For a shop, which waits on none: one already written, for an unused slot. */
    ware(rarity: Rarity, level: number, unused: readonly LootKind[]): Loot | undefined {
      const item = loot(rarity).takeWritten(({ slot }) => unused.includes(slot));
      return item && { ...item, level };
    },
    /** Writes until the pool is full. */
    refill(atObstacle = false): void {
      obstacleFaced = atObstacle;
      paused = false;
      soon();
    },
  };
}
