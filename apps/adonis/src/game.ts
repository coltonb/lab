// What the game runs on, passed in so that tests and the play test can bring
// their own.
import type { Db } from "#/src/db/open.ts";
import type { Models } from "#/src/models.ts";
import type { Ahead } from "#/src/rpg/ahead.ts";
import type { Rng } from "#/src/rpg/rules.ts";

export type Game = {
  db: Db;
  now: () => number;
  rng: Rng;
  models: Models;
  // Left out where each thing should be written as it is wanted, and no sooner.
  ahead?: Ahead;
};
