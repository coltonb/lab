// A fight between two sides, whoever they are: blows, spells, and what a player
// can do on their turn. adventure.ts fights monsters with it, and duel.ts players.
import type { Db } from "../db/open.ts";
import { log } from "../log.ts";
import { character, type Member, spendMana, take } from "./character.ts";
import {
  type Abilities,
  backfireChance,
  type Bonus,
  canCast,
  consumableNames,
  consumables,
  effect,
  executeBelow,
  fightDamage,
  type Rarity,
  type Rng,
  roll,
  type Spell,
  spellCost,
  type SpellKind,
  spellPower,
  spells,
  strike,
} from "./rules.ts";

/** A spell still at work on whoever cast it. */
export type Effect = { kind: SpellKind; power: number; turns: number };
/** One side of a fight, as it changes. A monster casts nothing. */
export type Side = { hp: number; maxHealth: number; effects?: Effect[] };
export type Fighter = Side & Bonus;

const active = (side: Side, kind: SpellKind): number =>
  side.effects?.find((effect) => effect.kind === kind)?.power ?? 0;

/** One attack, with what the spells on both sides make of it. Changes both. */
export function blow(rng: Rng, attacker: Fighter, defender: Fighter) {
  let force = fightDamage * strike(rng, attacker, defender);
  if (force) force += active(attacker, "enchant");
  const blur = active(defender, "blur");
  if (blur && rng() < blur / 100) force = 0;
  // Something always gets through a hex and a ward.
  if (force) {
    const hexed = Math.round(force * (1 - active(defender, "hex") / 100));
    force = Math.max(1, hexed - active(defender, "ward"));
  }
  const damage = Math.min(defender.hp, force);
  defender.hp -= damage;
  // Only from the living, so that no blow can kill both.
  const pricked = damage && defender.hp > 0 ? Math.min(attacker.hp, active(defender, "thorns")) : 0;
  attacker.hp -= pricked;
  const room = attacker.maxHealth - attacker.hp;
  const leech = damage && attacker.hp > 0 ? Math.min(active(attacker, "leech"), room) : 0;
  const leeched = Math.max(0, leech);
  attacker.hp += leeched;
  return { damage, pricked, leeched };
}

type Caster = {
  spellbook: { id: number; name: string; rarity: Rarity; spell: Spell }[];
  mana: number;
  abilities: Abilities;
};

/** The spells they know that they can cast now. */
export function castable({ spellbook, mana, abilities }: Caster) {
  return spellbook
    .filter(
      (known) =>
        spellCost(known.spell, abilities.intelligence) <= mana && canCast(known, abilities.wisdom),
    )
    .map(({ id, name, spell }) => ({
      id,
      name,
      kind: spell.kind,
      does: effect(spell, abilities.intelligence),
      mana: spellCost(spell, abilities.intelligence),
    }));
}

const capital = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

/**
 * What a spell does: what to tell, whether the caster got away, and what it cost
 * them in health. Undefined if it would be wasted.
 */
export function enchantment(
  rng: Rng,
  spell: Spell,
  intelligence: number,
  caster: Side,
  target: Side,
): { told: string; away: boolean; burnt: number } | undefined {
  const { kind } = spell;
  const power = spellPower(spell, intelligence);
  const heal = (amount: number): number => {
    const healed = Math.max(0, Math.min(amount, caster.maxHealth - caster.hp));
    caster.hp += healed;
    return healed;
  };
  const hurt = (amount = power): number => {
    const damage = Math.min(target.hp, amount);
    target.hp -= damage;
    return damage;
  };
  let told: string;
  let away = false;
  let burnt = 0;
  if (kind === "bolt") told = `It hits for ${hurt()}.`;
  else if (kind === "drain") {
    const damage = hurt();
    told = `It drains ${damage}, healing ${heal(Math.ceil(damage / 2))}.`;
  } else if (kind === "mend") {
    const healed = heal(power);
    if (!healed) return undefined;
    told = `+${healed} HP.`;
  } else if (kind === "surge") {
    if (rng() < backfireChance) {
      // Of the base power, so that Intelligence never makes it worse.
      burnt = Math.min(caster.hp, Math.ceil(spell.power / 4));
      caster.hp -= burnt;
      told = `It backfires! -${burnt} HP.`;
    } else told = `It surges for ${hurt(roll(rng, 0, power))}.`;
  } else if (kind === "execute") {
    const badly = target.hp <= target.maxHealth * executeBelow;
    told = `It hits for ${hurt(badly ? power : Math.round(power / 3))}.`;
  } else if (kind === "escape") {
    away = true;
    told = "You vanish.";
  } else {
    const others = (caster.effects ?? []).filter((effect) => effect.kind !== kind);
    // One more than it lasts, as the turn it is cast on ends with it counted down.
    caster.effects = [...others, { kind, power, turns: spells[kind].turns + 1 }];
    told = `${capital(effect(spell, intelligence))}.`;
  }
  return { told, away, burnt };
}

/** The spells still at work, as a fight shows them. */
export const effectLines = (effects: Effect[] = []): string[] =>
  effects.map(
    ({ kind, power, turns }) => `✨ ${kind}: ${power}, ${turns} more turn${turns === 1 ? "" : "s"}`,
  );

/** Counts every spell's time down by a turn. */
export function fade(side: Side): void {
  side.effects = (side.effects ?? [])
    .map((effect) => ({ ...effect, turns: effect.turns - 1 }))
    .filter(({ turns }) => turns > 0);
}

/** What every fight offers on your turn. */
export const fightMoves = ["attack", "item", "cast"] as const;
export type FightMove = (typeof fightMoves)[number];

export type Moved = {
  lines: string[];
  /** Whether they got away. */
  away: boolean;
  /** Health the move cost them. */
  burnt: number;
};

type Turn = {
  move: FightMove;
  /** The item or spell picked. */
  value: string | undefined;
  /** Both sides, which the move changes. */
  me: Fighter;
  foe: Fighter;
  /** Who to name, where more than one player reads it. Left out to say "You". */
  who?: string;
  /** The monster's, to log. */
  cr?: number;
};

/** Makes a move. Undefined if it would be wasted, when nothing is used up. */
export function makeMove(
  db: Db,
  member: Member,
  rng: Rng,
  { move, value, me, foe, who, cr }: Turn,
): Moved | undefined {
  const does = (verb: string, verbs: string) => (who ? `${who} ${verbs}` : `You ${verb}`);
  const moved = (lines: string[], away = false, burnt = 0) => ({ lines, away, burnt });

  if (move === "attack") {
    const { damage, pricked, leeched } = blow(rng, me, foe);
    const lines = [
      damage ? `🗡️ ${does("hit", "hits")} for ${damage}.` : `🗡️ ${does("miss", "misses")}.`,
    ];
    if (pricked) lines.push(`🌵 Thorns do ${pricked} back.`);
    if (leeched) lines.push(`🩸 ${does("leech", "leeches")} ${leeched} HP.`);
    return moved(lines);
  }

  if (move === "cast") {
    const { spellbook, mana, abilities } = character(db, member);
    const known = spellbook.find(({ id }) => String(id) === value);
    if (!known) return undefined;
    const { id, name, rarity, spell } = known;
    const cost = spellCost(spell, abilities.intelligence);
    if (mana < cost || !canCast(known, abilities.wisdom)) return undefined;
    const done = enchantment(rng, spell, abilities.intelligence, me, foe);
    if (!done) return undefined;
    spendMana(db, member, cost);
    const power = spellPower(spell, abilities.intelligence);
    log("cast", { ...member, spell: spell.kind, rarity, id, power, cr });
    const line = `🪄 ${does("cast", "casts")} ${name}. ${done.told}`;
    return moved([line], done.away, done.burnt);
  }

  const item = consumableNames.find((name) => name === value);
  if (!item) return undefined;
  const { name, emoji, heal } = consumables[item];
  const healed = Math.min(heal, me.maxHealth - me.hp);
  // Wasted at full health.
  if (healed <= 0 || !take(db, member, item)) return undefined;
  me.hp += healed;
  log("item", { ...member, item, where: "fight", healed });
  return moved([`${emoji} ${does("use", "uses")} a ${name}: +${healed} HP.`]);
}
