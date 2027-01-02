// A duel: a fight between players to the death, a turn at a time. There is no
// fleeing, and the loser's character is gone for good.
import { and, eq, or } from "drizzle-orm";

import type { Db } from "#/src/db/open.ts";
import { duels, fightRewards, players } from "#/src/db/schema.ts";
import type { Game } from "#/src/game.ts";
import { log } from "#/src/log.ts";
import { mention, when } from "#/src/protocol.ts";
import type { View } from "#/src/rpg/adventure.ts";
import {
  addXp,
  character,
  type Member,
  ofMember,
  setHealth,
  spendMana,
  take,
  tally,
} from "#/src/rpg/character.ts";
import { blow, castable, type Effect, enchantment, fade, type Fighter } from "#/src/rpg/combat.ts";
import {
  canCast,
  type Consumable,
  consumableNames,
  consumables,
  spellCost,
  turnLimit,
} from "#/src/rpg/rules.ts";

/** What can be done on your turn. */
export const duelMoves = ["attack", "item", "cast"] as const;
export type DuelMove = (typeof duelMoves)[number];

export type Duel = typeof duels.$inferSelect;

/** How often the same two can earn XP from each other. */
const rewardEvery = 60 * 60_000;

const between = ({ guildId, challenger }: Duel) =>
  and(eq(duels.guildId, guildId), eq(duels.challenger, challenger));

/**
 * Ends a duel, rewards the winner and deletes the loser. Says what came of it.
 * Call it in a transaction.
 */
export function settle(
  db: Db,
  duel: Duel,
  loserId: string,
  now: number,
  how: "killed" | "abandoned",
): string {
  const { guildId, challenger, opponent } = duel;
  const winnerId = loserId === challenger ? opponent : challenger;
  const winner = { guildId, userId: winnerId };
  const loser = { guildId, userId: loserId };
  const pair = [challenger, opponent].toSorted().join(":");
  const { level } = character(db, loser);
  const last = db
    .select()
    .from(fightRewards)
    .where(and(eq(fightRewards.guildId, guildId), eq(fightRewards.pair, pair)))
    .get();
  let reward = "No XP: these two fought too recently.";
  let xp = 0;
  if (!last || now - last.at >= rewardEvery) {
    xp = 25 * level;
    addXp(db, winner, xp);
    db.insert(fightRewards)
      .values({ guildId, pair, at: now })
      .onConflictDoUpdate({
        target: [fightRewards.guildId, fightRewards.pair],
        set: { at: now },
      })
      .run();
    reward = `+${xp} XP`;
  }
  tally(db, winner, "kills");
  db.delete(duels).where(between(duel)).run();
  // Everything else of theirs goes with the row, and a new one is made when
  // they next play.
  db.delete(players).where(ofMember(players, loser)).run();
  log("duel", { guildId, winner: winnerId, loser: loserId, level, xp, how });
  const { health } = character(db, winner);
  return [
    `💀 ${mention(loserId)} is dead, and their character is gone for good.`,
    `🏆 ${mention(winnerId)} wins with ${health} HP left. ${reward}`,
  ].join("\n");
}

/** The rows of the duels that a member is in. */
export const inDuel = ({ guildId, userId }: Member) =>
  and(eq(duels.guildId, guildId), or(eq(duels.challenger, userId), eq(duels.opponent, userId)));

const find = (db: Db, member: Member): Duel | undefined =>
  db.select().from(duels).where(inDuel(member)).get();

/**
 * Ends the member's duel if it was left too long, and says so. Whoever's turn it
 * was dies: otherwise walking away would be a way to flee.
 */
export function expire(db: Db, member: Member, now: number): string | undefined {
  const duel = find(db, member);
  if (!duel || now - duel.updatedAt < turnLimit) return undefined;
  return db.transaction(() => settle(db, duel, duel.turn, now, "abandoned"));
}

/** The member's duel, if one is under way. */
export function currentDuel(db: Db, member: Member, now: number): Duel | undefined {
  expire(db, member, now);
  return find(db, member);
}

/** Starts a duel that both have agreed to. */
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
    link: null,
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
  const deadline = when(duel.updatedAt + turnLimit);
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
  if (!duel || duel.step !== step) return { refused: "That isn't your duel, or it's over." };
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
    const mana = spellCost(known.spell, me.abilities.intelligence);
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
