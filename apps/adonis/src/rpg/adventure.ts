// An adventure is a run of encounters. What it wins is held until the player
// stops, and lost if they die.
import type { Db } from "../db/open.ts";
import { items, runs } from "../db/schema.ts";
import { log } from "../log.ts";
import {
  addGold,
  addXp,
  character,
  type Member,
  ofMember,
  packSize,
  setHealth,
  tally,
} from "./character.ts";
import {
  type Abilities,
  duel,
  type Gear,
  monsterReward,
  oddsFor,
  pick,
  rarityNames,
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
} from "./rules.ts";
import { itemText, monsters, monsterText, type Named, obstacles, obstacleText } from "./text.ts";

export type Loot = Gear & Named;
// A run saved before ability scores has options with no stat.
export type Option = { risk: Risk; stat?: Stat; label: string };
export type Encounter = { scene: string; options: Option[] };
type Run = typeof runs.$inferSelect;

export const actions = ["go", "stop", ...riskNames] as const;
export type Button = { action: (typeof actions)[number]; label: string };
/** What to show. A step is there while the run goes on, for its buttons. */
export type View = { text: string; step?: number; buttons: Button[] };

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
 * out of an obstacle.
 */
export function currentRun(db: Db, member: Member, now: number): Run | undefined {
  const run = db.select().from(runs).where(ofMember(runs, member)).get();
  if (!run || busy.has(busyKey(member)) || now - run.updatedAt < idleLimit) return run;
  if (run.encounter) {
    db.delete(runs).where(ofMember(runs, member)).run();
    ended(member, run, "abandoned");
  } else bank(db, member, run, now, "idle");
  return undefined;
}

/** Whether the member is out, when their equipment and points stay as they are. */
export const adventuring = (db: Db, member: Member, now: number): boolean =>
  // A run being started is not saved yet.
  busy.has(busyKey(member)) || currentRun(db, member, now) !== undefined;

export function view(db: Db, member: Member, run: Run, now: number): View {
  const { level, health, maxHealth } = character(db, member, now);
  const haul = `${run.xp} XP, ${run.gold} gold, ${run.loot.length} item${run.loot.length === 1 ? "" : "s"}`;
  const footer = `❤️ ${health}/${maxHealth} · depth ${run.depth} · haul: ${haul}`;
  if (run.encounter) {
    return {
      text: `${run.story}\n\n🚧 ${run.encounter.scene}\n\n${footer}`,
      step: run.step,
      buttons: run.encounter.options.map((option) => ({
        action: option.risk,
        label: `CR ${level + run.depth + risks[option.risk].cr} · ${titled(option)}`,
      })),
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
  const before = character(db, member, now);
  const rank = (item: Loot) => rarityNames.indexOf(item.rarity);
  const best = run.loot.toSorted((a, b) => rank(b) - rank(a));
  const room = Math.max(0, packSize - before.pack.length);
  db.transaction(() => {
    addXp(db, member, run.xp, now);
    addGold(db, member, run.gold, now);
    for (const item of best.slice(0, room)) {
      db.insert(items)
        .values({ ...item, ...member })
        .run();
    }
    db.delete(runs).where(ofMember(runs, member)).run();
  });
  ended(member, run, how);
  const { level } = character(db, member, now);
  const lines = [`🏕️ You head home with ${run.xp} XP and ${run.gold} gold.`];
  if (level > before.level) lines.push(`🎉 Level ${level}!`);
  for (const item of best.slice(0, room)) lines.push(describe(item));
  if (best.length > room) lines.push(`Your pack is full: ${best.length - room} left behind.`);
  return { text: lines.join("\n"), buttons: [] };
}

function die(db: Db, member: Member, run: Run, story: string, now: number): View {
  setHealth(db, member, 0, now);
  db.delete(runs).where(ofMember(runs, member)).run();
  tally(db, member, "deaths");
  ended(member, run, "died");
  return { text: `${story}\n\n💀 You died, and lose everything from this run.`, buttons: [] };
}

const found = (item: Loot): string => `💰 ${describe(item)}\n> ${item.description}`;

export async function findLoot(rng: Rng, challenge: number, slot?: Slot): Promise<Loot> {
  const gear = rollGear(rng, challenge, slot);
  return { ...gear, ...(await itemText(gear.slot, gear.rarity)) };
}

/** Writes the next encounter and, if it needs no choice, plays it out. */
async function encounter(db: Db, member: Member, run: Run, now: () => number, rng: Rng) {
  const challenge = character(db, member, now()).level + run.depth;
  // Never loot first, which would be free to whoever stops straight away.
  const kind = pick(
    rng,
    run.depth === 0
      ? (["monster", "obstacle"] as const)
      : (["treasure", "monster", "monster", "obstacle", "obstacle"] as const),
  );
  const next = { ...run, step: run.step + 1, encounter: null as Encounter | null };
  const began = now();
  const met = (more: Record<string, unknown> = {}) =>
    log("encounter", { ...member, kind, cr: challenge, ms: now() - began, ...more });
  if (kind === "treasure") {
    const loot = await findLoot(rng, challenge);
    met({ rarity: loot.rarity });
    Object.assign(next, { story: found(loot), loot: [...run.loot, loot], depth: run.depth + 1 });
    return save(db, member, next, now());
  }
  if (kind === "obstacle") {
    // A different stat for each, so that the choice is also one of strengths.
    const unused: Stat[] = [...stats];
    const draw = (): Stat => {
      const stat = pick(rng, unused);
      unused.splice(unused.indexOf(stat), 1);
      return stat;
    };
    const tied = { careful: draw(), daring: draw(), reckless: draw() };
    const text = await obstacleText(pick(rng, obstacles));
    const options = riskNames
      .map((risk) => ({ risk, stat: tied[risk], label: text[risk], order: rng() }))
      .toSorted((a, b) => a.order - b.order)
      .map(({ risk, stat, label }) => ({ risk, stat, label }));
    next.encounter = { scene: text.scene, options };
    next.story = `Something is in your way.`;
    met();
    return save(db, member, next, now());
  }
  const kindOfMonster = pick(rng, monsters);
  const monster = await monsterText(kindOfMonster);
  const player = character(db, member, now());
  const enemy = rollEnemy(rng, challenge);
  const fight = duel(rng, player, enemy);
  // The model's names seldom say what a thing is, so the game does.
  const story = [
    `⚔️ **Fight!** A ${kindOfMonster.toLowerCase()} attacks you.`,
    `**${monster.name}** (CR ${challenge})`,
    `> ${monster.description}`,
  ].join("\n");
  const won = fight.winner === 0;
  met({ monster: kindOfMonster, won, hpLost: player.health - fight.left[0] });
  if (!won) return die(db, member, run, `${story}\nYou lose the fight.`, now());
  setHealth(db, member, fight.left[0], now());
  const xp = monsterReward.xp * challenge;
  const gold = monsterReward.gold * challenge;
  return save(
    db,
    member,
    {
      ...next,
      story: `${story}\nYou win the fight, losing ${player.health - fight.left[0]} HP. +${xp} XP, +${gold} gold`,
      xp: run.xp + xp,
      gold: run.gold + gold,
      depth: run.depth + 1,
    },
    now(),
  );
}

function save(db: Db, member: Member, run: Run, now: number): View {
  const row = { ...run, updatedAt: now };
  db.insert(runs)
    .values(row)
    .onConflictDoUpdate({ target: [runs.guildId, runs.userId], set: row })
    .run();
  return view(db, member, row, now);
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

/** Starts a run, or shows the one under way. Undefined if a step is being written. */
export function start(db: Db, member: Member, now: () => number, rng: Rng) {
  return alone(member, async () => {
    const existing = currentRun(db, member, now());
    if (existing) return view(db, member, existing, now());
    const player = character(db, member, now());
    if (player.health < 1) return refusal("You're half dead. Rest until you have some health.");
    if (player.pack.length >= packSize) return refusal("Your pack is full. Drop something first.");
    const run: Run = {
      ...member,
      step: now(),
      depth: 0,
      xp: 0,
      gold: 0,
      loot: [],
      story: "",
      encounter: null,
      updatedAt: now(),
    };
    const first = await encounter(db, member, run, now, rng);
    // After, so that one the model couldn't write isn't counted.
    tally(db, member, "adventures");
    return first;
  });
}

const refusal = (text: string): View => ({ text, buttons: [] });

/** Plays a button. Undefined if it is out of date. */
export function act(
  db: Db,
  member: Member,
  step: number,
  action: Button["action"],
  now: () => number,
  rng: Rng,
) {
  const run = currentRun(db, member, now());
  if (!run || run.step !== step) return Promise.resolve(undefined);
  return alone(member, async () => {
    if (action === "stop" && !run.encounter) return bank(db, member, run, now(), "stopped");
    if (action === "go" && !run.encounter) return encounter(db, member, run, now, rng);
    const option = run.encounter?.options.find(({ risk }) => risk === action);
    if (!option) return view(db, member, run, now());
    return attempt(db, member, run, option, now, rng);
  });
}

async function attempt(
  db: Db,
  member: Member,
  run: Run,
  option: Option,
  now: () => number,
  rng: Rng,
): Promise<View> {
  const { risk } = option;
  const { xp, gold, loot, damage } = risks[risk];
  const odds = oddsOf(option, character(db, member, now()).abilities);
  const label = titled(option);
  const challenge = character(db, member, now()).level + run.depth;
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
    const left = character(db, member, now()).health - hurt;
    const story = `❌ ${label}\nIt goes badly: -${hurt} HP.`;
    chose({ damage: hurt });
    if (left <= 0) return die(db, member, run, story, now());
    setHealth(db, member, left, now());
    return save(db, member, { ...next, story }, now());
  }
  const item = rng() < loot ? await findLoot(rng, challenge) : undefined;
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
