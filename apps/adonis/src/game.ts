// What the game runs on, passed in so that tests and the play test can bring
// their own.
import type { Db } from "./db/open.ts";
import type { Models } from "./models.ts";
import type { Ahead } from "./rpg/ahead.ts";
import type { Rng } from "./rpg/rules.ts";

export type Game = {
  db: Db;
  now: () => number;
  rng: Rng;
  models: Models;
  // Left out where each thing should be written as it is wanted, and no sooner.
  ahead?: Ahead;
};
