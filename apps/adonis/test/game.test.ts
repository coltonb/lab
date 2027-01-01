import { beforeEach, expect, test, vi } from "vitest";

import { open, type Db } from "../src/db/open.ts";
import { items, runs } from "../src/db/schema.ts";
import { act, currentRun, idleLimit, start } from "../src/rpg/adventure.ts";
import { addXp, character, equip, respec, setHealth, spend } from "../src/rpg/character.ts";
import { cannotFight, fight } from "../src/rpg/fight.ts";
import {
  duel,
  levelFor,
  msPerHealth,
  oddsFor,
  rarities,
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

beforeEach(() => {
  db = open(":memory:");
  time = 1_000_000_000;
  vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
    Response.json({ choices: [{ message: { content: "you *fool*" } }] }),
  );
});

test("health comes back with time", () => {
  setHealth(db, ann, 0, time);
  expect(character(db, ann, time).health).toBe(0);
  expect(character(db, ann, time + 10 * msPerHealth).health).toBe(10);
  expect(character(db, ann, time + 1000 * msPerHealth).health).toBe(100);
});

test("health, attack and defence come from scores, not the level", () => {
  addXp(db, ann, xpFor(4), time);
  const bare = { maxHealth: 100, attack: 10, defence: 0 };
  expect(character(db, ann, time)).toMatchObject({ level: 4, ...bare });
  for (const stat of ["constitution", "strength", "dexterity"] as const) spend(db, ann, stat, time);
  expect(character(db, ann, time)).toMatchObject({ maxHealth: 105, attack: 11, defence: 1 });
  expect(levelFor(xpFor(7) - 1)).toBe(6);
});

test("health lost stays lost when the maximum changes", () => {
  addXp(db, ann, xpFor(3), time);
  setHealth(db, ann, 3, time);
  spend(db, ann, "constitution", time);
  expect(character(db, ann, time)).toMatchObject({ health: 8, maxHealth: 105 });
  respec(db, ann);
  expect(character(db, ann, time)).toMatchObject({ health: 3, maxHealth: 100 });
  // Below nothing, it stops at 0, and coming back gives nothing extra.
  spend(db, ann, "constitution", time);
  setHealth(db, ann, 0, time);
  respec(db, ann);
  expect(character(db, ann, time).health).toBe(0);
  spend(db, ann, "constitution", time);
  expect(character(db, ann, time).health).toBe(0);
});

test("gear keeps to its rarity's bounds", () => {
  for (let i = 0; i < 1000; i++) {
    const gear = rollGear(Math.random, 1 + (i % 20));
    const { low, high } = rarities[gear.rarity];
    expect(gear.attack + gear.defence).toBeGreaterThanOrEqual(low);
    expect(gear.attack + gear.defence).toBeLessThanOrEqual(high);
    expect(gear.statBonus).toBeGreaterThanOrEqual(rarities[gear.rarity].statLow);
    expect(gear.statBonus).toBeLessThanOrEqual(rarities[gear.rarity].statHigh);
  }
});

test("worn equipment raises the odds of its stat's option", async () => {
  character(db, ann, time);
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
  expect(facing?.buttons.map(({ label }) => label)).toContain("CR 1 · Strength · YOU FOOL");
  // Would fail at careful's own 85%.
  const won = await act(db, ann, facing?.step ?? 0, "careful", now, rolls(0.9, 0.5));
  expect(won?.text).toContain("It works!");
  expect(oddsFor("careful", 100)).toBe(0.95);
});

test("an obstacle's buttons fit Discord's limit", async () => {
  vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
    Response.json({ choices: [{ message: { content: "a".repeat(200) } }] }),
  );
  const facing = await atObstacle();
  for (const { label } of facing?.buttons ?? []) expect(label.length).toBeLessThanOrEqual(80);
});

test("a duel ends with one dead", () => {
  const fighter = { health: 100, attack: 11, defence: 1 };
  const { winner, left } = duel(Math.random, fighter, fighter);
  expect(left[winner]).toBeGreaterThan(0);
  expect(left[winner === 0 ? 1 : 0]).toBe(0);
});

test("the winner of a fight earns XP, but not twice in an hour", () => {
  expect(fight(db, ann, bob, time, rolls(0))).toContain("+25 XP");
  expect(character(db, ann, time).xp).toBe(25);
  expect(cannotFight(db, ann, bob, time)).toContain("<@bob>");
  time += 1000 * msPerHealth;
  expect(cannotFight(db, ann, bob, time)).toBeUndefined();
  time += -999 * msPerHealth;
  expect(fight(db, ann, bob, time, rolls(0))).toContain("No XP");
});

// An obstacle first: the roll picks the second of the two kinds.
const atObstacle = () => start(db, ann, now, rolls(0.9, 0));

test("a run's haul is kept on stopping", async () => {
  const facing = await atObstacle();
  expect(facing?.buttons.map(({ action }) => action).toSorted()).toStrictEqual([
    "careful",
    "daring",
    "reckless",
  ]);
  expect(facing?.buttons[0]?.label).toContain("YOU FOOL");

  // Succeeds, and the reckless option always brings loot.
  const won = await act(db, ann, facing?.step ?? 0, "reckless", now, rolls(0, 0.5));
  expect(won?.text).toContain("+35 XP, +20 gold");
  expect(character(db, ann, time).xp).toBe(0);

  await act(db, ann, won?.step ?? 0, "stop", now, rolls(0));
  const after = character(db, ann, time);
  expect(after.xp).toBe(35);
  expect(after.gold).toBe(20);
  expect(after.pack).toMatchObject([{ name: "YOU FOOL" }]);
  equip(db, ann, after.pack[0]?.id ?? 0);
  expect(character(db, ann, time).equipped).toHaveLength(1);
});

test("a monster is introduced as a fight", async () => {
  const fought = await start(db, ann, now, rolls(0));
  expect(fought?.text).toContain("**Fight!** A swamp troll attacks you.");
});

test("dying loses the haul", async () => {
  const facing = await atObstacle();
  setHealth(db, ann, 1, time);
  const dead = await act(db, ann, facing?.step ?? 0, "careful", now, rolls(0.99, 0.5));
  expect(dead?.text).toContain("You died");
  expect(character(db, ann, time).health).toBe(0);
  expect(db.select().from(runs).all()).toHaveLength(0);
});

test("an old button does nothing", async () => {
  const facing = await atObstacle();
  const step = facing?.step ?? 0;
  await act(db, ann, step, "careful", now, rolls(0, 0.5));
  expect(await act(db, ann, step, "careful", now, rolls(0))).toBeUndefined();
});

test("waiting does not get out of an obstacle", async () => {
  await atObstacle();
  time += idleLimit;
  expect(currentRun(db, ann, time)).toBeUndefined();
  expect(character(db, ann, time).xp).toBe(0);
});

test("a run left between encounters is banked", async () => {
  const facing = await atObstacle();
  await act(db, ann, facing?.step ?? 0, "careful", now, rolls(0, 0.5));
  time += idleLimit;
  expect(currentRun(db, ann, time)).toBeUndefined();
  expect(character(db, ann, time).xp).toBe(10);
});

test("a step the model can't write changes nothing", async () => {
  const facing = await atObstacle();
  vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response(null, { status: 503 }));
  await expect(act(db, ann, facing?.step ?? 0, "reckless", now, rolls(0))).rejects.toThrow("503");
  expect(currentRun(db, ann, time)?.step).toBe(facing?.step);
  expect(db.select().from(items).all()).toHaveLength(0);
});
