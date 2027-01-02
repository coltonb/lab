import { beforeEach, expect, test } from "vitest";

import { stub } from "../playtest/stub.ts";
import { open, type Db } from "../src/db/open.ts";
import { items } from "../src/db/schema.ts";
import type { Game } from "../src/game.ts";
import { busyWith } from "../src/rpg/activity.ts";
import { describe, type Move, start, turn } from "../src/rpg/adventure.ts";
import { makeWish } from "../src/rpg/wishes.ts";
import {
  addXp,
  character,
  equip,
  forget,
  learn,
  respec,
  setHealth,
  spend,
} from "../src/rpg/character.ts";
import {
  rollGear,
  spellCost,
  type SpellKind,
  spellKinds,
  spellPower,
  spells,
  xpFor,
} from "../src/rpg/rules.ts";

const ann = { guildId: "g", userId: "ann" };

/** Returns these in turn, then the last of them for ever. */
const rolls =
  (...values: number[]) =>
  () =>
    (values.length > 1 ? values.shift() : values[0]) ?? 0;

let db: Db;
const time = 1_000_000_000;
const game = (rng: () => number): Game => ({ db, now: () => time, rng, models: stub });

beforeEach(() => {
  db = open(":memory:");
});

function scroll(kind: SpellKind, power = 10, rarity: "common" | "legendary" = "common") {
  character(db, ann);
  return db
    .insert(items)
    .values({
      ...ann,
      slot: "scroll",
      rarity,
      name: kind.toUpperCase(),
      description: "Words.",
      attack: 0,
      defence: 0,
      spell: { kind, power },
    })
    .returning()
    .get();
}

/** Learns a spell, and meets a monster who lets the player move first. */
async function facing(kind: SpellKind, power: number) {
  addXp(db, ann, xpFor(3));
  spend(db, ann, "wisdom");
  spend(db, ann, "wisdom");
  learn(db, ann, scroll(kind, power).id);
  const shown = await start(game(rolls(0)), ann);
  const id = character(db, ann).spellbook.at(-1)?.id;
  return { step: shown?.step ?? 0, id: String(id) };
}

const press = (step: number, move: Move, value?: string, rng = rolls(0)) =>
  turn(db, ann, step, move, value, time, rng);

test("a scroll is unknown until they are wise enough to read it", () => {
  const item = scroll("ward", 14, "legendary");
  const reader = (wisdom: number) => ({ abilities: { ...character(db, ann).abilities, wisdom } });
  expect(describe(item, reader(19))).toBe("**Unknown scroll**");
  expect(describe(item, reader(20))).toContain("legendary ward scroll");
});

test("a scroll is learned with the Wisdom for it, which uses it up", () => {
  const { id } = scroll("mend");
  learn(db, ann, id);
  expect(character(db, ann).spellbook).toHaveLength(1);
  expect(character(db, ann).pack).toHaveLength(1);
  addXp(db, ann, xpFor(3));
  spend(db, ann, "wisdom");
  spend(db, ann, "wisdom");
  learn(db, ann, id);
  expect(character(db, ann).pack).toStrictEqual([]);
  const [, learned] = character(db, ann).spellbook;
  expect(learned?.name).toBe("MEND");
  forget(db, ann, learned?.id ?? 0);
  expect(character(db, ann).spellbook.map(({ name }) => name)).toStrictEqual(["SPARK"]);
});

test("a learned spell takes the Wisdom to cast, too", async () => {
  const { step, id } = await facing("bolt", 20);
  // As if the points had been moved, or the gear swapped.
  respec(db, ann);
  expect(press(step, "cast", id)?.text).not.toContain("You cast");
  expect(character(db, ann).mana).toBe(40);
});

test("a scroll can't be worn", () => {
  equip(db, ann, scroll("bolt").id);
  expect(character(db, ann).equipped).toStrictEqual([]);
});

test("Intelligence strengthens a spell", () => {
  const spell = { kind: "bolt", power: 20 } as const;
  expect(spellPower(spell, 10)).toBe(20);
  expect(spellPower(spell, 20)).toBe(30);
  expect(spellPower({ kind: "blur", power: 55 }, 30)).toBe(75);
});

test("the starter bolt costs mana, which resting restores", async () => {
  const shown = await start(game(rolls(0)), ann);
  const hit = press(shown?.step ?? 0, "cast", "0");
  expect(hit?.text).toContain("You cast SPARK. It hits for 12.");
  expect(character(db, ann).mana).toBe(32);
  expect(busyWith(db, ann, time)).toBe("adventuring");
});

test("a ward holds for the cast and three turns after", async () => {
  const { step, id } = await facing("ward", 1);
  // The monster hits for 6 on these rolls.
  let shown = press(step, "cast", id, rolls(0, 0.3));
  expect(shown?.text).toContain("It hits you for 5.");
  for (const left of [2, 1, 0]) {
    shown = press(shown?.step ?? 0, "flee", undefined, rolls(0.99, 0, 0.3));
    expect(shown?.text.includes(`ward: 1, ${left} more`)).toBe(left > 0);
  }
});

test("every spell can be cast", async () => {
  for (const kind of spellKinds) {
    db = open(":memory:");
    const { step, id } = await facing(kind, spells[kind].power.common[0]);
    setHealth(db, ann, 50);
    // Hurt in the fight too, so that a mend is of use.
    const first = press(step, "attack", undefined, rolls(0, 0, 0, 0));
    expect(press(first?.step ?? 0, "cast", id, rolls(0.5))?.text).toContain(
      `You cast ${kind.toUpperCase()}.`,
    );
    // 12 Wisdom.
    expect(character(db, ann).mana).toBe(
      46 - spellCost({ kind, power: spells[kind].power.common[0] }, 10),
    );
  }
});

test("thorns can finish a monster off", async () => {
  const { step, id } = await facing("thorns", 100);
  expect(press(step, "cast", id)?.text).toContain("You win the fight");
});

test("an escape never fails, and a better one costs less", async () => {
  const { step, id } = await facing("escape", 75);
  expect(press(step, "cast", id, rolls(0.999))?.text).toContain("You vanish.");
  // 12 Wisdom.
  expect(character(db, ann).mana).toBe(46 - 30);
  expect(spellCost({ kind: "escape", power: 100 }, 10)).toBe(5);
  expect(spellCost({ kind: "escape", power: 75 }, 20)).toBe(20);
  expect(spellCost({ kind: "escape", power: 100 }, 30)).toBe(5);
});

test("loot is sometimes a scroll", () => {
  expect(rollGear(() => 0, 1).spell).toMatchObject({ kind: "bolt" });
  expect(rollGear(() => 0.5, 1).spell).toBeUndefined();
});

test("a scroll can be wished for", async () => {
  expect(await makeWish(game(rolls(0)), ann, "a scroll")).toContain("Wish granted!");
  expect(character(db, ann).pack).toMatchObject([{ slot: "scroll" }]);
});
