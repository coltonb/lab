// Writes what the game will want next while players are busy reading, as the
// model takes seconds. A few of each are held, for when several play at once,
// and saved, as a deploy restarts the bot.
import { asc, count, eq } from "drizzle-orm";

import type { Db } from "#/src/db/open.ts";
import { spares } from "#/src/db/schema.ts";
import { failed } from "#/src/log.ts";
import type { Models } from "#/src/models.ts";
import { findLoot, type Loot, writeMonster, writeObstacle } from "#/src/rpg/adventure.ts";
import { lootKinds, pickKind, type Rng } from "#/src/rpg/rules.ts";

type Complete = Models["complete"];

export type Monster = Awaited<ReturnType<typeof writeMonster>>;
export type Obstacle = Awaited<ReturnType<typeof writeObstacle>>;
/** A row of the pool, which holds one of these. */
export type Written = { monster?: Monster; obstacle?: Obstacle; loot?: Loot };

export const perShelf = 3;
// Levels whose loot is kept up: those last played at.
const levelsKept = 3;

export type Ahead = ReturnType<typeof writeAhead>;

export function writeAhead(models: Models, rng: Rng, db: Db) {
  // How many of the players' requests the model has.
  let waiting = 0;
  // What is being written ahead, and whether a player has since asked for it.
  let writing: { abort: AbortController; taken: boolean } | undefined;
  // After a failure, until a player does something, so as not to hammer it.
  let paused = false;

  /** The spares of one kind of thing. */
  function shelf<T>(
    key: string,
    read: (row: Written) => T | undefined,
    wrap: (value: T) => Written,
    make: (complete: Complete, held: T[]) => Promise<T>,
  ) {
    let job: { abort: AbortController; taken: boolean; done: Promise<T> } | undefined;
    const rows = () =>
      db.select().from(spares).where(eq(spares.key, key)).orderBy(asc(spares.id)).all();
    const values = () => rows().flatMap(({ value }) => read(value) ?? []);
    const remove = (id: number) => void db.delete(spares).where(eq(spares.id, id)).run();

    return {
      size: () =>
        db.select({ held: count() }).from(spares).where(eq(spares.key, key)).get()?.held ?? 0,
      write(): void {
        const abort = new AbortController();
        const writer: Complete = (messages, options) =>
          models.complete(messages, { ...options, signal: abort.signal });
        const mine = { abort, taken: false, done: make(writer, values()) };
        job = mine;
        writing = mine;
        const settle = async () => {
          try {
            const value = await mine.done;
            if (!mine.taken)
              db.insert(spares)
                .values({ key, value: wrap(value) })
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
      take(): Promise<T> | undefined {
        for (const row of rows()) {
          remove(row.id);
          const value = read(row.value);
          if (value !== undefined) return Promise.resolve(value);
        }
        if (!job || job.taken || job.abort.signal.aborted) return undefined;
        job.taken = true;
        return job.done;
      },
      /** Takes up to so many of those already written that can go together. */
      takeSome(most: number, clash: (a: T, b: T) => boolean): T[] {
        const taken: T[] = [];
        for (const row of rows()) {
          const value = read(row.value);
          if (value === undefined || taken.length >= most) continue;
          if (taken.some((other) => clash(other, value))) continue;
          remove(row.id);
          taken.push(value);
        }
        return taken;
      },
    };
  }

  const monsters = shelf(
    "monster",
    (row) => row.monster,
    (monster) => ({ monster }),
    (writer) => writeMonster(writer, rng),
  );
  const obstacles = shelf(
    "obstacle",
    (row) => row.obstacle,
    (obstacle) => ({ obstacle }),
    (writer) => writeObstacle(writer, rng),
  );
  // By challenge, which its rarity and strength go by.
  const loot = (challenge: number) =>
    shelf<Loot>(
      `loot:${challenge}`,
      (row) => row.loot,
      (item) => ({ loot: item }),
      // A slot not held yet, as a shop offers a different one in each.
      (writer, held) => {
        const free = lootKinds.filter((slot) => held.every((item) => item.slot !== slot));
        return findLoot(writer, rng, challenge, pickKind(rng, free));
      },
    );
  // Kept, as each remembers what is being written for it.
  const gear = new Map<number, ReturnType<typeof loot>>();
  const gearFor = (challenge: number) => {
    const known = gear.get(challenge) ?? loot(challenge);
    gear.set(challenge, known);
    return known;
  };

  // The latest first.
  let wanted: number[] = [];
  let obstacleFaced = false;

  /** Writes one of whatever there is least of. */
  function next(): void {
    if (waiting || writing || paused) return;
    const [latest, ...others] = wanted.map(gearFor);
    const first = latest ? [latest] : [];
    const encounters = [monsters, obstacles];
    // A choice at an obstacle can win loot, so that goes before what follows.
    const order = obstacleFaced
      ? [...first, ...encounters, ...others]
      : [...encounters, ...first, ...others];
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
    loot: (challenge: number) => gearFor(challenge).take(),
    /** For a shop: what is written for its level, no two for the same slot. */
    wares: (level: number, most: number) =>
      gearFor(level).takeSome(most, (a, b) => a.slot === b.slot),
    /**
     * Writes until the pool is full. A challenge says which loot is likely to be
     * wanted next.
     */
    refill(challenge?: number, atObstacle = false): void {
      if (challenge !== undefined) {
        wanted = [challenge, ...wanted.filter((known) => known !== challenge)];
        wanted = wanted.slice(0, levelsKept);
      }
      obstacleFaced = atObstacle;
      paused = false;
      soon();
    },
  };
}
