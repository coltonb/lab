// A fight between players, a turn at a time. There is no fleeing.
import { and, eq } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { duels } from "../db/schema.ts";
import type { Game } from "../game.ts";
import { log } from "../log.ts";
import { mention, when } from "../protocol.ts";
import { busyWith } from "./activity.ts";
import { castable, type View } from "./adventure.ts";
import { character, type Member, setHealth, spendMana, take } from "./character.ts";
import { blow, type Effect, enchantment, fade, type Fighter } from "./combat.ts";
import { currentDuel, type Duel, expire, settle } from "./duel.ts";
import {
  canCast,
  type Consumable,
  consumableNames,
  consumables,
  idleLimit,
  spells,
} from "./rules.ts";

/** What can be done on your turn. */
export const duelMoves = ["attack", "item", "cast"] as const;
export type DuelMove = (typeof duelMoves)[number];

/** Why these two can't fight now, if they can't. */
export function cannotFight(db: Db, a: Member, b: Member, now: number): string | undefined {
  if (a.userId === b.userId) return "You can't fight yourself.";
  for (const member of [a, b]) {
    const who = mention(member.userId);
    const doing = busyWith(db, member, now);
    if (doing) return `${who} is busy ${doing}.`;
    if (character(db, member).health < 1) return `${who} is in no state to fight.`;
  }
  return undefined;
}

/** Starts a fight that both have agreed to. */
export function startDuel({ db, now, rng }: Game, a: Member, b: Member): View {
  // Makes whoever is new, whom the duel's row must point at.
  character(db, a);
  character(db, b);
  const first = rng() < 0.5 ? a : b;
  const duel: Duel = {
    guildId: a.guildId,
    challenger: a.userId,
    opponent: b.userId,
    turn: first.userId,
    step: now(),
    effects: {},
    story: "",
    updatedAt: now(),
  };
  db.insert(duels).values(duel).run();
  return show(db, duel);
}

function show(db: Db, duel: Duel): View {
  const { guildId, challenger, opponent, turn, effects, story } = duel;
  const side = (userId: string) => {
    const me = character(db, { guildId, userId });
    return [
      `${mention(userId)} ❤️ ${me.health}/${me.maxHealth} · 🔷 ${me.mana}/${me.maxMana}`,
      ...(effects[userId] ?? []).map(
        ({ kind, power, turns }) =>
          `✨ ${kind}: ${power}, ${turns} more turn${turns === 1 ? "" : "s"}`,
      ),
    ];
  };
  const me = character(db, { guildId, userId: turn });
  const deadline = when(duel.updatedAt + idleLimit);
  return {
    text: [
      `⚔️ ${mention(challenger)} vs ${mention(opponent)}, to the death`,
      ...(story ? ["", story] : []),
      "",
      ...side(challenger),
      ...side(opponent),
      "",
      `${mention(turn)}, your move. You die if you haven't made one ${deadline}.`,
    ].join("\n"),
    step: duel.step,
    buttons: [{ action: "attack", label: "Attack" }],
    bag: me.bag,
    // Escaping is fleeing.
    castable: castable(me).filter(({ kind }) => kind !== "escape"),
  };
}

/**
 * Plays a turn. Returns what to show, or why the button does nothing. It waits on
 * nothing, so a second click finds the turn already taken.
 */
export function duelTurn(
  { db, now, rng }: Game,
  member: Member,
  step: number,
  move: DuelMove,
  // The item or spell picked.
  value: string | undefined,
): { view: View } | { refused: string } {
  const ended = expire(db, member, now());
  if (ended) return { view: { text: ended, buttons: [] } };
  const duel = currentDuel(db, member, now());
  if (!duel || duel.step !== step) return { refused: "That isn't your fight, or it's over." };
  if (duel.turn !== member.userId) return { refused: "It isn't your turn." };
  // All or nothing, so that no potion is used up on a turn that isn't saved.
  const view = db.transaction(() => play(db, duel, member, move, value, now(), rng));
  return { view };
}

function play(
  db: Db,
  duel: Duel,
  member: Member,
  move: DuelMove,
  value: string | undefined,
  now: number,
  rng: Game["rng"],
): View {
  const { guildId, challenger, opponent } = duel;
  const other = { guildId, userId: member.userId === challenger ? opponent : challenger };
  const me = character(db, member);
  const them = character(db, other);
  const effects = (userId: string): Effect[] => duel.effects[userId] ?? [];
  const fighter = (who: Member, sheet: typeof me): Fighter => ({
    hp: sheet.health,
    maxHealth: sheet.maxHealth,
    attack: sheet.attack,
    defence: sheet.defence,
    effects: effects(who.userId),
  });
  const mine = fighter(member, me);
  const theirs = fighter(other, them);
  const who = mention(member.userId);
  const lines: string[] = [];

  if (move === "attack") {
    const { damage, pricked, leeched } = blow(rng, mine, theirs);
    lines.push(damage ? `🗡️ ${who} hits for ${damage}.` : `🗡️ ${who} misses.`);
    if (pricked) lines.push(`🌵 Thorns do ${pricked} back.`);
    if (leeched) lines.push(`🩸 ${who} leeches ${leeched} HP.`);
  } else if (move === "cast") {
    const known = me.spellbook.find(({ id }) => String(id) === value);
    if (!known || known.spell.kind === "escape") return show(db, duel);
    const { mana } = spells[known.spell.kind];
    if (me.mana < mana || !canCast(known, me.abilities.wisdom)) return show(db, duel);
    const done = enchantment(rng, known.spell, me.abilities.intelligence, mine, theirs);
    if (!done) return show(db, duel);
    spendMana(db, member, mana);
    const { id, rarity, spell, name } = known;
    log("cast", { ...member, spell: spell.kind, rarity, id });
    lines.push(`🪄 ${who} casts ${name}. ${done.told}`);
  } else {
    const item: Consumable | undefined = consumableNames.find((name) => name === value);
    if (!item) return show(db, duel);
    const { name, emoji, heal } = consumables[item];
    const healed = Math.min(heal, me.maxHealth - me.health);
    // Wasted at full health, so neither it nor the turn is used up.
    if (healed <= 0 || !take(db, member, item)) return show(db, duel);
    mine.hp += healed;
    log("item", { ...member, item, where: "fight", healed });
    lines.push(`${emoji} ${who} uses a ${name}: +${healed} HP.`);
  }

  // A turn ends what the other's spells had left for it.
  fade(theirs);
  setHealth(db, member, mine.hp);
  setHealth(db, other, theirs.hp);
  const told = lines.join("\n");
  // Thorns can kill on the attacker's own turn.
  const dead = mine.hp <= 0 ? member : theirs.hp <= 0 ? other : undefined;
  if (dead) {
    const ending = settle(db, duel, dead.userId, now, "killed");
    return { text: `${told}\n${ending}`, buttons: [] };
  }
  const next: Duel = {
    ...duel,
    turn: other.userId,
    step: duel.step + 1,
    effects: { [member.userId]: mine.effects ?? [], [other.userId]: theirs.effects ?? [] },
    story: told,
    updatedAt: now,
  };
  db.update(duels)
    .set(next)
    .where(and(eq(duels.guildId, guildId), eq(duels.challenger, challenger)))
    .run();
  return show(db, next);
}
