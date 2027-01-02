// Writes what an adventure will want next while its player is busy reading, as
// the model takes seconds. Only text no one has seen is held, in memory, so
// losing it costs nothing.
import { failed } from "../log.ts";
import type { Models } from "../models.ts";
import { findLoot, type Loot, writeMonster, writeObstacle } from "./adventure.ts";
import type { Rng } from "./rules.ts";

type Complete = Models["complete"];

/** One thing, written before it is wanted. */
type Spare<T> = {
  empty: () => boolean;
  write: () => void;
  /** The thing, or the writing of it if that is under way. */
  take: () => Promise<T> | undefined;
};

export type Ahead = ReturnType<typeof writeAhead>;

export function writeAhead(models: Models, rng: Rng) {
  // How many of the players' requests the model has.
  let waiting = 0;
  // What is being written ahead, and whether a player has since asked for it.
  let writing: { abort: AbortController; taken: boolean } | undefined;
  let planned: Spare<unknown>[] = [];

  function next(): void {
    if (waiting || writing) return;
    planned = planned.filter((spare) => spare.empty());
    planned.shift()?.write();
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

  function spare<T>(make: (complete: Complete) => Promise<T>): Spare<T> {
    let made: { value: T } | undefined;
    let job: { abort: AbortController; taken: boolean; done: Promise<T> } | undefined;
    const self: Spare<T> = {
      empty: () => !made,
      write: () => {
        const abort = new AbortController();
        const done = make((messages, options) =>
          models.complete(messages, { ...options, signal: abort.signal }),
        );
        const mine = { abort, taken: false, done };
        job = mine;
        writing = mine;
        const settle = async () => {
          try {
            const value = await done;
            if (!mine.taken) made = { value };
          } catch (error) {
            // Cut off, it is written later. Failed, it waits to be asked for.
            if (abort.signal.aborted) planned.unshift(self);
            else failed("ahead", error);
          }
          if (job === mine) job = undefined;
          if (writing === mine) writing = undefined;
          soon();
        };
        void settle();
      },
      take: () => {
        if (made) {
          const { value } = made;
          made = undefined;
          return Promise.resolve(value);
        }
        if (!job || job.taken || job.abort.signal.aborted) return undefined;
        job.taken = true;
        return job.done;
      },
    };
    return self;
  }

  const monster = spare((writer) => writeMonster(writer, rng));
  const obstacle = spare((writer) => writeObstacle(writer, rng));
  // By challenge, which its rarity and strength go by.
  const loot = new Map<number, Spare<Loot>>();
  const lootFor = (challenge: number) => {
    const known = loot.get(challenge) ?? spare((writer) => findLoot(writer, rng, challenge));
    loot.set(challenge, known);
    return known;
  };

  return {
    models: { ...models, complete },
    monster: monster.take,
    obstacle: obstacle.take,
    loot: (challenge: number) => loot.get(challenge)?.take(),
    /**
     * Writes whatever is missing. A run's challenge says which loot it may want,
     * which comes first at an obstacle, as a choice there can win it.
     */
    refill(challenge?: number, atObstacle = false): void {
      const encounters: Spare<unknown>[] = [monster, obstacle];
      const gear = challenge === undefined ? [] : [lootFor(challenge)];
      planned = atObstacle ? [...gear, ...encounters] : [...encounters, ...gear];
      soon();
    },
  };
}
