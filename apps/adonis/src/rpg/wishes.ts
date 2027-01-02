// Wishes. A decision model only picks which one was asked for: what each gives,
// and how likely, is fixed here.
import type { Db } from "../db/open.ts";
import { items, players } from "../db/schema.ts";
import type { Game } from "../game.ts";
import { log } from "../log.ts";
import type { Models } from "../models.ts";
import { when } from "../protocol.ts";
import { adventuring, describe, findLoot } from "./adventure.ts";
import {
  addGold,
  addXp,
  character,
  give,
  type Member,
  ofMember,
  packSize,
  setHealth,
} from "./character.ts";
import { consumables, type LootKind, pick, type Slot, slots } from "./rules.ts";
import { wishText } from "./text.ts";

export const wishEvery = 60 * 60_000;
export const wishLimit = 200;
/** Less sure than this, and it isn't a wish the game knows. */
const sureEnough = 0.3;

type Character = ReturnType<typeof character>;

type Prize = {
  /** What happens, for the storyteller. */
  event: string;
  /** What the player got, said plainly. */
  outcome: string;
  give: (db: Db, member: Member) => void;
};

export type Wish = {
  /** What the decision model matches a player's words against. */
  means: string;
  /** What Adonis shouts about. */
  thing: string;
  /** The chance that it is granted. */
  odds: number;
  /** Why it would be wasted on this character. Costs them nothing. */
  cannot?: (me: Character) => string | undefined;
  /** Without one, the wish always fails. */
  grant?: (game: Game, me: Character) => Promise<Prize>;
};

const gear = (means: string, thing: string, odds: number, slot?: LootKind): Wish => ({
  means,
  thing,
  odds,
  cannot: (me) =>
    me.pack.length >= packSize ? "Your pack is full. Sell or drop something first." : undefined,
  grant: async ({ rng, models }, me) => {
    const item = await findLoot(models.complete, rng, me.level, slot);
    return {
      event: `${thing.charAt(0)}${thing.slice(1).toLowerCase()} appears before you.`,
      outcome: `${describe(item, me)} is in your pack.`,
      give: (db, member) =>
        void db
          .insert(items)
          .values({ ...item, ...member })
          .run(),
    };
  },
});

const slotWishes: Record<Slot, [means: string, thing: string]> = {
  head: ["a helmet, hat or crown", "A HELMET"],
  cape: ["a cape or cloak", "A CAPE"],
  neck: ["an amulet or necklace", "AN AMULET"],
  ammo: ["arrows or a quiver", "A QUIVER"],
  weapon: ["a weapon such as a sword, axe, bow or staff", "A WEAPON"],
  body: ["body armour or a chestplate", "A CHESTPLATE"],
  shield: ["a shield", "A SHIELD"],
  legs: ["leg armour or trousers", "A PAIR OF PLATE LEGS"],
  hands: ["gloves or gauntlets", "A PAIR OF GLOVES"],
  feet: ["boots or shoes", "A PAIR OF BOOTS"],
  ring: ["a ring", "A RING"],
};

/** To add a wish, add it here. */
export const wishes: Record<string, Wish> = {
  health: {
    means: "to be healed now: health, HP, rest, not dying",
    thing: "HEALING",
    odds: 0.75,
    cannot: (me) => (me.health >= me.maxHealth ? "You're already in full health." : undefined),
    grant: async () => ({
      event: "You feel healthy again.",
      outcome: "You are healed to full.",
      give: (db, member) => setHealth(db, member, character(db, member).maxHealth),
    }),
  },
  potion: {
    means: "potions to carry and drink later: a health potion, elixir or medicine",
    thing: "A HEALTH POTION",
    odds: 0.6,
    grant: async () => ({
      event: "Two little red bottles appear before you.",
      outcome: `Two ${consumables.potion.name}s are in your pack.`,
      give: (db, member) => give(db, member, "potion", 2),
    }),
  },
  experience: {
    means: "experience points, levels, getting stronger, wisdom or training",
    thing: "MORE BRAINS",
    odds: 0.6,
    grant: async (_game, me) => {
      const xp = 40 * me.level;
      return {
        event: "You feel much wiser.",
        outcome: `You gain ${xp} XP.`,
        give: (db, member) => addXp(db, member, xp),
      };
    },
  },
  gold: {
    means: "money: gold, coins, cash or riches",
    thing: "GOLD",
    odds: 0.5,
    grant: async (_game, me) => {
      const gold = 25 * me.level;
      return {
        event: "A pouch of coins drops into your hands.",
        outcome: `You gain ${gold} gold.`,
        give: (db, member) => addGold(db, member, gold),
      };
    },
  },
  equipment: gear("equipment or loot in general, without naming which piece", "A PRESENT", 0.55),
  ...Object.fromEntries(
    slots.map((slot) => [slot, gear(...slotWishes[slot], 0.45, slot)] as const),
  ),
  scroll: gear("a spell, magic or a scroll to learn one from", "A SPELL SCROLL", 0.45, "scroll"),
  forbidden: {
    means: "anything else, such as love, harm to someone, or more wishes",
    thing: "SOMETHING FORBIDDEN",
    odds: 0,
  },
};

/** What a failed wish looks like. Each costs the same. */
const mishaps = [
  "An anvil falls on your head.",
  "Lightning zaps you.",
  "A swarm of bees chases you.",
  "A goose bites you.",
];

export const wishDamage = (maxHealth: number): number => Math.ceil(maxHealth / 2);

const wishing = new Set<string>();

/** Why the member can't wish now, if they can't. */
export function cannotWish(db: Db, member: Member, now: number): string | undefined {
  if (wishing.has(`${member.guildId}/${member.userId}`)) return "One wish at a time.";
  if (adventuring(db, member, now)) return "No wishing while you're adventuring.";
  const next = character(db, member).wishedAt + wishEvery;
  if (now < next) return `You can wish again ${when(next)}.`;
  return undefined;
}

/** The wish the words ask for, and what the decision model made of them. */
async function route(choose: Models["choose"], words: string) {
  const { choice, probability } = await choose(
    words,
    "A player of a fantasy game makes a wish. What are they wishing for?",
    Object.fromEntries(Object.entries(wishes).map(([name, { means }]) => [name, means])),
  );
  const name = probability < sureEnough ? "forbidden" : choice;
  const wish = wishes[name];
  if (!wish) throw new Error("there is no such wish");
  return { wish, name, choice, probability };
}

/** Grants or punishes a wish, and says which. */
export async function makeWish(game: Game, member: Member, words: string): Promise<string> {
  const { db, now, rng, models } = game;
  const refused = cannotWish(db, member, now());
  if (refused) return refused;
  const key = `${member.guildId}/${member.userId}`;
  wishing.add(key);
  const began = now();
  // Filled in as the wish goes, and logged however it ends.
  const seen: Record<string, unknown> = { ...member, words, outcome: "error" };
  try {
    const { wish, name, choice, probability } = await route(models.choose, words);
    Object.assign(seen, {
      wish: name,
      choice,
      probability,
      odds: wish.odds,
      routeMs: now() - began,
    });
    const before = character(db, member);
    const wasted = wish.cannot?.(before);
    if (wasted) {
      seen["outcome"] = "wasted";
      return wasted;
    }
    const roll = rng();
    seen["roll"] = roll;
    const prize = roll < wish.odds ? await wish.grant?.(game, before) : undefined;
    const event = prize?.event ?? pick(rng, mishaps);
    const { shout, story } = await wishText(models.complete, wish.thing, event);

    // The models took a while, in which the member may have set off.
    wishing.delete(key);
    const late = cannotWish(db, member, now()) ?? wish.cannot?.(character(db, member));
    if (late) {
      seen["outcome"] = "late";
      return late;
    }
    // From now, as points and equipment may have changed the maximum since.
    const damage = wishDamage(character(db, member).maxHealth);
    db.transaction(() => {
      db.update(players).set({ wishedAt: now() }).where(ofMember(players, member)).run();
      if (prize) prize.give(db, member);
      else setHealth(db, member, character(db, member).health - damage);
    });
    Object.assign(seen, { outcome: prize ? "granted" : "failed", prize: prize?.outcome });
    const { health, maxHealth } = character(db, member);
    const known = wish.grant ? "" : "That's no wish the genie grants. ";
    return [
      `> ${words.replaceAll("\n", " ")}`,
      `**ADONIS:** ${shout}`,
      `*${story}*`,
      prize
        ? `✨ **Wish granted!** ${prize.outcome}`
        : `💥 **Wish failed!** ${known}You take ${damage} damage: ` + `❤️ ${health}/${maxHealth}.`,
    ].join("\n");
  } finally {
    wishing.delete(key);
    log("wish", { ...seen, ms: now() - began });
  }
}
