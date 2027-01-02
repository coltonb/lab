import { and, eq } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { fightRewards } from "../db/schema.ts";
import { log } from "../log.ts";
import { mention } from "../protocol.ts";
import { currentRun } from "./adventure.ts";
import { addXp, character, type Member, setHealth, tally } from "./character.ts";
import { duel, type Rng } from "./rules.ts";

/** How often the same two can earn XP from each other. */
const rewardEvery = 60 * 60_000;

/** Why these two can't fight now, if they can't. */
export function cannotFight(db: Db, a: Member, b: Member, now: number): string | undefined {
  if (a.userId === b.userId) return "You can't fight yourself.";
  for (const member of [a, b]) {
    const who = mention(member.userId);
    if (currentRun(db, member, now)) return `${who} is away adventuring.`;
    if (character(db, member, now).health < 1) return `${who} is in no state to fight.`;
  }
  return undefined;
}

/** A fight to the death, and what it does to both. */
export function fight(db: Db, a: Member, b: Member, now: number, rng: Rng): string {
  const sides = [a, b] as const;
  const fighters = [character(db, a, now), character(db, b, now)] as const;
  const { winner, left, hits } = duel(rng, ...fighters);
  const loser = winner === 0 ? 1 : 0;
  const name = (side: 0 | 1) => mention(sides[side].userId);

  const blows = hits.slice(-6).map(({ by, damage }) => `${name(by)} hits for ${damage}.`);
  if (hits.length > blows.length) blows.unshift("…");

  setHealth(db, a, left[0], now);
  setHealth(db, b, left[1], now);
  const pair = [a.userId, b.userId].toSorted().join(":");
  const last = db
    .select()
    .from(fightRewards)
    .where(and(eq(fightRewards.guildId, a.guildId), eq(fightRewards.pair, pair)))
    .get();
  let reward = "No XP: these two fought too recently.";
  let earned = 0;
  if (!last || now - last.at >= rewardEvery) {
    const xp = 25 * fighters[loser].level;
    addXp(db, sides[winner], xp, now);
    db.insert(fightRewards)
      .values({ guildId: a.guildId, pair, at: now })
      .onConflictDoUpdate({ target: [fightRewards.guildId, fightRewards.pair], set: { at: now } })
      .run();
    reward = `+${xp} XP`;
    earned = xp;
  }
  tally(db, sides[winner], "kills");
  tally(db, sides[loser], "deaths");
  log("fight", {
    guildId: a.guildId,
    winner: sides[winner].userId,
    loser: sides[loser].userId,
    xp: earned,
  });
  return [
    `⚔️ ${name(0)} vs ${name(1)}`,
    ...blows,
    `💀 ${name(loser)} is dead. ${name(winner)} wins with ${left[winner]} HP left. ${reward}`,
  ].join("\n");
}
