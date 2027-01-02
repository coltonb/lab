// An adventure is a run of encounters. What it wins is held until the player
// stops, and lost if they die.
import type { Db } from "../db/open.ts";
import { items, players, runs } from "../db/schema.ts";
import type { Game } from "../game.ts";
import { log } from "../log.ts";
import type { Models } from "../models.ts";
import { when } from "../protocol.ts";
import {
  addGold,
  addXp,
  character,
  give,
  type Member,
  ofMember,
  packSize,
  setHealth,
  take,
  tally,
} from "./character.ts";
import {
  type Abilities,
  type Bonus,
  type Consumable,
  consumables,
  fleeOdds,
  type Gear,
  monsterFightDamage,
  monsterReward,
  oddsFor,
  pick,
  potionChance,
  rarityNames,
  restEvery,
  type Risk,
  riskNames,
  risks,
  type Rng,
  roll,
  rollEnemy,
  rollGear,
  type Slot,
  type Stat,
  statName,
  statShort,
  stats,
  strike,
} from "./rules.ts";
import { itemText, monsterText, type Named, obstacleText, places } from "./text.ts";

export type Loot = Gear & Named;
// A run saved before ability scores has options with no stat.
export type Option = { risk: Risk; stat?: Stat; label: string };
export type Encounter = { scene: string; options: Option[] };
/** A monster being fought. */
export type Battle = {
  monster: string;
  name: string;
  description: string;
  cr: number;
  attack: number;
  defence: number;
  health: number;
  maxHealth: number;
  /** The player's health, and how much of it the monster has taken. */
  hp: number;
  taken: number;
  turns: number;
};
type Run = typeof runs.$inferSelect;

/** What can be done in a fight. */
export const moves = ["attack", "item", "flee", "auto"] as const;
export type Move = (typeof moves)[number];

export const actions = ["go", "stop", ...riskNames, ...moves] as const;
export type Button = { action: (typeof actions)[number]; label: string };
/** What to show. A step is there while the run goes on, for its buttons. */
export type View = {
  text: string;
  step?: number;
  buttons: Button[];
  /** What can be used, in a fight. */
  bag?: { kind: Consumable; count: number }[];
};

/** How long a run waits for its player. */
export const idleLimit = 10 * 60_000;

// Players with a step being written, which takes the model a while.
const busy = new Set<string>();
const busyKey = ({ guildId, userId }: Member) => `${guildId}/${userId}`;

export const boost = ({ stat, statBonus }: Gear): string =>
  stat ? `, +${statBonus} ${statName(stat)}` : "";

export const describe = (item: Gear & { name: string }): string =>
  `**${item.name}** (${item.rarity} ${item.slot}, +${item.attack} atk +${item.defence} def${boost(item)})`;

const oddsOf = ({ risk, stat }: Option, scores: Abilities): number =>
  oddsFor(risk, stat && scores[stat]);

const titled = ({ stat, label }: Option): string =>
  stat ? `${statShort(stat)} · ${label}` : label;

/**
 * The member's run, if one is under way. A run left too long is over: banked if
 * it was between encounters, and lost if it faced one, so that waiting is no way
 * out of an obstacle. One left in a fight is a death, as of when the time ran
 * out: otherwise waiting would save a losing player's life.
 */
export function currentRun(db: Db, member: Member, now: number): Run | undefined {
  const run = db.select().from(runs).where(ofMember(runs, member)).get();
  if (!run || busy.has(busyKey(member)) || now - run.updatedAt < idleLimit) return run;
  if (run.battle) {
    setHealth(db, member, 0);
    db.delete(runs).where(ofMember(runs, member)).run();
    tally(db, member, "deaths");
    fought(member, run.battle, "abandoned");
    ended(member, run, "abandoned");
  } else if (run.encounter) {
    db.delete(runs).where(ofMember(runs, member)).run();
    ended(member, run, "abandoned");
  } else bank(db, member, run, now, "idle");
  return undefined;
}

/** Whether the member is out, when their equipment and points stay as they are. */
export const adventuring = (db: Db, member: Member, now: number): boolean =>
  // A run being started is not saved yet.
  busy.has(busyKey(member)) || currentRun(db, member, now) !== undefined;

export function view(db: Db, member: Member, run: Run): View {
  const { level, health, maxHealth, bag, abilities } = character(db, member);
  const haul = `${run.xp} XP, ${run.gold} gold, ${run.loot.length} item${run.loot.length === 1 ? "" : "s"}`;
  const footer = `❤️ ${health}/${maxHealth} · depth ${run.depth} · haul: ${haul}`;
  const { battle } = run;
  if (battle) {
    const buttons: Button[] = [
      { action: "attack", label: "Attack" },
      { action: "flee", label: "DEX · Flee" },
    ];
    if (battle.turns === 0) buttons.push({ action: "auto", label: "Auto battle" });
    const deadline = when(run.updatedAt + idleLimit);
    return {
      text: [
        intro(battle),
        ...(run.story ? ["", run.story] : []),
        "",
        `👹 ${battle.monster}: ❤️ ${battle.health}/${battle.maxHealth}`,
        `🧍 You: ${footer}`,
        `Your move. The monster wins if you haven't made one ${deadline}.`,
      ].join("\n"),
      step: run.step,
      buttons,
      bag,
    };
  }
  if (run.encounter) {
    // In the text, as a button cuts a long label off.
    const choices = run.encounter.options.map((option, index) => {
      const letter = String.fromCodePoint(65 + index);
      const stat = option.stat ? statShort(option.stat) : undefined;
      const cr = `CR ${level + run.depth + risks[option.risk].cr}`;
      const odds = `${Math.round(oddsOf(option, abilities) * 100)}%`;
      return {
        line: `**${letter}.** ${option.label}\n-# ${[stat, cr, odds].filter(Boolean).join(" · ")}`,
        button: { action: option.risk, label: [letter, stat].filter(Boolean).join(" · ") },
      };
    });
    const lines = choices.map(({ line }) => line).join("\n");
    return {
      text: `${run.story}\n\n🚧 ${run.encounter.scene}\n\n${lines}\n\n${footer}`,
      step: run.step,
      buttons: choices.map(({ button }) => button),
    };
  }
  return {
    text: `${run.story}\n\n${footer}`,
    step: run.step,
    buttons: [
      { action: "go", label: "Keep going" },
      { action: "stop", label: "Stop and keep the haul" },
    ],
  };
}

/** How a run ended, and what it held. Only "stopped" and "idle" keep it. */
const ended = (member: Member, { depth, xp, gold, loot }: Run, how: string) =>
  log("run_end", { ...member, how, depth, xp, gold, items: loot.length });

/** Ends a run, keeping the best of what fits. */
function bank(db: Db, member: Member, run: Run, now: number, how: "stopped" | "idle"): View {
  const before = character(db, member);
  const rank = (item: Loot) => rarityNames.indexOf(item.rarity);
  const best = run.loot.toSorted((a, b) => rank(b) - rank(a));
  const room = Math.max(0, packSize - before.pack.length);
  db.transaction(() => {
    addXp(db, member, run.xp);
    addGold(db, member, run.gold);
    for (const item of best.slice(0, room)) {
      db.insert(items)
        .values({ ...item, ...member })
        .run();
    }
    db.delete(runs).where(ofMember(runs, member)).run();
  });
  ended(member, run, how);
  const { level } = character(db, member);
  const lines = [`🏕️ You head home with ${run.xp} XP and ${run.gold} gold.`];
  if (level > before.level) lines.push(`🎉 Level ${level}!`);
  for (const item of best.slice(0, room)) lines.push(describe(item));
  if (best.length > room) lines.push(`Your pack is full: ${best.length - room} left behind.`);
  return { text: lines.join("\n"), buttons: [] };
}

function die(db: Db, member: Member, run: Run, story: string): View {
  setHealth(db, member, 0);
  db.delete(runs).where(ofMember(runs, member)).run();
  tally(db, member, "deaths");
  ended(member, run, "died");
  return { text: `${story}\n\n💀 You died, and lose everything from this run.`, buttons: [] };
}

const found = (item: Loot): string => `💰 ${describe(item)}\n> ${item.description}`;

export async function findLoot(
  complete: Models["complete"],
  rng: Rng,
  challenge: number,
  slot?: Slot,
): Promise<Loot> {
  const gear = rollGear(rng, challenge, slot);
  return { ...gear, ...(await itemText(complete, gear.slot, gear.rarity)) };
}

export const writeMonster = (complete: Models["complete"], rng: Rng) =>
  monsterText(complete, pick(rng, places));

export async function writeObstacle(complete: Models["complete"], rng: Rng) {
  // A different stat for each, so that the choice is also one of strengths.
  const unused: Stat[] = [...stats];
  const draw = (): Stat => {
    const stat = pick(rng, unused);
    unused.splice(unused.indexOf(stat), 1);
    return stat;
  };
  const tied = { careful: draw(), daring: draw(), reckless: draw() };
  return { tied, text: await obstacleText(complete, pick(rng, places), tied) };
}

/** Writes the next encounter and, if it needs no choice, plays it out. */
async function encounter({ db, now, rng, models, ahead }: Game, member: Member, run: Run) {
  const challenge = character(db, member).level + run.depth;
  // Never loot first, which would be free to whoever stops straight away.
  const kind = pick(
    rng,
    run.depth === 0
      ? (["monster", "obstacle"] as const)
      : (["treasure", "monster", "monster", "obstacle", "obstacle"] as const),
  );
  const next = {
    ...run,
    step: run.step + 1,
    encounter: null as Encounter | null,
    battle: null as Battle | null,
  };
  const began = now();
  const met = (more: Record<string, unknown> = {}) =>
    log("encounter", { ...member, kind, cr: challenge, ms: now() - began, ...more });
  if (kind === "treasure") {
    const loot = await (ahead?.loot(challenge) ?? findLoot(models.complete, rng, challenge));
    met({ rarity: loot.rarity });
    Object.assign(next, { story: found(loot), loot: [...run.loot, loot], depth: run.depth + 1 });
    return save(db, member, next, now());
  }
  if (kind === "obstacle") {
    const { tied, text } = await (ahead?.obstacle() ?? writeObstacle(models.complete, rng));
    const options = riskNames
      .map((risk) => ({ risk, stat: tied[risk], label: text[risk], order: rng() }))
      .toSorted((a, b) => a.order - b.order)
      .map(({ risk, stat, label }) => ({ risk, stat, label }));
    next.encounter = { scene: text.scene, options };
    next.story = `Something is in your way.`;
    met();
    return save(db, member, next, now());
  }
  const written = await (ahead?.monster() ?? writeMonster(models.complete, rng));
  const { kind: monsterKind, ...monster } = written;
  const player = character(db, member);
  const enemy = rollEnemy(rng, challenge);
  const battle: Battle = {
    monster: sentence(monsterKind),
    ...monster,
    cr: challenge,
    attack: enemy.attack,
    defence: enemy.defence,
    health: enemy.health,
    maxHealth: enemy.health,
    hp: player.health,
    taken: 0,
    turns: 0,
  };
  met({ monster: monsterKind });
  next.story = "";
  // Half the time the monster gets in first.
  if (rng() >= 0.5) {
    next.story = monsterStrikes(rng, battle, player);
    setHealth(db, member, battle.hp);
    if (battle.hp <= 0) {
      fought(member, battle, "died");
      const story = `${intro(battle)}\n\n${next.story}\nYou lose the fight.`;
      return die(db, member, run, story);
    }
  }
  return save(db, member, { ...next, battle }, now());
}

const sentence = (words: string): string => words.charAt(0) + words.slice(1).toLowerCase();

// The model's names seldom say what a thing is, so the game does.
const intro = ({ monster, name, description, cr }: Battle): string =>
  [
    `⚔️ **Fight!** ${/^[aeiou]/i.test(monster) ? "An" : "A"} ${monster.toLowerCase()} attacks you.`,
    `**${name}** (CR ${cr})`,
    `> ${description}`,
  ].join("\n");

/** How a fight went. */
function fought(member: Member, battle: Battle, outcome: string, mode = "manual") {
  const { monster, cr, turns, taken, hp } = battle;
  log("battle", { ...member, outcome, mode, monster, cr, turns, hpLost: taken, hp });
}

function monsterStrikes(rng: Rng, battle: Battle, player: Bonus): string {
  const damage = Math.min(battle.hp, monsterFightDamage * strike(rng, battle, player));
  battle.hp -= damage;
  battle.taken += damage;
  return damage ? `👹 It hits you for ${damage}.` : "👹 It misses.";
}

/**
 * Plays a turn of a fight. Undefined if the button is out of date. It waits on
 * nothing, so a second click finds the turn already taken.
 */
export function turn(
  db: Db,
  member: Member,
  step: number,
  move: Move,
  item: Consumable | undefined,
  now: number,
  rng: Rng,
): View | undefined {
  const run = currentRun(db, member, now);
  if (!run?.battle || run.step !== step) return undefined;
  const battle = { ...run.battle };
  // All or nothing, so that no potion is used up on a turn that isn't saved.
  return db.transaction(() => play(db, member, run, battle, move, item, now, rng));
}

function play(
  db: Db,
  member: Member,
  run: Run,
  battle: Battle,
  move: Move,
  item: Consumable | undefined,
  now: number,
  rng: Rng,
): View {
  const player = character(db, member);
  const next = { ...run, step: run.step + 1, battle: null as Battle | null };
  const mode = move === "auto" ? "auto" : "manual";
  let lines: string[] = [];
  const attack = () => {
    const damage = Math.min(battle.health, monsterFightDamage * strike(rng, player, battle));
    battle.health -= damage;
    lines.push(damage ? `🗡️ You hit for ${damage}.` : "🗡️ You miss.");
    // Dead monsters don't hit back.
    if (battle.health > 0) lines.push(monsterStrikes(rng, battle, player));
    battle.turns++;
  };

  if (move === "attack") attack();
  else if (move === "auto") {
    // Only before the first turn, which is when the button shows.
    if (battle.turns > 0) return view(db, member, run);
    while (battle.hp > 0 && battle.health > 0) attack();
    if (lines.length > 6) lines = ["…", ...lines.slice(-6)];
    lines.unshift(`🤖 Auto battle, ${battle.turns} turn${battle.turns === 1 ? "" : "s"}.`);
  } else if (move === "flee") {
    const { dexterity } = player.abilities;
    const odds = fleeOdds(dexterity, battle.cr);
    const success = rng() < odds;
    log("flee", { ...member, success, odds, dexterity, cr: battle.cr });
    battle.turns++;
    if (success) {
      fought(member, battle, "fled");
      const story = `${intro(battle)}\n\n🏃 You get away. No XP or gold for this one, and your haul is safe.`;
      return save(db, member, { ...next, story }, now);
    }
    lines.push("🏃 You can't get away!", monsterStrikes(rng, battle, player));
  } else {
    if (!item) return view(db, member, run);
    const { name, emoji, heal } = consumables[item];
    const healed = Math.min(heal, player.maxHealth - battle.hp);
    // Wasted at full health, so neither it nor the turn is used up.
    if (healed <= 0 || !take(db, member, item)) return view(db, member, run);
    battle.hp += healed;
    battle.turns++;
    log("item", { ...member, item, where: "fight", healed });
    lines.push(`${emoji} You use a ${name}: +${healed} HP.`, monsterStrikes(rng, battle, player));
  }

  setHealth(db, member, battle.hp);
  const told = lines.join("\n");
  if (battle.hp <= 0) {
    fought(member, battle, "died", mode);
    return die(db, member, run, `${intro(battle)}\n\n${told}\nYou lose the fight.`);
  }
  if (battle.health > 0) return save(db, member, { ...next, battle, story: told }, now);

  fought(member, battle, "won", mode);
  const xp = monsterReward.xp * battle.cr;
  const gold = monsterReward.gold * battle.cr;
  const story = [
    intro(battle),
    "",
    told,
    `🏆 You win the fight, losing ${battle.taken} HP. +${xp} XP, +${gold} gold`,
  ];
  if (rng() < potionChance) {
    // Yours at once, unlike the haul, so that it can be used on this run.
    give(db, member, "potion");
    log("drop", { ...member, item: "potion" });
    const { name, emoji } = consumables.potion;
    story.push(`${emoji} It dropped a ${name}, which is yours to keep.`);
  }
  const won = { xp: run.xp + xp, gold: run.gold + gold, depth: run.depth + 1 };
  return save(db, member, { ...next, ...won, story: story.join("\n") }, now);
}

/** Uses an item outside a fight, where it costs no turn. Does nothing if wasted. */
export function drink(db: Db, member: Member, item: Consumable, now: number): void {
  // First, as it ends a run left too long.
  currentRun(db, member, now);
  const me = character(db, member);
  const healed = Math.min(consumables[item].heal, me.maxHealth - me.health);
  if (me.fighting || healed <= 0 || !take(db, member, item)) return;
  setHealth(db, member, me.health + healed);
  log("item", { ...member, item, where: "inventory", healed });
}

/** Whether resting would heal them now. */
export const canRest = (
  { health, maxHealth, restedAt }: ReturnType<typeof character>,
  now: number,
): boolean => health < maxHealth && now >= restedAt + restEvery;

/** Heals to full, if they can rest, and says what came of it. */
export function rest(db: Db, member: Member, now: number): string {
  if (adventuring(db, member, now)) return "No resting while you're adventuring.";
  const me = character(db, member);
  if (me.health >= me.maxHealth) return "You're already in full health.";
  if (!canRest(me, now)) return `You can rest again ${when(me.restedAt + restEvery)}.`;
  db.transaction(() => {
    setHealth(db, member, me.maxHealth);
    db.update(players).set({ restedAt: now }).where(ofMember(players, member)).run();
  });
  log("rest", { ...member, healed: me.maxHealth - me.health });
  return `🛌 You rest, and are back to ${me.maxHealth}/${me.maxHealth} HP.`;
}

function save(db: Db, member: Member, run: Run, now: number): View {
  const row = { ...run, updatedAt: now };
  db.insert(runs)
    .values(row)
    .onConflictDoUpdate({ target: [runs.guildId, runs.userId], set: row })
    .run();
  return view(db, member, row);
}

/** Holds off the member's other clicks until this one is done. */
async function alone(member: Member, play: () => Promise<View>): Promise<View | undefined> {
  const key = busyKey(member);
  if (busy.has(key)) return undefined;
  busy.add(key);
  try {
    return await play();
  } finally {
    busy.delete(key);
  }
}

/** Gets on with writing what the member's run may want next. */
function prepare({ db, now, ahead }: Game, member: Member) {
  if (!ahead) return;
  const run = currentRun(db, member, now());
  const challenge = character(db, member).level + (run?.depth ?? 0);
  ahead.refill(challenge, Boolean(run?.encounter));
}

/** Starts a run, or shows the one under way. Undefined if a step is being written. */
export async function start(game: Game, member: Member) {
  const { db, now } = game;
  const shown = await alone(member, async () => {
    const existing = currentRun(db, member, now());
    if (existing) return view(db, member, existing);
    const player = character(db, member);
    if (player.health < 1)
      return refusal(`You're half dead. You can rest again ${when(player.restedAt + restEvery)}.`);
    if (player.pack.length >= packSize)
      return refusal("Your pack is full. Sell or drop something first.");
    const run: Run = {
      ...member,
      step: now(),
      depth: 0,
      xp: 0,
      gold: 0,
      loot: [],
      story: "",
      encounter: null,
      battle: null,
      updatedAt: now(),
    };
    const first = await encounter(game, member, run);
    // After, so that one the model couldn't write isn't counted.
    tally(db, member, "adventures");
    return first;
  });
  prepare(game, member);
  return shown;
}

const refusal = (text: string): View => ({ text, buttons: [] });

/** Plays a button. Undefined if it is out of date. */
export async function act(game: Game, member: Member, step: number, action: Button["action"]) {
  const { db, now } = game;
  const run = currentRun(db, member, now());
  if (!run || run.step !== step) return undefined;
  const shown = await alone(member, async () => {
    // A fight's moves are turn()'s.
    if (run.battle) return view(db, member, run);
    if (action === "stop" && !run.encounter) return bank(db, member, run, now(), "stopped");
    if (action === "go" && !run.encounter) return encounter(game, member, run);
    const option = run.encounter?.options.find(({ risk }) => risk === action);
    if (!option) return view(db, member, run);
    return attempt(game, member, run, option);
  });
  prepare(game, member);
  return shown;
}

async function attempt(
  { db, now, rng, models, ahead }: Game,
  member: Member,
  run: Run,
  option: Option,
): Promise<View> {
  const { risk } = option;
  const { xp, gold, loot, damage } = risks[risk];
  const odds = oddsOf(option, character(db, member).abilities);
  const label = titled(option);
  const challenge = character(db, member).level + run.depth;
  const next = { ...run, step: run.step + 1, encounter: null };
  const success = rng() < odds;
  const chose = (more: Record<string, unknown>) =>
    log("choice", { ...member, risk, stat: option.stat, odds, cr: challenge, success, ...more });
  if (!success) {
    const hurt = roll(
      rng,
      Math.floor(damage(challenge) * 0.75),
      Math.ceil(damage(challenge) * 1.25),
    );
    const left = character(db, member).health - hurt;
    const story = `❌ ${label}\nIt goes badly: -${hurt} HP.`;
    chose({ damage: hurt });
    if (left <= 0) return die(db, member, run, story);
    setHealth(db, member, left);
    return save(db, member, { ...next, story }, now());
  }
  const item =
    rng() < loot
      ? await (ahead?.loot(challenge) ?? findLoot(models.complete, rng, challenge))
      : undefined;
  const won = { xp: xp * challenge, gold: gold * challenge };
  chose({ ...won, rarity: item?.rarity });
  const story = [
    `✅ ${label}\nIt works! +${won.xp} XP, +${won.gold} gold`,
    ...(item ? [found(item)] : []),
  ].join("\n");
  const haul = item ? [...run.loot, item] : run.loot;
  return save(
    db,
    member,
    {
      ...next,
      story,
      xp: run.xp + won.xp,
      gold: run.gold + won.gold,
      loot: haul,
      depth: run.depth + 1,
    },
    now(),
  );
}
