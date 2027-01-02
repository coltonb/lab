// A fight between players, as it is saved, and how one ends. The loser's
// character is gone for good. fight.ts plays it.
import { and, eq, or } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { duels, fightRewards, players } from "../db/schema.ts";
import { log } from "../log.ts";
import { mention } from "../protocol.ts";
import { addXp, character, type Member, ofMember, tally } from "./character.ts";
import { idleLimit } from "./rules.ts";

export type Duel = typeof duels.$inferSelect;

/** How often the same two can earn XP from each other. */
const rewardEvery = 60 * 60_000;

const between = ({ guildId, challenger }: Duel) =>
  and(eq(duels.guildId, guildId), eq(duels.challenger, challenger));

/**
 * Ends a duel, rewards the winner and deletes the loser. Says what came of it.
 * Call it in a transaction.
 */
export function settle(
  db: Db,
  duel: Duel,
  loserId: string,
  now: number,
  how: "killed" | "abandoned",
): string {
  const { guildId, challenger, opponent } = duel;
  const winnerId = loserId === challenger ? opponent : challenger;
  const winner = { guildId, userId: winnerId };
  const loser = { guildId, userId: loserId };
  const pair = [challenger, opponent].toSorted().join(":");
  const { level } = character(db, loser);
  const last = db
    .select()
    .from(fightRewards)
    .where(and(eq(fightRewards.guildId, guildId), eq(fightRewards.pair, pair)))
    .get();
  let reward = "No XP: these two fought too recently.";
  let xp = 0;
  if (!last || now - last.at >= rewardEvery) {
    xp = 25 * level;
    addXp(db, winner, xp);
    db.insert(fightRewards)
      .values({ guildId, pair, at: now })
      .onConflictDoUpdate({
        target: [fightRewards.guildId, fightRewards.pair],
        set: { at: now },
      })
      .run();
    reward = `+${xp} XP`;
  }
  tally(db, winner, "kills");
  db.delete(duels).where(between(duel)).run();
  // Everything else of theirs goes with the row, and a new one is made when
  // they next play.
  db.delete(players).where(ofMember(players, loser)).run();
  log("fight", { guildId, winner: winnerId, loser: loserId, level, xp, how });
  const { health } = character(db, winner);
  return [
    `💀 ${mention(loserId)} is dead, and their character is gone for good.`,
    `🏆 ${mention(winnerId)} wins with ${health} HP left. ${reward}`,
  ].join("\n");
}

const find = (db: Db, { guildId, userId }: Member): Duel | undefined =>
  db
    .select()
    .from(duels)
    .where(
      and(eq(duels.guildId, guildId), or(eq(duels.challenger, userId), eq(duels.opponent, userId))),
    )
    .get();

/**
 * Ends the member's duel if it was left too long, and says so. Whoever's turn it
 * was dies: otherwise walking away would be a way to flee.
 */
export function expire(db: Db, member: Member, now: number): string | undefined {
  const duel = find(db, member);
  if (!duel || now - duel.updatedAt < idleLimit) return undefined;
  return db.transaction(() => settle(db, duel, duel.turn, now, "abandoned"));
}

/** The member's duel, if one is under way. */
export function currentDuel(db: Db, member: Member, now: number): Duel | undefined {
  expire(db, member, now);
  return find(db, member);
}
