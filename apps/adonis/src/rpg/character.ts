// What a character has, as the database holds it.
import { and, desc, eq, gt, sql } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { consumables, items, players, runs } from "../db/schema.ts";
import {
  abilities,
  type Consumable,
  consumableNames,
  fullAtFor,
  health,
  levelFor,
  maxHealth,
  msPerHealth,
  pointsPerLevel,
  power,
  type Stat,
} from "./rules.ts";

export type Member = { guildId: string; userId: string };

/** How many items fit unequipped. Discord's menus take no more. */
export const packSize = 25;

/** The rows of a table that are a member's. */
export const ofMember = (table: { guildId: any; userId: any }, { guildId, userId }: Member) =>
  and(eq(table.guildId, guildId), eq(table.userId, userId));

/**
 * A member's character, made on first sight. Health lost stays lost when the
 * maximum changes: otherwise changing equipment would heal.
 */
export function character(db: Db, member: Member, now: number) {
  const { guildId, userId } = member;
  db.insert(players).values({ guildId, userId }).onConflictDoNothing().run();
  const player = db.select().from(players).where(ofMember(players, member)).get();
  if (!player) throw new Error("the character is missing");
  const owned = db.select().from(items).where(ofMember(items, member)).orderBy(items.id).all();
  const equipped = owned.filter((item) => item.equipped);
  const level = levelFor(player.xp);
  const scores = abilities(equipped, player.spent);
  const max = maxHealth(scores);
  // Health doesn't come back during a fight, so that stalling doesn't heal.
  const battle = db.select().from(runs).where(ofMember(runs, member)).get()?.battle;
  const carried = db.select().from(consumables).where(ofMember(consumables, member)).all();
  const used = Object.values(player.spent).reduce((total, points) => total + points, 0);
  return {
    xp: player.xp,
    level,
    maxHealth: max,
    health: battle?.hp ?? health(player.fullAt, max, now),
    fighting: Boolean(battle),
    bag: consumableNames.flatMap((kind) => {
      const count = carried.find((held) => held.kind === kind)?.count ?? 0;
      return count > 0 ? [{ kind, count }] : [];
    }),
    fullAt: player.fullAt,
    wishedAt: player.wishedAt,
    gold: player.gold,
    ...power(scores, equipped),
    spent: player.spent,
    points: (level - 1) * pointsPerLevel - used,
    abilities: scores,
    equipped,
    pack: owned.filter((item) => !item.equipped),
  };
}

export function setHealth(db: Db, member: Member, to: number, now: number): void {
  const { maxHealth: max } = character(db, member, now);
  db.update(players)
    .set({ fullAt: fullAtFor(to, max, now) })
    .where(ofMember(players, member))
    .run();
}

/** Takes health. What is more than there is delays recovery, so it always costs. */
export function hurt(db: Db, member: Member, damage: number, now: number): void {
  const { fullAt } = character(db, member, now);
  db.update(players)
    .set({ fullAt: Math.max(fullAt, now) + damage * msPerHealth })
    .where(ofMember(players, member))
    .run();
}

/** Adds XP. */
export function addXp(db: Db, member: Member, xp: number, now: number): void {
  const before = character(db, member, now);
  db.update(players)
    .set({ xp: before.xp + xp })
    .where(ofMember(players, member))
    .run();
}

export function addGold(db: Db, member: Member, gold: number, now: number): void {
  const before = character(db, member, now);
  db.update(players)
    .set({ gold: before.gold + gold })
    .where(ofMember(players, member))
    .run();
}

export function give(db: Db, member: Member, kind: Consumable, count = 1): void {
  db.insert(consumables)
    .values({ ...member, kind, count })
    .onConflictDoUpdate({
      target: [consumables.guildId, consumables.userId, consumables.kind],
      set: { count: sql`${consumables.count} + ${count}` },
    })
    .run();
}

/** Uses one up. False if there is none. */
export function take(db: Db, member: Member, kind: Consumable): boolean {
  const held = and(
    ofMember(consumables, member),
    eq(consumables.kind, kind),
    gt(consumables.count, 0),
  );
  const { changes } = db
    .update(consumables)
    .set({ count: sql`${consumables.count} - 1` })
    .where(held)
    .run();
  return changes > 0;
}

/** Counts one more for the leaderboard. */
export function tally(db: Db, member: Member, count: "adventures" | "kills" | "deaths"): void {
  db.update(players)
    .set({ [count]: sql`${players[count]} + 1` })
    .where(ofMember(players, member))
    .run();
}

/** A server's best, by level and then XP. */
export const leaders = (db: Db, guildId: string) =>
  db
    .select()
    .from(players)
    .where(eq(players.guildId, guildId))
    .orderBy(desc(players.xp), desc(players.kills), desc(players.gold))
    .limit(10)
    .all()
    .map((player) => ({ ...player, level: levelFor(player.xp) }));

/** Puts an unspent point, if there is one, into an ability score. */
export function spend(db: Db, member: Member, stat: Stat, now: number): void {
  const { spent, points } = character(db, member, now);
  if (points < 1) return;
  db.update(players)
    .set({ spent: { ...spent, [stat]: (spent[stat] ?? 0) + 1 } })
    .where(ofMember(players, member))
    .run();
}

/** Takes back every spent point, to spend again. */
export function respec(db: Db, member: Member): void {
  db.update(players).set({ spent: {} }).where(ofMember(players, member)).run();
}

export function equip(db: Db, member: Member, id: number): void {
  db.transaction((tx) => {
    const mine = and(ofMember(items, member), eq(items.id, id));
    const item = tx.select().from(items).where(mine).get();
    if (!item) return;
    tx.update(items)
      .set({ equipped: false })
      .where(and(ofMember(items, member), eq(items.slot, item.slot)))
      .run();
    tx.update(items).set({ equipped: true }).where(mine).run();
  });
}

export function drop(db: Db, member: Member, id: number): void {
  db.delete(items)
    .where(and(ofMember(items, member), eq(items.id, id), eq(items.equipped, false)))
    .run();
}
