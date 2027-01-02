import { beforeEach, expect, test } from "vitest";

import { open, type Db } from "../src/db/open.ts";
import { items, learned, players, runs } from "../src/db/schema.ts";
import type { Game } from "../src/game.ts";
import type { Models } from "../src/models.ts";
import { act, currentRun, drink, type Move, rest, start, turn } from "../src/rpg/adventure.ts";
import {
  addGold,
  addXp,
  character,
  equip,
  give,
  respec,
  setHealth,
  spend,
} from "../src/rpg/character.ts";
import { busyWith } from "../src/rpg/activity.ts";
import { currentDuel } from "../src/rpg/duel.ts";
import { cannotFight, duelTurn, startDuel } from "../src/rpg/fight.ts";
import { makeWish } from "../src/rpg/wishes.ts";
import { stub } from "../playtest/stub.ts";
import {
  type Consumable,
  fleeOdds,
  idleLimit,
  levelFor,
  oddsFor,
  rarities,
  restEvery,
  rollGear,
  xpFor,
} from "../src/rpg/rules.ts";

const ann = { guildId: "g", userId: "ann" };
const bob = { guildId: "g", userId: "bob" };

/** Returns these in turn, then the last of them for ever. */
const rolls =
  (...values: number[]) =>
  () =>
    (values.length > 1 ? values.shift() : values[0]) ?? 0;

let db: Db;
let time: number;
const now = () => time;

let models: Models;
const game = (rng: () => number): Game => ({ db, now, rng, models });
/** A model that always writes the same. */
const writing = (text: string) => ({ ...stub, complete: async () => text });

beforeEach(() => {
  db = open(":memory:");
  time = 1_000_000_000;
  models = writing("you *fool*");
});

test("health comes back by resting, at most every so often", () => {
  expect(rest(db, ann, time)).toContain("full health");
  setHealth(db, ann, 0);
  time += restEvery;
  expect(character(db, ann).health).toBe(0);
  expect(rest(db, ann, time)).toContain("100/100");
  expect(character(db, ann).health).toBe(100);
  setHealth(db, ann, 1);
  expect(rest(db, ann, time + restEvery - 1)).toContain("rest again");
  expect(character(db, ann).health).toBe(1);
  expect(rest(db, ann, time + restEvery)).toContain("100/100");
});

test("there is no resting on an adventure", async () => {
  setHealth(db, ann, 40);
  await atObstacle();
  expect(busyWith(db, ann, time)).toBe("adventuring");
  expect(character(db, ann).health).toBe(40);
});

test("health, attack and defence come from scores, not the level", () => {
  addXp(db, ann, xpFor(4));
  const bare = { maxHealth: 100, attack: 10, defence: 0 };
  expect(character(db, ann)).toMatchObject({ level: 4, ...bare });
  for (const stat of ["constitution", "strength", "dexterity"] as const) spend(db, ann, stat);
  expect(character(db, ann)).toMatchObject({ maxHealth: 105, attack: 11, defence: 1 });
  expect(levelFor(xpFor(7) - 1)).toBe(6);
});

test("health lost stays lost when the maximum changes", () => {
  addXp(db, ann, xpFor(3));
  setHealth(db, ann, 3);
  spend(db, ann, "constitution");
  expect(character(db, ann)).toMatchObject({ health: 8, maxHealth: 105 });
  respec(db, ann);
  expect(character(db, ann)).toMatchObject({ health: 3, maxHealth: 100 });
  // Below nothing, it stops at 0, and coming back gives nothing extra.
  spend(db, ann, "constitution");
  setHealth(db, ann, 0);
  respec(db, ann);
  expect(character(db, ann).health).toBe(0);
  spend(db, ann, "constitution");
  expect(character(db, ann).health).toBe(0);
});

test("gear keeps to its rarity's bounds", () => {
  for (let i = 0; i < 1000; i++) {
    const gear = rollGear(Math.random, 1 + (i % 20), "ring");
    const { low, high } = rarities[gear.rarity];
    expect(gear.attack + gear.defence).toBeGreaterThanOrEqual(low);
    expect(gear.attack + gear.defence).toBeLessThanOrEqual(high);
    expect(gear.statBonus).toBeGreaterThanOrEqual(rarities[gear.rarity].statLow);
    expect(gear.statBonus).toBeLessThanOrEqual(rarities[gear.rarity].statHigh);
  }
});

test("worn equipment raises the odds of its stat's option", async () => {
  character(db, ann);
  const item = {
    ...ann,
    slot: "head",
    rarity: "rare",
    name: "HAT",
    description: "A HAT!",
  } as const;
  // All zeroes tie careful to the first stat: strength.
  db.insert(items)
    .values({ ...item, attack: 0, defence: 0, stat: "strength", statBonus: 4, equipped: true })
    .run();
  const facing = await atObstacle();
  expect(facing?.buttons.map(({ label }) => label)).toContain("A · STR");
  expect(facing?.text).toContain("**A.** you fool\n-# STR · CR 1 · 93%");
  // Would fail at careful's own 85%.
  const won = await act(game(rolls(0.9, 0.5)), ann, facing?.step ?? 0, "careful");
  expect(won?.text).toContain("It works!");
  expect(oddsFor("careful", 100)).toBe(0.95);
});

/** Takes turns at attacking until one of the two is dead. */
function duelToDeath() {
  const first = startDuel(game(rolls(0)), ann, bob);
  let step = first.step ?? 0;
  let last = first.text;
  for (let turns = 0; currentDuel(db, ann, time); turns++) {
    const who = turns % 2 ? bob : ann;
    const played = duelTurn(game(rolls(0)), who, step++, "attack", undefined);
    if ("view" in played) last = played.view.text;
  }
  return last;
}

test("losing a duel resets the character, and the winner earns XP once an hour", () => {
  addGold(db, bob, 50);
  give(db, bob, "potion");
  expect(duelToDeath()).toContain("+25 XP");
  expect(character(db, ann)).toMatchObject({ xp: 25 });
  expect(character(db, bob)).toMatchObject({ xp: 0, gold: 0, health: 100, bag: [] });
  rest(db, ann, time);
  expect(duelToDeath()).toContain("No XP");
});

test("a duel is taken in turns, and holds its players until it ends", () => {
  const { step = 0, buttons } = startDuel(game(rolls(0)), ann, bob);
  expect(buttons.map(({ action }) => action)).toStrictEqual(["attack"]);
  expect(duelTurn(game(rolls(0)), bob, step, "attack", undefined)).toStrictEqual({
    refused: "It isn't your turn.",
  });
  expect(busyWith(db, ann, time)).toBe("fighting");
  expect(cannotFight(db, ann, bob, time)).toContain("busy fighting");
  expect(duelTurn(game(rolls(0)), ann, step, "attack", undefined)).toHaveProperty("view");
  // The same press again is a turn old.
  expect(duelTurn(game(rolls(0)), ann, step, "attack", undefined)).toHaveProperty("refused");
});

test("walking away from a duel on your turn is death", () => {
  addGold(db, ann, 50);
  addGold(db, bob, 50);
  startDuel(game(rolls(0)), ann, bob);
  time += idleLimit;
  expect(currentDuel(db, bob, time)).toBeUndefined();
  expect(character(db, ann).gold).toBe(0);
  expect(character(db, bob)).toMatchObject({ gold: 50, xp: 25 });
});

test("there is no escaping a duel", () => {
  character(db, ann);
  const spell = { kind: "escape" as const, power: 100 };
  const words = { name: "BYE", description: "Words." };
  const { id } = db
    .insert(learned)
    .values({ ...ann, ...words, rarity: "common", spell })
    .returning()
    .get();
  addXp(db, ann, xpFor(3));
  spend(db, ann, "wisdom");
  spend(db, ann, "wisdom");
  const { step = 0, castable = [] } = startDuel(game(rolls(0)), ann, bob);
  expect(castable.map(({ name }) => name)).toStrictEqual(["SPARK"]);
  const forced = duelTurn(game(rolls(0)), ann, step, "cast", String(id));
  expect(forced).toMatchObject({ view: { step } });
  expect(character(db, ann).mana).toBe(character(db, ann).maxMana);
});

test("a wish being granted holds off everything else", async () => {
  let grant: (picked: { choice: string; probability: number }) => void = () => {};
  const slow = {
    ...game(rolls(0)),
    models: {
      ...stub,
      choose: () =>
        new Promise<{ choice: string; probability: number }>((resolve) => (grant = resolve)),
    },
  };
  const wishing = makeWish(slow, ann, "gold");
  expect(busyWith(db, ann, time)).toBe("wishing");
  expect(cannotFight(db, ann, bob, time)).toContain("busy wishing");
  expect((await start(game(rolls(0)), ann))?.text).toContain("busy wishing");
  grant({ choice: "gold", probability: 1 });
  await wishing;
  expect(busyWith(db, ann, time)).toBeUndefined();
});

// An obstacle first: the roll picks the second of the two kinds.
const atObstacle = () => start(game(rolls(0.9, 0)), ann);

test("a run's haul is kept on stopping", async () => {
  const facing = await atObstacle();
  expect(facing?.buttons.map(({ action }) => action).toSorted()).toStrictEqual([
    "careful",
    "daring",
    "reckless",
  ]);
  expect(facing?.text).toContain("**A.** you fool");

  // Succeeds, and the reckless option always brings loot.
  const won = await act(game(rolls(0, 0.5)), ann, facing?.step ?? 0, "reckless");
  expect(won?.text).toContain("+35 XP, +20 gold");
  expect(character(db, ann).xp).toBe(0);

  await act(game(rolls(0)), ann, won?.step ?? 0, "stop");
  const after = character(db, ann);
  expect(after.xp).toBe(35);
  expect(after.gold).toBe(20);
  expect(after.pack).toMatchObject([{ name: "YOU FOOL" }]);
  equip(db, ann, after.pack[0]?.id ?? 0);
  expect(character(db, ann).equipped).toHaveLength(1);
});

// A monster first, and the player to move first.
const atMonster = () => start(game(rolls(0)), ann);
const press = (step: number | undefined, move: Move, rng = rolls(0), item?: Consumable) =>
  turn(db, ann, step ?? 0, move, item, time, rng);

test("a monster is fought a turn at a time, to a reward", async () => {
  let shown = await atMonster();
  expect(shown?.text).toContain("**Fight!** A you fool attacks you.");
  expect(shown?.text).toContain("(CR 1)");
  expect(shown?.buttons.map(({ action }) => action)).toStrictEqual(["attack", "flee", "auto"]);
  shown = press(shown?.step, "attack");
  expect(shown?.text).toContain("You hit for 2.");
  expect(shown?.text).toContain("It hits you for 2.");
  expect(shown?.text).toContain("❤️ 98/100");
  expect(shown?.buttons.map(({ action }) => action)).toStrictEqual(["attack", "flee"]);
  while (shown?.bag) shown = press(shown.step, "attack", rolls(0, 0.99, 0));
  expect(shown?.text).toContain("You win the fight");
  expect(shown?.buttons.map(({ action }) => action)).toStrictEqual(["go", "stop"]);
  expect(db.select().from(runs).get()).toMatchObject({ depth: 1, xp: 20, gold: 10, battle: null });
});

test("a monster that gets in first has struck already", async () => {
  const shown = await start(game(rolls(0, 0, 0, 0.5, 0)), ann);
  expect(shown?.text).toContain("It hits you for 2.");
  expect(character(db, ann).health).toBe(98);
});

test("auto battle fights to the end", async () => {
  const facing = await atMonster();
  const done = press(facing?.step, "auto");
  expect(done?.text).toContain("Auto battle");
  expect(done?.text).toContain("You win the fight");
  expect(done?.text).toContain("dropped a Health potion");
  expect(character(db, ann).bag).toStrictEqual([{ kind: "potion", count: 1 }]);
});

test("a fight's damage counts before it ends", async () => {
  const facing = await atMonster();
  press(facing?.step, "attack");
  time += idleLimit - 1;
  expect(character(db, ann).health).toBe(98);
});

test("getting away pays nothing and keeps the haul", async () => {
  const facing = await atMonster();
  const fled = press(facing?.step, "flee");
  expect(fled?.text).toContain("You get away");
  expect(db.select().from(runs).get()).toMatchObject({ depth: 0, xp: 0, gold: 0, battle: null });
});

test("failing to get away gives the monster a hit", async () => {
  const facing = await atMonster();
  const held = press(facing?.step, "flee", rolls(0.99, 0, 0));
  expect(held?.text).toContain("can't get away");
  expect(character(db, ann).health).toBe(98);
});

test("dexterity helps to flee, and a higher CR hinders, but never hopelessly", () => {
  expect(fleeOdds(12, 1)).toBeGreaterThan(fleeOdds(10, 1));
  expect(fleeOdds(10, 5)).toBeLessThan(fleeOdds(10, 1));
  expect(fleeOdds(10, 100)).toBe(0.2);
});

test("a potion costs the turn and heals, once for each held", async () => {
  setHealth(db, ann, 40);
  give(db, ann, "potion");
  const facing = await atMonster();
  const healed = press(facing?.step, "item", rolls(0), "potion");
  expect(healed?.text).toContain("+50 HP");
  expect(character(db, ann).health).toBe(88);
  expect(healed?.bag).toStrictEqual([]);
  // There is no other, so no turn passes.
  expect(press(healed?.step, "item", rolls(0), "potion")?.step).toBe(healed?.step);
});

test("a potion at full health is kept, and so is the turn", async () => {
  character(db, ann);
  give(db, ann, "potion");
  const facing = await atMonster();
  expect(press(facing?.step, "item", rolls(0), "potion")?.step).toBe(facing?.step);
  expect(character(db, ann).bag).toStrictEqual([{ kind: "potion", count: 1 }]);
});

test("a potion is not drunk for nothing", () => {
  character(db, ann);
  give(db, ann, "potion", 2);
  drink(db, ann, "potion");
  expect(character(db, ann).bag[0]?.count).toBe(2);
  setHealth(db, ann, 40);
  drink(db, ann, "potion");
  expect(character(db, ann)).toMatchObject({ health: 90, bag: [{ count: 1 }] });
});

test("an old turn button does nothing", async () => {
  const facing = await atMonster();
  press(facing?.step, "attack");
  expect(press(facing?.step, "attack")).toBeUndefined();
});

test("leaving a fight is a death, as of when the time ran out", async () => {
  await atMonster();
  time += idleLimit;
  expect(currentRun(db, ann, time)).toBeUndefined();
  expect(character(db, ann).health).toBe(0);
  expect(db.select().from(players).get()?.deaths).toBe(1);
});

test("dying loses the haul", async () => {
  const facing = await atObstacle();
  setHealth(db, ann, 1);
  const dead = await act(game(rolls(0.99, 0.5)), ann, facing?.step ?? 0, "careful");
  expect(dead?.text).toContain("You died");
  expect(character(db, ann).health).toBe(0);
  expect(db.select().from(runs).all()).toHaveLength(0);
});

test("an old button does nothing", async () => {
  const facing = await atObstacle();
  const step = facing?.step ?? 0;
  await act(game(rolls(0, 0.5)), ann, step, "careful");
  expect(await act(game(rolls(0)), ann, step, "careful")).toBeUndefined();
});

test("waiting does not get out of an obstacle", async () => {
  await atObstacle();
  time += idleLimit;
  expect(currentRun(db, ann, time)).toBeUndefined();
  expect(character(db, ann).xp).toBe(0);
});

test("a run left between encounters is banked", async () => {
  const facing = await atObstacle();
  await act(game(rolls(0, 0.5)), ann, facing?.step ?? 0, "careful");
  time += idleLimit;
  expect(currentRun(db, ann, time)).toBeUndefined();
  expect(character(db, ann).xp).toBe(10);
});

test("a step the model can't write changes nothing", async () => {
  const facing = await atObstacle();
  models.complete = async () => {
    throw new Error("the model said 503");
  };
  await expect(act(game(rolls(0)), ann, facing?.step ?? 0, "reckless")).rejects.toThrow("503");
  expect(currentRun(db, ann, time)?.step).toBe(facing?.step);
  expect(db.select().from(items).all()).toHaveLength(0);
});
