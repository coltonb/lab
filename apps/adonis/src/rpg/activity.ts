// A character does one thing at a time. Anything that would change them, or start
// something else, asks this first.
import type { Db } from "../db/open.ts";
import { runs } from "../db/schema.ts";
import { type Member, ofMember } from "./character.ts";
import { currentDuel } from "./duel.ts";

export type Activity = "adventuring" | "duelling" | "wishing" | "shopping";

// What takes the model a while, and so is not saved yet.
const held = new Map<string, Activity>();
const key = ({ guildId, userId }: Member) => `${guildId}/${userId}`;

/** Does something slow as the member's one activity. Undefined if they have another. */
export async function hold<T>(
  member: Member,
  activity: Activity,
  work: () => Promise<T>,
): Promise<T | undefined> {
  if (held.has(key(member))) return undefined;
  held.set(key(member), activity);
  try {
    return await work();
  } finally {
    held.delete(key(member));
  }
}

/** What the member is doing, if anything. Ends a duel left too long. */
export function busyWith(db: Db, member: Member, now: number): Activity | undefined {
  // First, as a run being written is not saved yet.
  const slow = held.get(key(member));
  if (slow) return slow;
  if (db.select().from(runs).where(ofMember(runs, member)).get()) return "adventuring";
  return currentDuel(db, member, now) ? "duelling" : undefined;
}

export const busy = (activity: Activity): string => {
  // It waits for them for good, and its message may be far up by now.
  const back = activity === "adventuring" ? " /adventure takes you back to it." : "";
  return `You're busy ${activity}. Finish that first.${back}`;
};
