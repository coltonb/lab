// A character does one thing at a time. Anything that would change them, or start
// something else, asks this first.
import type { Db } from "../db/open.ts";
import { currentRun } from "./adventure.ts";
import type { Member } from "./character.ts";
import { currentDuel } from "./duel.ts";
import { type Activity, holding } from "./hold.ts";

/** What the member is doing, if anything. Ends what was left too long. */
export function busyWith(db: Db, member: Member, now: number): Activity | undefined {
  // First, as a run being written is not saved yet.
  const held = holding(member);
  if (held) return held;
  if (currentRun(db, member, now)) return "adventuring";
  return currentDuel(db, member, now) ? "fighting" : undefined;
}
