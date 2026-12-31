// An adventure is a run of encounters. What it wins is held until the player
// stops, and lost if they die.
import type { Db } from "../db/open.ts";
import { items, runs } from "../db/schema.ts";
import { addXp, character, type Member, ofMember, packSize, setHealth } from "./character.ts";
import {
  duel,
  type Gear,
  pick,
  rarityNames,
  type Risk,
  riskNames,
  risks,
  type Rng,
  roll,
  rollEnemy,
  rollGear,
} from "./rules.ts";
import { itemText, monsters, monsterText, type Named, obstacles, obstacleText } from "./text.ts";

export type Loot = Gear & Named;
export type Encounter = { scene: string; options: { risk: Risk; label: string }[] };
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

export const describe = (item: Gear & { name: string }): string =>
  `**${item.name}** (${item.rarity} ${item.slot}, +${item.attack} atk +${item.defence} def)`;

/**
 * The member's run, if one is under way. A run left too long is over: banked if
 * it was between encounters, and lost if it faced one, so that waiting is no way
 * out of an obstacle.
 */
export function currentRun(db: Db, member: Member, now: number): Run | undefined {
  const run = db.select().from(runs).where(ofMember(runs, member)).get();
  if (!run || busy.has(busyKey(member)) || now - run.updatedAt < idleLimit) return run;
  if (run.encounter) db.delete(runs).where(ofMember(runs, member)).run();
  else bank(db, member, run, now);
  return undefined;
}

export function view(db: Db, member: Member, run: Run, now: number): View {
  const { health, maxHealth } = character(db, member, now);
  const haul = `${run.xp} XP, ${run.loot.length} item${run.loot.length === 1 ? "" : "s"}`;
  const footer = `❤️ ${health}/${maxHealth} · depth ${run.depth} · haul: ${haul}`;
  if (run.encounter) {
    return {
      text: `${run.story}\n\n🚧 ${run.encounter.scene}\n\n${footer}`,
      step: run.step,
      buttons: run.encounter.options.map(({ risk, label }) => ({
        action: risk,
        label: `${Math.round(risks[risk].odds * 100)}% · ${label}`,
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

/** Ends a run, keeping the best of what fits. */
function bank(db: Db, member: Member, run: Run, now: number): View {
  const before = character(db, member, now);
  const rank = (item: Loot) => rarityNames.indexOf(item.rarity);
  const best = run.loot.toSorted((a, b) => rank(b) - rank(a));
  const room = Math.max(0, packSize - before.pack.length);
  db.transaction(() => {
    addXp(db, member, run.xp, now);
    for (const item of best.slice(0, room)) {
      db.insert(items)
        .values({ ...item, ...member })
        .run();
    }
    db.delete(runs).where(ofMember(runs, member)).run();
  });
  const { level } = character(db, member, now);
  const lines = [`🏕️ You head home with ${run.xp} XP.`];
  if (level > before.level) lines.push(`🎉 Level ${level}!`);
  for (const item of best.slice(0, room)) lines.push(describe(item));
  if (best.length > room) lines.push(`Your pack is full: ${best.length - room} left behind.`);
  return { text: lines.join("\n"), buttons: [] };
}

function die(db: Db, member: Member, story: string, now: number): View {
  setHealth(db, member, 0, now);
  db.delete(runs).where(ofMember(runs, member)).run();
  return { text: `${story}\n\n💀 You died, and lose everything from this run.`, buttons: [] };
}

const found = (item: Loot): string => `💰 ${describe(item)}\n> ${item.description}`;

async function findLoot(rng: Rng, challenge: number): Promise<Loot> {
  const gear = rollGear(rng, challenge);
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
  if (kind === "treasure") {
    const loot = await findLoot(rng, challenge);
    Object.assign(next, { story: found(loot), loot: [...run.loot, loot], depth: run.depth + 1 });
    return save(db, member, next, now());
  }
  if (kind === "obstacle") {
    const text = await obstacleText(pick(rng, obstacles));
    const options = riskNames
      .map((risk) => ({ risk, label: text[risk], order: rng() }))
      .toSorted((a, b) => a.order - b.order)
      .map(({ risk, label }) => ({ risk, label }));
    next.encounter = { scene: text.scene, options };
    next.story = `Something is in your way.`;
    return save(db, member, next, now());
  }
  const monster = await monsterText(pick(rng, monsters));
  const player = character(db, member, now());
  const enemy = rollEnemy(rng, challenge);
  const fight = duel(rng, player, enemy);
  const story = `⚔️ **${monster.name}** (challenge ${challenge})\n> ${monster.description}`;
  if (fight.winner === 1) return die(db, member, story, now());
  setHealth(db, member, fight.left[0], now());
  const xp = 20 * challenge;
  return save(
    db,
    member,
    {
      ...next,
      story: `${story}\nYou win, losing ${player.health - fight.left[0]} HP. +${xp} XP`,
      xp: run.xp + xp,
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
      loot: [],
      story: "",
      encounter: null,
      updatedAt: now(),
    };
    return encounter(db, member, run, now, rng);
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
    if (action === "stop" && !run.encounter) return bank(db, member, run, now());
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
  { risk, label }: Encounter["options"][number],
  now: () => number,
  rng: Rng,
): Promise<View> {
  const { odds, xp, loot, damage } = risks[risk];
  const challenge = character(db, member, now()).level + run.depth;
  const next = { ...run, step: run.step + 1, encounter: null };
  if (rng() >= odds) {
    const hurt = roll(
      rng,
      Math.floor(damage(challenge) * 0.75),
      Math.ceil(damage(challenge) * 1.25),
    );
    const left = character(db, member, now()).health - hurt;
    const story = `❌ ${label}\nIt goes badly: -${hurt} HP.`;
    if (left <= 0) return die(db, member, story, now());
    setHealth(db, member, left, now());
    return save(db, member, { ...next, story }, now());
  }
  const item = rng() < loot ? await findLoot(rng, challenge) : undefined;
  const won = xp * challenge;
  const story = [`✅ ${label}\nIt works! +${won} XP`, ...(item ? [found(item)] : [])].join("\n");
  const haul = item ? [...run.loot, item] : run.loot;
  return save(
    db,
    member,
    { ...next, story, xp: run.xp + won, loot: haul, depth: run.depth + 1 },
    now(),
  );
}
