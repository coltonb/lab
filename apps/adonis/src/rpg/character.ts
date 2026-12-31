// What a character has, as the database holds it.
import { and, eq } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { items, players } from "../db/schema.ts";
import { abilities, fullAtFor, health, levelFor, maxHealth, power } from "./rules.ts";

export type Member = { guildId: string; userId: string };

/** How many items fit unequipped. Discord's menus take no more. */
export const packSize = 25;

/** The rows of a table that are a member's. */
export const ofMember = (table: { guildId: any; userId: any }, { guildId, userId }: Member) =>
  and(eq(table.guildId, guildId), eq(table.userId, userId));

/** A member's character, made on first sight. */
export function character(db: Db, member: Member, now: number) {
  const { guildId, userId } = member;
  db.insert(players).values({ guildId, userId }).onConflictDoNothing().run();
  const player = db.select().from(players).where(ofMember(players, member)).get();
  if (!player) throw new Error("the character is missing");
  const owned = db.select().from(items).where(ofMember(items, member)).orderBy(items.id).all();
  const equipped = owned.filter((item) => item.equipped);
  const level = levelFor(player.xp);
  const max = maxHealth(level);
  return {
    xp: player.xp,
    level,
    maxHealth: max,
    health: health(player.fullAt, max, now),
    fullAt: player.fullAt,
    ...power(level, equipped),
    abilities: abilities(equipped),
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

/** Adds XP. Health lost stays lost, so a new level's health is there at once. */
export function addXp(db: Db, member: Member, xp: number, now: number): void {
  const before = character(db, member, now);
  db.update(players)
    .set({ xp: before.xp + xp })
    .where(ofMember(players, member))
    .run();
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
