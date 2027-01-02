// The game's numbers. Nothing here touches Discord, the database or the model.

/** A number from 0 up to 1. */
export type Rng = () => number;

/** A whole number from low to high, both included. */
export const roll = (rng: Rng, low: number, high: number): number =>
  low + Math.floor(rng() * (high - low + 1));

export function pick<T>(rng: Rng, from: readonly T[]): T {
  const picked = from[Math.floor(rng() * from.length)];
  if (picked === undefined) throw new Error("nothing to pick from");
  return picked;
}

// Old School RuneScape's equipment slots.
export const slots = [
  "head",
  "cape",
  "neck",
  "ammo",
  "weapon",
  "body",
  "shield",
  "legs",
  "hands",
  "feet",
  "ring",
] as const;
export type Slot = (typeof slots)[number];

// D&D's ability scores.
export const stats = [
  "strength",
  "dexterity",
  "constitution",
  "intelligence",
  "wisdom",
  "charisma",
] as const;
export type Stat = (typeof stats)[number];
export type Abilities = Record<Stat, number>;

/** Every score before spent points and equipment. */
export const baseScore = 10;

/** Each level after the first gives this many to spend on ability scores. */
export const pointsPerLevel = 1;

/** As D&D abbreviates it: STR, DEX and so on. */
export const statShort = (stat: Stat): string => stat.slice(0, 3).toUpperCase();

export const statName = (stat: Stat): string => stat.charAt(0).toUpperCase() + stat.slice(1);

// From most to least common. low and high bound the attack and defence each
// gives, and statLow and statHigh the ability score. An item is worth price per
// item level, as what players earn grows with theirs.
export const rarityNames = ["common", "uncommon", "rare", "epic", "legendary"] as const;
export type Rarity = (typeof rarityNames)[number];

// What loot can be: gear for a slot, or a scroll holding a spell.
export const lootKinds = [...slots, "scroll"] as const;
export type LootKind = (typeof lootKinds)[number];

/** How much of loot is scrolls. */
export const scrollChance = 0.15;

/** Picks what a piece of loot is to be, from those allowed. */
export function pickKind(rng: Rng, from: readonly LootKind[] = lootKinds): LootKind {
  const gear = from.filter((kind) => kind !== "scroll");
  if (gear.length === from.length || !gear.length) return pick(rng, from);
  const at = rng();
  if (at < scrollChance) return "scroll";
  return pick(() => (at - scrollChance) / (1 - scrollChance), gear);
}

// Spells. Each takes a turn. The numbers are at 10 Intelligence, and a scroll's
// are rolled between those of its rarity. `turns` is how long one lasts after
// the turn it is cast on, and none is at once.
export const spellKinds = [
  "bolt",
  "drain",
  "mend",
  "ward",
  "leech",
  "enchant",
  "thorns",
  "blur",
  "hex",
  "surge",
  "execute",
  "escape",
] as const;
export type SpellKind = (typeof spellKinds)[number];
export type Spell = { kind: SpellKind; power: number };

type Range = readonly [low: number, high: number];
export const spells = {
  bolt: {
    mana: 8,
    turns: 0,
    power: {
      common: [14, 18],
      uncommon: [18, 24],
      rare: [24, 32],
      epic: [32, 45],
      legendary: [50, 70],
    },
  },
  drain: {
    mana: 12,
    turns: 0,
    power: {
      common: [10, 14],
      uncommon: [14, 18],
      rare: [18, 24],
      epic: [24, 32],
      legendary: [35, 50],
    },
  },
  mend: {
    mana: 12,
    turns: 0,
    power: {
      common: [20, 30],
      uncommon: [28, 38],
      rare: [36, 48],
      epic: [48, 65],
      legendary: [70, 90],
    },
  },
  ward: {
    mana: 15,
    turns: 3,
    power: {
      common: [4, 6],
      uncommon: [5, 7],
      rare: [7, 9],
      epic: [9, 12],
      legendary: [12, 16],
    },
  },
  leech: {
    mana: 15,
    turns: 3,
    power: {
      common: [4, 6],
      uncommon: [5, 7],
      rare: [6, 9],
      epic: [8, 11],
      legendary: [10, 14],
    },
  },
  enchant: {
    mana: 15,
    turns: 3,
    power: {
      common: [5, 7],
      uncommon: [6, 9],
      rare: [8, 12],
      epic: [11, 15],
      legendary: [14, 20],
    },
  },
  thorns: {
    mana: 12,
    turns: 3,
    power: {
      common: [5, 7],
      uncommon: [6, 9],
      rare: [8, 12],
      epic: [11, 15],
      legendary: [14, 20],
    },
  },
  // Percentages: the chance that a monster's hit misses, and how much weaker
  // its hits are.
  blur: {
    mana: 15,
    turns: 3,
    power: {
      common: [20, 25],
      uncommon: [25, 30],
      rare: [30, 38],
      epic: [38, 46],
      legendary: [46, 55],
    },
  },
  hex: {
    mana: 15,
    turns: 3,
    power: {
      common: [20, 25],
      uncommon: [25, 30],
      rare: [30, 38],
      epic: [38, 46],
      legendary: [46, 55],
    },
  },
  // The most it can do.
  surge: {
    mana: 10,
    turns: 0,
    power: {
      common: [30, 40],
      uncommon: [40, 52],
      rare: [52, 68],
      epic: [68, 90],
      legendary: [100, 140],
    },
  },
  // What it does to a badly hurt monster.
  execute: {
    mana: 12,
    turns: 0,
    power: {
      common: [28, 36],
      uncommon: [36, 48],
      rare: [48, 62],
      epic: [62, 85],
      legendary: [95, 130],
    },
  },
  // Always gets away. A stronger one costs less: see `spellCost`.
  escape: {
    mana: 105,
    turns: 0,
    power: {
      common: [70, 75],
      uncommon: [75, 80],
      rare: [80, 85],
      epic: [85, 92],
      legendary: [95, 100],
    },
  },
} as const satisfies Record<
  SpellKind,
  { mana: number; turns: number; power: Record<Rarity, Range> }
>;

/** Restored by resting. Like health, what is spent stays spent if the most changes. */
export const maxMana = ({ wisdom }: Abilities): number => 40 + 3 * (wisdom - baseScore);

// The most a percentage can reach, whatever the Intelligence.
const mostPower: Partial<Record<SpellKind, number>> = { blur: 75, hex: 75 };

const boosted = (intelligence: number): number => 1 + 0.05 * (intelligence - baseScore);

/** What a spell does in the hands of someone with this Intelligence. */
export const spellPower = ({ kind, power }: Spell, intelligence: number): number =>
  Math.min(mostPower[kind] ?? Infinity, Math.round(power * boosted(intelligence)));

const leastEscapeMana = 5;

/** The mana it takes to cast. An escape never fails, so its power buys a discount. */
export const spellCost = ({ kind, power }: Spell, intelligence: number): number =>
  kind === "escape"
    ? Math.max(leastEscapeMana, Math.round((spells.escape.mana - power) / boosted(intelligence)))
    : spells[kind].mana;

/** An execute does its full damage to a monster with this share of health or less. */
export const executeBelow = 0.4;
/** The chance that a surge goes off in your face, for a quarter of its base power. */
export const backfireChance = 1 / 6;

/** What a spell does, in words. */
export function effect(spell: Spell, intelligence: number): string {
  const power = spellPower(spell, intelligence);
  const { turns } = spells[spell.kind];
  return {
    bolt: `${power} damage, never misses`,
    drain: `${power} damage, healing you half`,
    mend: `heals ${power}`,
    ward: `monster hits do ${power} less for ${turns} turns`,
    leech: `your hits heal ${power} for ${turns} turns`,
    enchant: `your hits do ${power} more for ${turns} turns`,
    thorns: `a monster that hits you takes ${power} for ${turns} turns`,
    blur: `${power}% of monster hits miss for ${turns} turns`,
    hex: `monster hits are ${power}% weaker for ${turns} turns`,
    surge: `anything up to ${power} damage, and it may backfire`,
    execute: `${power} damage to a badly hurt monster, else a third`,
    escape: "gets you away, without fail",
  }[spell.kind];
}

// The Wisdom to make out what a scroll holds, and to learn it. No roll.
export const scrollWisdom = {
  common: { read: 10, learn: 12 },
  uncommon: { read: 12, learn: 14 },
  rare: { read: 14, learn: 17 },
  epic: { read: 17, learn: 20 },
  legendary: { read: 20, learn: 24 },
} as const satisfies Record<Rarity, { read: number; learn: number }>;

/** Casting takes the Wisdom that learning did, so that it can't be borrowed. */
export const canCast = ({ id, rarity }: { id: number; rarity: Rarity }, wisdom: number): boolean =>
  id === starterSpell.id || wisdom >= scrollWisdom[rarity].learn;

/** The one spell everyone starts with. */
export const starterSpell = {
  id: 0,
  name: "SPARK",
  description: "A little crackle from your fingertips. Everyone's first trick.",
  rarity: "common",
  spell: { kind: "bolt", power: 12 },
} as const;

/** How many spells fit, the starter among them. Discord's menus take no more. */
export const spellbookSize = 25;

export const rarities = {
  common: { weight: 60, low: 1, high: 3, statLow: 1, statHigh: 2, price: 30 },
  uncommon: { weight: 25, low: 3, high: 6, statLow: 2, statHigh: 3, price: 60 },
  rare: { weight: 10, low: 6, high: 10, statLow: 3, statHigh: 4, price: 120 },
  epic: { weight: 4, low: 10, high: 15, statLow: 4, statHigh: 6, price: 240 },
  legendary: { weight: 1, low: 15, high: 22, statLow: 6, statHigh: 8, price: 600 },
} as const satisfies Record<
  Rarity,
  { weight: number; low: number; high: number; statLow: number; statHigh: number; price: number }
>;

/** What an item is worth: what the shop asks for it. */
export const worth = (rarity: Rarity, level: number): number => rarities[rarity].price * level;

// The shop buys back for a share of the worth, which Charisma raises. Always
// less than all of it, or buying and selling would make gold.
export const sellPercent = (charisma: number): number =>
  Math.min(75, 25 + 2 * (charisma - baseScore));

export const sellPrice = (rarity: Rarity, level: number, charisma: number): number =>
  Math.floor((worth(rarity, level) * sellPercent(charisma)) / 100);

export type Bonus = { attack: number; defence: number };
// Optional, as items from before ability scores have none.
export type Boost = { stat?: Stat | null; statBonus?: number };
// The level is the one it was rolled at, which sets its worth.
// A scroll's slot is "scroll", and it alone has a spell.
export type Gear = Bonus &
  Boost & { slot: LootKind; rarity: Rarity; level?: number; spell?: Spell | null };

/** A higher challenge rating makes the rarer tiers likelier. */
function rollRarity(rng: Rng, challenge: number): Rarity {
  const boost = 1 + 0.1 * (Math.min(challenge, 30) - 1);
  const weights = rarityNames.map(
    (rarity, tier) => [rarity, rarities[rarity].weight * boost ** tier] as const,
  );
  let left = rng() * weights.reduce((total, [, weight]) => total + weight, 0);
  for (const [rarity, weight] of weights) {
    left -= weight;
    if (left < 0) return rarity;
  }
  return "common";
}

export function rollSpell(rng: Rng, rarity: Rarity): Spell {
  const kind = pick(rng, spellKinds);
  const [low, high] = spells[kind].power[rarity];
  return { kind, power: roll(rng, low, high) };
}

export function rollGear(rng: Rng, challenge: number, slot: LootKind = pickKind(rng)): Gear {
  const rarity = rollRarity(rng, challenge);
  if (slot === "scroll") {
    const spell = rollSpell(rng, rarity);
    return { slot, rarity, attack: 0, defence: 0, statBonus: 0, level: challenge, spell };
  }
  const bonus = roll(rng, rarities[rarity].low, rarities[rarity].high);
  const attack = {
    weapon: bonus,
    ammo: bonus,
    cape: roll(rng, 0, bonus),
    neck: roll(rng, 0, bonus),
    ring: roll(rng, 0, bonus),
    head: 0,
    body: 0,
    shield: 0,
    legs: 0,
    hands: 0,
    feet: 0,
  }[slot];
  const stat = pick(rng, stats);
  const statBonus = roll(rng, rarities[rarity].statLow, rarities[rarity].statHigh);
  return { slot, rarity, attack, defence: bonus - attack, stat, statBonus, level: challenge };
}

/** Level n takes 50 n (n - 1) XP in all. */
export const levelFor = (xp: number): number => Math.floor((1 + Math.sqrt(1 + (4 * xp) / 50)) / 2);
export const xpFor = (level: number): number => 50 * level * (level - 1);

/** How often a hurt character can rest, which heals them to full. */
export const restEvery = 60 * 60_000;

export function abilities(equipped: readonly Boost[], spent: Partial<Abilities>): Abilities {
  const scores: Abilities = {
    strength: baseScore,
    dexterity: baseScore,
    constitution: baseScore,
    intelligence: baseScore,
    wisdom: baseScore,
    charisma: baseScore,
  };
  for (const stat of stats) scores[stat] += spent[stat] ?? 0;
  for (const { stat, statBonus = 0 } of equipped) if (stat) scores[stat] += statBonus;
  return scores;
}

// Health, attack and defence come from ability scores, not the level, so that
// points are a choice of build.
export const maxHealth = ({ constitution }: Abilities): number =>
  100 + 5 * (constitution - baseScore);

export function power({ strength, dexterity }: Abilities, equipped: readonly Bonus[]): Bonus {
  return {
    attack: equipped.reduce((total, item) => total + item.attack, strength),
    defence: equipped.reduce((total, item) => total + item.defence, dexterity - baseScore),
  };
}

export type Fighter = Bonus & { health: number };

export function rollEnemy(rng: Rng, challenge: number): Fighter {
  // Slow enough for a character whose only growth is equipment.
  const base = 21 + 5 * challenge;
  return {
    health: roll(rng, Math.floor(base * 0.8), Math.ceil(base * 1.2)),
    attack: 5 + Math.round(1.5 * challenge),
    defence: Math.floor((challenge - 1) / 2),
  };
}

/** One attack: the damage it does, which is none if it misses. */
export function strike(rng: Rng, { attack }: Bonus, { defence }: Bonus): number {
  if (rng() >= attack / (attack + defence + 1)) return 0;
  return roll(rng, 1, 2 + Math.floor(attack / 2));
}

// Both sides of a monster fight hit this much harder than in /fight, as each of
// its turns takes a press.
export const monsterFightDamage = 2;

// Fleeing is Dexterity against the monster's CR. A level's point spent on it
// more than keeps up with monsters a CR harder, and it is never hopeless.
export const fleeOdds = (dexterity: number, cr: number): number =>
  Math.max(0.2, Math.min(0.95, 0.6 + 0.03 * (dexterity - baseScore) - 0.02 * (cr - 1)));

// Things used up by using them. To add one, add it here; one that does more
// than heal needs a field for it.
export const consumables = {
  potion: { name: "Health potion", emoji: "🧪", heal: 50 },
} as const;
export type Consumable = keyof typeof consumables;
const isConsumable = (name: string): name is Consumable => name in consumables;
export const consumableNames = Object.keys(consumables).filter(isConsumable);

/** The chance that a beaten monster drops a health potion. */
export const potionChance = 0.3;

/** Takes turns until one is dead. Returns the winner and what each has left. */
export function duel(rng: Rng, first: Fighter, second: Fighter) {
  const fighters = [first, second] as const;
  const left: [number, number] = [first.health, second.health];
  const hits: { by: 0 | 1; damage: number }[] = [];
  let by: 0 | 1 = rng() < 0.5 ? 0 : 1;
  while (left[0] > 0 && left[1] > 0) {
    const other = by === 0 ? 1 : 0;
    const damage = Math.min(left[other], strike(rng, fighters[by], fighters[other]));
    if (damage > 0) {
      left[other] -= damage;
      hits.push({ by, damage });
    }
    by = other;
  }
  const winner: 0 | 1 = left[0] > 0 ? 0 : 1;
  return { winner, left, hits };
}

// An obstacle's three options. A button shows cr above the challenge rating,
// in place of the odds: higher is harder and pays more. Reward is XP and gold per challenge rating, and
// the chance of loot; damage is what failing costs.
export const riskNames = ["careful", "daring", "reckless"] as const;
export type Risk = (typeof riskNames)[number];

export const risks = {
  careful: {
    cr: 0,
    odds: 0.85,
    xp: 10,
    gold: 5,
    loot: 0,
    damage: (challenge: number) => 8 + challenge,
  },
  daring: {
    cr: 2,
    odds: 0.6,
    xp: 20,
    gold: 10,
    loot: 0.35,
    damage: (challenge: number) => 18 + 2 * challenge,
  },
  reckless: {
    cr: 4,
    odds: 0.35,
    xp: 35,
    gold: 20,
    loot: 1,
    damage: (challenge: number) => 35 + 3 * challenge,
  },
} as const satisfies Record<Risk, object>;

/** What beating a monster wins, per challenge rating. */
export const monsterReward = { xp: 20, gold: 10 } as const;

/** What each point of the option's ability score above the base adds to its odds. */
const oddsPerPoint = 0.02;
const bestOdds = 0.95;

/** The chance that an option works. */
export const oddsFor = (risk: Risk, score: number = baseScore): number =>
  Math.min(bestOdds, risks[risk].odds + oddsPerPoint * (score - baseScore));
