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

// From most to least common, with the bounds of the bonus each gives.
export const rarityNames = ["common", "uncommon", "rare", "epic", "legendary"] as const;
export type Rarity = (typeof rarityNames)[number];

export const rarities = {
  common: { weight: 60, low: 1, high: 3 },
  uncommon: { weight: 25, low: 3, high: 6 },
  rare: { weight: 10, low: 6, high: 10 },
  epic: { weight: 4, low: 10, high: 15 },
  legendary: { weight: 1, low: 15, high: 22 },
} as const satisfies Record<Rarity, { weight: number; low: number; high: number }>;

export type Bonus = { attack: number; defence: number };
export type Gear = Bonus & { slot: Slot; rarity: Rarity };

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

export function rollGear(rng: Rng, challenge: number): Gear {
  const slot = pick(rng, slots);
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
  return { slot, rarity, attack, defence: bonus - attack };
}

/** Level n takes 50 n (n - 1) XP in all. */
export const levelFor = (xp: number): number => Math.floor((1 + Math.sqrt(1 + (4 * xp) / 50)) / 2);
export const xpFor = (level: number): number => 50 * level * (level - 1);

export const maxHealth = (level: number): number => 100 + 5 * (level - 1);

export const msPerHealth = 30_000;

export const health = (fullAt: number, max: number, now: number): number =>
  Math.max(0, max - Math.ceil(Math.max(0, fullAt - now) / msPerHealth));

/** When health is full again, after it changes to `to`. */
export const fullAtFor = (to: number, max: number, now: number): number =>
  now + (max - Math.max(0, to)) * msPerHealth;

export function power(level: number, equipped: readonly Bonus[]): Bonus {
  return {
    attack: equipped.reduce((total, item) => total + item.attack, 10 + level),
    defence: equipped.reduce((total, item) => total + item.defence, level),
  };
}

export type Fighter = Bonus & { health: number };

export function rollEnemy(rng: Rng, challenge: number): Fighter {
  const base = 18 + 8 * challenge;
  return {
    health: roll(rng, Math.floor(base * 0.8), Math.ceil(base * 1.2)),
    attack: 5 + 2 * challenge,
    defence: challenge - 1,
  };
}

/** Takes turns until one is dead. Returns the winner and what each has left. */
export function duel(rng: Rng, first: Fighter, second: Fighter) {
  const fighters = [first, second] as const;
  const left: [number, number] = [first.health, second.health];
  const hits: { by: 0 | 1; damage: number }[] = [];
  let by: 0 | 1 = rng() < 0.5 ? 0 : 1;
  while (left[0] > 0 && left[1] > 0) {
    const other = by === 0 ? 1 : 0;
    const { attack } = fighters[by];
    if (rng() < attack / (attack + fighters[other].defence + 1)) {
      const damage = Math.min(left[other], roll(rng, 1, 2 + Math.floor(attack / 2)));
      left[other] -= damage;
      hits.push({ by, damage });
    }
    by = other;
  }
  const winner: 0 | 1 = left[0] > 0 ? 0 : 1;
  return { winner, left, hits };
}

// An obstacle's three options. Reward is XP per challenge rating, and the
// chance of loot; damage is what failing costs.
export const riskNames = ["careful", "daring", "reckless"] as const;
export type Risk = (typeof riskNames)[number];

export const risks = {
  careful: { odds: 0.85, xp: 10, loot: 0, damage: (challenge: number) => 8 + 2 * challenge },
  daring: { odds: 0.6, xp: 20, loot: 0.35, damage: (challenge: number) => 18 + 3 * challenge },
  reckless: { odds: 0.35, xp: 35, loot: 1, damage: (challenge: number) => 35 + 5 * challenge },
} as const satisfies Record<Risk, object>;
