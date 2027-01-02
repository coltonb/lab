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
export type Gear = Bonus & Boost & { slot: Slot; rarity: Rarity; level?: number };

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

export function rollGear(rng: Rng, challenge: number, slot: Slot = pick(rng, slots)): Gear {
  const rarity = rollRarity(rng, challenge);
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

export const msPerHealth = 30_000;

export const health = (fullAt: number, max: number, now: number): number =>
  Math.max(0, max - Math.ceil(Math.max(0, fullAt - now) / msPerHealth));

/** When health is full again, after it changes to `to`. */
export const fullAtFor = (to: number, max: number, now: number): number =>
  now + (max - Math.max(0, to)) * msPerHealth;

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
