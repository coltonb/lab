// A character does one thing at a time. Anything that would change them, or start
// something else, asks this first.
import type { Db } from "#/src/db/open.ts";
import { duels, runs } from "#/src/db/schema.ts";
import { type Member, ofMember } from "#/src/rpg/character.ts";
import { currentDuel, inDuel } from "#/src/rpg/duel.ts";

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

/** Notes where what they are doing was shown. */
export function keepLink(db: Db, member: Member, link: string): void {
  db.update(runs).set({ link }).where(ofMember(runs, member)).run();
  db.update(duels).set({ link }).where(inDuel(member)).run();
}

/** Why they can't do something else, and where to finish what they are doing. */
export function busy(db: Db, member: Member, activity: Activity): string {
  const link =
    db.select().from(runs).where(ofMember(runs, member)).get()?.link ??
    db.select().from(duels).where(inDuel(member)).get()?.link;
  const refusal = `You're busy ${activity}, so you can't do that yet.`;
  return link ? `${refusal} Finish this first: ${link}` : refusal;
}
