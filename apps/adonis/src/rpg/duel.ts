// A duel: a fight between players to the death, a turn at a time. There is no
// fleeing, and the loser's character is gone for good.
import { and, eq, or } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { duels, fightRewards, players } from "../db/schema.ts";
import type { Game } from "../game.ts";
import { log } from "../log.ts";
import { mention, when } from "../protocol.ts";
import type { View } from "./adventure.ts";
import { addXp, character, type Member, ofMember, setHealth, tally } from "./character.ts";
import {
  castable,
  type Effect,
  effectLines,
  fade,
  type Fighter,
  type FightMove,
  makeMove,
} from "./battle.ts";
import { turnLimit } from "./rules.ts";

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
      ...effectLines(effects[userId]),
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
  move: FightMove,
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
  move: FightMove,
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
  // Escaping is fleeing.
  const spell = move === "cast" && me.spellbook.find(({ id }) => String(id) === value);
  if (spell && spell.spell.kind === "escape") return show(db, duel);
  const who = mention(member.userId);
  const done = makeMove(db, member, rng, { move, value, me: mine, foe: theirs, who });
  if (!done) return show(db, duel);

  // A turn ends what the other's spells had left for it.
  fade(theirs);
  setHealth(db, member, mine.hp);
  setHealth(db, other, theirs.hp);
  const told = done.lines.join("\n");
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
