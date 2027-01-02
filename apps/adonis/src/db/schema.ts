import { sql } from "drizzle-orm";
import {
  foreignKey,
  integer,
  primaryKey,
  sqliteTable,
  text,
  uniqueIndex,
} from "drizzle-orm/sqlite-core";

import type { Battle, Encounter, Loot } from "../rpg/adventure.ts";
import type { Written } from "../rpg/ahead.ts";
import type { Effect } from "../rpg/battle.ts";
import type { Abilities, Consumable, LootKind, Rarity, Spell, Stat } from "../rpg/rules.ts";
import type { Offer } from "../rpg/shop.ts";

// A character is one member of one server.
const member = { guildId: text().notNull(), userId: text().notNull() };

export const players = sqliteTable(
  "players",
  {
    ...member,
    xp: integer().notNull().default(0),
    // Health lost, rather than left, so that changing the maximum doesn't heal.
    damage: integer().notNull().default(0),
    // When they last rested, in ms, for its cooldown.
    restedAt: integer().notNull().default(0),
    // The points put into each ability score. What is left to spend follows
    // from the level.
    spent: text({ mode: "json" }).$type<Partial<Abilities>>().notNull().default({}),
    // When the last wish was made, in ms, for its cooldown.
    wishedAt: integer().notNull().default(0),
    // Mana spent, rather than left, like damage.
    manaSpent: integer().notNull().default(0),
    gold: integer().notNull().default(0),
    // For the leaderboard.
    adventures: integer().notNull().default(0),
    kills: integer().notNull().default(0),
    deaths: integer().notNull().default(0),
  },
  (table) => [primaryKey({ columns: [table.guildId, table.userId] })],
);

export const items = sqliteTable(
  "items",
  {
    id: integer().primaryKey({ autoIncrement: true }),
    ...member,
    slot: text().$type<LootKind>().notNull(),
    rarity: text().$type<Rarity>().notNull(),
    name: text().notNull(),
    description: text().notNull(),
    attack: integer().notNull(),
    defence: integer().notNull(),
    // The ability score it raises, and by how much. Older items raise none.
    stat: text().$type<Stat>(),
    statBonus: integer().notNull().default(0),
    equipped: integer({ mode: "boolean" }).notNull().default(false),
    // The level it was rolled at. Items from before this are worth the least.
    level: integer().notNull().default(1),
    // What a scroll holds.
    spell: text({ mode: "json" }).$type<Spell>(),
  },
  (table) => [
    foreignKey({
      columns: [table.guildId, table.userId],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
    uniqueIndex("one_item_per_slot")
      .on(table.guildId, table.userId, table.slot)
      .where(sql`${table.equipped} = 1`),
  ],
);

// The spells a member has learned from scrolls. The starter isn't kept.
export const learned = sqliteTable(
  "learned_spells",
  {
    id: integer().primaryKey({ autoIncrement: true }),
    ...member,
    rarity: text().$type<Rarity>().notNull(),
    name: text().notNull(),
    description: text().notNull(),
    spell: text({ mode: "json" }).$type<Spell>().notNull(),
  },
  (table) => [
    foreignKey({
      columns: [table.guildId, table.userId],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
  ],
);

// Things used up by using them, such as potions.
export const consumables = sqliteTable(
  "consumables",
  {
    ...member,
    kind: text().$type<Consumable>().notNull(),
    count: integer().notNull(),
  },
  (table) => [
    primaryKey({ columns: [table.guildId, table.userId, table.kind] }),
    foreignKey({
      columns: [table.guildId, table.userId],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
  ],
);

// An adventure under way. Saved, as a deploy restarts the bot.
export const runs = sqliteTable(
  "runs",
  {
    ...member,
    // Goes up with every change, so that an old message's buttons do nothing.
    step: integer().notNull(),
    // Successes so far.
    depth: integer().notNull().default(0),
    xp: integer().notNull().default(0),
    gold: integer().notNull().default(0),
    loot: text({ mode: "json" }).$type<Loot[]>().notNull(),
    // What happened last, to show again.
    story: text().notNull(),
    // The obstacle waiting for a choice, or null between encounters.
    encounter: text({ mode: "json" }).$type<Encounter>(),
    // The monster being fought, or null.
    battle: text({ mode: "json" }).$type<Battle>(),
    // Where it was last shown, to send its player back to.
    link: text(),
    updatedAt: integer().notNull(),
  },
  (table) => [
    primaryKey({ columns: [table.guildId, table.userId] }),
    foreignKey({
      columns: [table.guildId, table.userId],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
  ],
);

// What the shop offers a member. Saved, as a deploy restarts the bot.
export const shops = sqliteTable(
  "shops",
  {
    ...member,
    // When it was stocked, in ms. Its buttons name it, so that an old stock's
    // buy nothing.
    stockedAt: integer().notNull(),
    offers: text({ mode: "json" }).$type<Offer[]>().notNull(),
    // What Adonis last said there.
    banter: text(),
  },
  (table) => [
    primaryKey({ columns: [table.guildId, table.userId] }),
    foreignKey({
      columns: [table.guildId, table.userId],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
  ],
);

// Written before anyone wants it, and no one's until taken.
export const spares = sqliteTable("spares", {
  id: integer().primaryKey({ autoIncrement: true }),
  // Which kind of thing, and for loot, the challenge it was rolled for.
  key: text().notNull(),
  value: text({ mode: "json" }).$type<Written>().notNull(),
});

// A duel under way. A member is in one at most.
export const duels = sqliteTable(
  "duels",
  {
    guildId: text().notNull(),
    // The two user IDs, and whose turn it is.
    challenger: text().notNull(),
    opponent: text().notNull(),
    turn: text().notNull(),
    // Goes up with every turn, so that an old message's buttons do nothing.
    step: integer().notNull(),
    // Spells at work, by who cast them.
    effects: text({ mode: "json" }).$type<Record<string, Effect[]>>().notNull(),
    // What happened last, to show again.
    story: text().notNull(),
    // Where it was last shown, to send its players back to.
    link: text(),
    updatedAt: integer().notNull(),
  },
  (table) => [
    primaryKey({ columns: [table.guildId, table.challenger] }),
    foreignKey({
      columns: [table.guildId, table.challenger],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
    foreignKey({
      columns: [table.guildId, table.opponent],
      foreignColumns: [players.guildId, players.userId],
    }).onDelete("cascade"),
  ],
);

// The last XP each pair of fighters gave, to limit farming.
export const fightRewards = sqliteTable(
  "fight_rewards",
  {
    guildId: text().notNull(),
    // The two user IDs, in order.
    pair: text().notNull(),
    at: integer().notNull(),
  },
  (table) => [primaryKey({ columns: [table.guildId, table.pair] })],
);
