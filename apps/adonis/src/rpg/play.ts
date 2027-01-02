// The game's commands, and what each shows.
import type { Db } from "../db/open.ts";
import type { Game } from "../game.ts";
import { failed } from "../log.ts";
import {
  type Actor,
  type Command,
  type Control,
  type Menu,
  mention,
  type Reply,
  type Screen,
  when,
} from "../protocol.ts";
import { busy, busyWith, keepLink } from "./activity.ts";
import {
  act,
  actions,
  boost,
  canRest,
  currentRun,
  describe,
  drink,
  type Loot,
  moves,
  rest,
  start,
  turn,
  type View,
  view,
} from "./adventure.ts";
import {
  character,
  drop,
  equip,
  forget,
  leaders,
  learn,
  type Member,
  packSize,
  respec,
  spend,
} from "./character.ts";
import { duelTurn, startDuel } from "./duel.ts";
import { fightMoves } from "./battle.ts";
import {
  type Consumable,
  consumableNames,
  canCast,
  consumables,
  effect,
  restEvery,
  scrollWisdom,
  slots,
  spellbookSize,
  spellCost,
  type Stat,
  statName,
  stats,
  sellPercent,
  xpFor,
} from "./rules.ts";
import {
  buy,
  currentStock,
  forSale,
  restockEvery,
  sell,
  type Stock,
  stockUp,
  type Trade,
  remark,
} from "./shop.ts";
import { about, scrollFacts, title } from "./scrolls.ts";
import { cannotWish, makeWish } from "./wishes.ts";

const broken = "My brain isn't working right now. Try again later.";
/** How long a challenge to a duel stands. */
const challengeLimit = 5 * 60_000;

function memberOf(guildId: string | null, userId: string): Member {
  if (!guildId) throw new Error("the game is played in a server");
  return { guildId, userId };
}

const plain = (text: string): Reply => ({ text, controls: [] });

/** A reply for the asker alone. */
const refusal = (text: string): Reply => ({ ...plain(text), private: true });

type GameCommand = Exclude<Command, { name: "ping" | "help" | "ask" }>;

/**
 * What can't be done while busy with something else. Wishes, fights and setting
 * off are checked where they begin.
 */
const needsIdle = new Set<GameCommand["name"]>([
  "rest",
  "equip",
  "drop",
  "drink",
  "learn",
  "forget",
  "spend",
  "reset",
  "shop",
  "sell",
  "buy",
  "sold",
]);

export async function play(game: Game, actor: Actor, command: GameCommand, screen: Screen) {
  const { db, now } = game;
  const me = () => memberOf(actor.guildId, actor.userId);
  const doing = needsIdle.has(command.name) ? busyWith(db, me(), now()) : undefined;
  if (doing) {
    await screen.show(refusal(busy(db, me(), doing)));
    return;
  }
  switch (command.name) {
    case "stats":
      await screen.show({ ...sheet(db, me(), now()), private: true });
      break;
    case "spells":
      await screen.show({ ...spellbook(db, me(), now()), private: true });
      break;
    case "learn":
    case "forget": {
      const member = me();
      (command.name === "learn" ? learn : forget)(db, member, Number(command.value));
      await screen.show(spellbook(db, member, now()));
      break;
    }
    case "leaderboard":
      await screen.show(plain(leaderboard(db, me().guildId)));
      break;
    case "inventory":
      await screen.show({ ...inventory(db, me(), now()), private: true });
      break;
    case "adventure": {
      const member = me();
      const offer = restFirst(db, member, now());
      if (offer) await screen.show(offer);
      else await setOff(game, member, screen);
      break;
    }
    case "embark": {
      // Anyone can see the reply, so anyone can press it.
      if (actor.userId !== command.player) {
        await screen.show(refusal("Get your own adventure."));
        break;
      }
      const member = me();
      // The offer may be old, and they busy since.
      if (command.rest && !busyWith(db, member, now())) rest(db, member, now());
      await setOff(game, member, screen);
      break;
    }
    case "rest":
      // Private, so that resting from a button leaves the story above it.
      await screen.show(
        command.player && actor.userId !== command.player
          ? refusal("That isn't your bed. Use /rest.")
          : refusal(rest(db, me(), now())),
      );
      break;
    case "wish": {
      const member = me();
      const why = cannotWish(db, member, now());
      if (why) {
        await screen.show(refusal(why));
        break;
      }
      // The models take a while.
      await screen.wait();
      try {
        const text = await makeWish(game, member, command.wish);
        await screen.show(plain(`${mention(member.userId)}\n${text}`));
      } catch (error) {
        failed("wish", error);
        await screen.show(plain(broken));
      }
      break;
    }
    case "shop":
      await openShop(game, me(), screen);
      break;
    case "buy":
    case "sold":
      await trade(game, actor, command, screen);
      break;
    case "sell":
      await screen.show(counter(db, me()));
      break;
    case "duel":
      await challenge(game, me(), memberOf(actor.guildId, command.opponent), command.bot, screen);
      break;
    case "answer":
      await answerChallenge(game, actor, command, screen);
      break;
    case "move": {
      const move = fightMoves.find((known) => known === command.action);
      if (!move) break;
      const member = me();
      const played = duelTurn(game, member, command.step, move, command.value);
      await screen.show(
        "view" in played ? duelReply(db, member, played.view) : refusal(played.refused),
      );
      break;
    }
    case "step":
      await playStep(game, actor, command, screen);
      break;
    case "spend":
    case "reset":
      await changeStats(game, actor, command, screen);
      break;
    case "drink": {
      const member = me();
      const item = consumableNames.find((name) => name === command.item);
      if (!item) break;
      drink(db, member, item);
      await screen.show(inventory(db, member, now()));
      break;
    }
    case "equip":
    case "drop": {
      const member = me();
      const id = Number(command.value);
      if (command.name === "drop") drop(db, member, id);
      else equip(db, member, id);
      await screen.show(inventory(db, member, now()));
    }
  }
}

/** Offered before an adventure, to whoever is hurt and can rest. */
function restFirst(db: Db, member: Member, now: number): Reply | undefined {
  if (busyWith(db, member, now)) return undefined;
  const me = character(db, member);
  // A full pack stops them setting off whether rested or not.
  if (!canRest(me, now) || me.pack.length >= packSize) return undefined;
  const embark = (rested: boolean) => ({
    name: "embark" as const,
    player: member.userId,
    rest: rested,
  });
  const buttons: Control[] = [
    { label: "Rest and set off", tone: "success", command: embark(true) },
  ];
  if (me.health > 0) {
    buttons.push({ label: "Set off as you are", tone: "secondary", command: embark(false) });
  }
  return {
    text: `${mention(member.userId)}\nYou could do with a rest: ❤️ ${me.health}/${me.maxHealth} · 🔷 ${me.mana}/${me.maxMana}.`,
    controls: [buttons],
  };
}

async function setOff(game: Game, member: Member, screen: Screen) {
  // The model takes a while.
  await screen.wait();
  try {
    const shown = await start(game, member);
    if (!shown) {
      await screen.show(plain("I'm still writing the last one!"));
      return;
    }
    const reply = message(game, member, shown);
    // A refusal to set off has no step.
    const opening = `${mention(member.userId)} sets off on an adventure.`;
    await screen.show(shown.step === undefined ? reply : { ...reply, opening });
  } catch (error) {
    failed("adventure", error);
    await screen.show(plain(broken));
  }
}

async function openShop(game: Game, member: Member, screen: Screen) {
  const { db, now } = game;
  let stock = currentStock(db, member, now());
  if (!stock) {
    // The model takes a while.
    await screen.wait();
    try {
      stock = await stockUp(game, member);
    } catch (error) {
      failed("shop", error);
    }
  }
  // Something else may have begun while it waited.
  const doing = stock ? undefined : busyWith(db, member, now());
  const failure = doing ? refusal(busy(db, member, doing)) : plain(broken);
  await screen.show(
    stock ? shop(db, member, remark(game, member, stock, "visit"), now()) : failure,
  );
}

/** Buys or sells, from a button of /shop or the menu of /sell. */
async function trade(
  game: Game,
  actor: Actor,
  command: Extract<Command, { name: "buy" | "sold" }>,
  screen: Screen,
) {
  const { db, now } = game;
  // Anyone can see the reply, so anyone can press it.
  if (!command.player || actor.userId !== command.player) {
    await screen.show(refusal("That isn't yours. Use /shop or /sell."));
    return;
  }
  const member = memberOf(actor.guildId, command.player);
  const result: Trade =
    command.name === "buy"
      ? buy(db, member, command.stock, command.offer, now())
      : sell(db, member, Number(command.value));
  if (!result.done) {
    // Leaves the message as it is.
    await screen.show(refusal(result.why));
    return;
  }
  const stock = currentStock(db, member, now());
  const shown = command.name === "buy" && stock;
  await screen.show(
    shown
      ? shop(db, member, remark(game, member, stock, "sale"), now(), result.text)
      : counter(db, member, result.text),
  );
}

function shop(db: Db, member: Member, stock: Stock, now: number, news?: string): Reply {
  const me = character(db, member);
  const { gold } = me;
  const left = stock.offers
    .map((offer, index) => ({ ...offer, index }))
    .filter(({ sold }) => !sold);
  const buttons = left.map(({ item, price, index }): Control => ({
    label: `Buy ${item.slot} · ${price} gold`,
    tone: "primary",
    command: { name: "buy", player: member.userId, stock: stock.stockedAt, offer: index },
  }));
  return {
    text: [
      mention(member.userId),
      ...(news ? [news] : []),
      `🛒 **Adonis's shop** · you have ${gold} gold`,
      ...(stock.banter ? [`> ${stock.banter}`] : []),
      ...left.map(
        ({ item, price }) =>
          `\n${describe(item, me)} · **${price} gold**\n> ${about(item, me.abilities.wisdom)}`,
      ),
      ...(left.length ? [] : ["Sold out."]),
      "",
      `New stock ${when(stock.stockedAt + restockEvery)}.`,
    ].join("\n"),
    controls: buttons.length ? [buttons] : [],
  };
}

function counter(db: Db, member: Member, news?: string): Reply {
  const { offers, gold, charisma } = forSale(db, member);
  const { wisdom } = character(db, member).abilities;
  const menu: Menu = {
    placeholder: "Sell for good…",
    command: { name: "sold", player: member.userId },
    options: offers.map(({ item, price }) => ({
      label: `${price} gold · ${tag(item)} ${title(item, wisdom)}`,
      description: about(item, wisdom),
      value: String(item.id),
    })),
  };
  return {
    text: [
      mention(member.userId),
      ...(news ? [news] : []),
      `💰 You have ${gold} gold. With ${charisma} Charisma, you get ${sellPercent(charisma)}% of what an item is worth.`,
      offers.length ? "What you're wearing isn't for sale." : "Your pack has nothing to sell.",
    ].join("\n"),
    controls: offers.length ? [[menu]] : [],
  };
}

/** Why these two can't duel now, if they can't. */
export function cannotDuel(db: Db, a: Member, b: Member, now: number): string | undefined {
  if (a.userId === b.userId) return "You can't duel yourself.";
  for (const member of [a, b]) {
    const who = mention(member.userId);
    const doing = busyWith(db, member, now);
    if (doing) return `${who} is busy ${doing}.`;
    if (character(db, member).health < 1) return `${who} is in no state to duel.`;
  }
  return undefined;
}

async function challenge(
  { db, now }: Game,
  member: Member,
  opponent: Member,
  bot: boolean,
  screen: Screen,
) {
  const doing = busyWith(db, member, now());
  if (doing) {
    await screen.show(refusal(busy(db, member, doing)));
    return;
  }
  const why = bot ? "Bots don't bleed." : cannotDuel(db, member, opponent, now());
  if (why) {
    await screen.show(refusal(why));
    return;
  }
  const answer = (accept: boolean) => ({
    name: "answer" as const,
    accept,
    challenger: member.userId,
    opponent: opponent.userId,
    until: now() + challengeLimit,
  });
  await screen.show({
    text: [
      `${mention(opponent.userId)}, ${mention(member.userId)} challenges you to a duel to the death.`,
      "**There is no fleeing, and death is permanent:** the loser's character is reset, with their level, gold, gear and spells.",
    ].join("\n"),
    controls: [
      [
        { label: "Accept", tone: "danger", command: answer(true) },
        { label: "Decline", tone: "secondary", command: answer(false) },
      ],
    ],
    notify: opponent.userId,
  });
}

async function answerChallenge(
  game: Game,
  actor: Actor,
  { accept, challenger, opponent, until }: Extract<Command, { name: "answer" }>,
  screen: Screen,
) {
  const { db, now } = game;
  if (!challenger || !opponent || actor.userId !== opponent) {
    await screen.show(refusal("This isn't your duel."));
    return;
  }
  if (now() > until) {
    await screen.show(plain("The challenge has lapsed."));
    return;
  }
  if (!accept) {
    await screen.show(plain(`${mention(opponent)} backs away.`));
    return;
  }
  const a = memberOf(actor.guildId, challenger);
  const b = memberOf(actor.guildId, opponent);
  // Nothing is awaited between the check and the duel, so it happens once.
  const doing = busyWith(db, b, now());
  const why = doing ? busy(db, b, doing) : cannotDuel(db, a, b, now());
  if (why) {
    await screen.show(refusal(why));
    return;
  }
  await screen.show(duelReply(db, b, startDuel(game, a, b)));
}

/** A duel's message, which is both players'. Only whose turn it is can use it. */
function duelReply(db: Db, member: Member, view: View): Reply {
  const { text, step, buttons, bag, castable = [] } = view;
  if (step === undefined) return plain(text);
  const command = (action: string) => ({ name: "move" as const, step, action });
  const parts = buttons.map(({ action, label }): Control => ({
    label,
    tone: "primary",
    command: command(action),
  }));
  return {
    text,
    onShown: (link) => keepLink(db, member, link),
    controls: [
      ...fightRows(command("item"), parts, bag ?? []),
      spellRow(command("cast"), castable),
    ],
  };
}

const over = refusal("That's over. Use /adventure.");

async function playStep(
  game: Game,
  actor: Actor,
  { player, step, action: pressed, value }: Extract<Command, { name: "step" }>,
  screen: Screen,
) {
  const { db, now, rng } = game;
  const action = actions.find((known) => known === pressed);
  if (!action || actor.userId !== player) {
    await screen.show(refusal("Get your own adventure."));
    return;
  }
  const member = memberOf(actor.guildId, player);
  const run = currentRun(db, member);
  if (!run || run.step !== step) {
    await screen.show(over);
    return;
  }
  const move = moves.find((known) => known === action);
  if (move) {
    // A turn needs nothing from the model, so it is answered at once.
    const shown = turn(db, member, run.step, move, value, now(), rng);
    await screen.show(shown ? message(game, member, shown) : over);
    return;
  }
  // A fight's turns change one message, but each choice between them is kept.
  await screen.wait({ follows: true });
  try {
    const shown = await act(game, member, run.step, action);
    if (shown) await screen.show(message(game, member, shown));
  } catch (error) {
    failed("step", error);
    // Nothing was saved, so the same choice is there to make again.
    const again = view(db, member, run);
    await screen.show(message(game, member, { ...again, text: `${again.text}\n\n${broken}` }));
  }
}

/** Spends a point, or takes them all back, from the menu and button of /stats. */
async function changeStats(
  { db, now }: Game,
  actor: Actor,
  command: Extract<Command, { name: "spend" | "reset" }>,
  screen: Screen,
) {
  // Anyone can see the reply, so anyone can press it.
  if (!command.player || actor.userId !== command.player) {
    await screen.show(refusal("Those aren't your stats. Use /stats."));
    return;
  }
  const member = memberOf(actor.guildId, command.player);
  if (command.name === "reset") respec(db, member);
  else {
    const stat = stats.find((known) => known === command.value);
    if (stat) spend(db, member, stat);
  }
  await screen.show(sheet(db, member, now()));
}

/** An item's numbers, ahead of its name in a menu. */
const tag = (item: Loot): string =>
  item.spell ? "scroll" : `${item.slot} +${item.attack}/+${item.defence}${boost(item)}`;

function message({ db, now }: Game, member: Member, view: View): Reply {
  const { text, step, buttons, bag, castable = [] } = view;
  const { userId } = member;
  const command = (action: string) => ({
    name: "step" as const,
    player: userId,
    step: step ?? 0,
    action,
  });
  const parts = buttons.map(({ action, label }): Control => ({
    label,
    tone: action === "stop" || action === "auto" ? "secondary" : "primary",
    command: command(action),
  }));
  // With no step, the run is over or never began.
  if (step === undefined && canRest(character(db, member), now())) {
    parts.push({ label: "Rest", tone: "success", command: { name: "rest", player: userId } });
  }
  return {
    text: `${mention(userId)}\n${text}`,
    onShown: (link) => keepLink(db, member, link),
    // A fight's moves sit side by side. An obstacle's options each need the
    // whole width to be read.
    controls: bag
      ? [...fightRows(command("item"), parts, bag), spellRow(command("cast"), castable)]
      : parts.map((part) => [part]),
  };
}

/** Item is a menu when there is something to use, which has a row to itself. */
function fightRows(command: Menu["command"], parts: Control[], bag: NonNullable<View["bag"]>) {
  if (!bag.length) {
    const none: Control = { label: "No items", tone: "secondary", disabled: true, command };
    return [parts.toSpliced(1, 0, none)];
  }
  const options = bag.map(({ kind, count }) => ({ label: held(kind, count), value: kind }));
  return [parts, [{ placeholder: "Item…", command, options }]];
}

function spellRow(command: Menu["command"], castable: NonNullable<View["castable"]>): Control[] {
  if (!castable.length) {
    return [{ label: "Out of mana", tone: "secondary", disabled: true, command }];
  }
  const options = castable.map(({ id, name, does, mana }) => ({
    label: `${name} · ${mana} mana`,
    description: does,
    value: String(id),
  }));
  return [{ placeholder: "Cast…", command, options }];
}

const held = (kind: Consumable, count: number): string => {
  const { name, heal } = consumables[kind];
  return `${name} ×${count} (+${heal} HP)`;
};

function leaderboard(db: Db, guildId: string): string {
  // Lines, not a table: a code block would show who as marks, not names.
  const lines = leaders(db, guildId).map(
    (player, place) =>
      `${place + 1}. ${mention(player.userId)} · **Level ${player.level}** · ` +
      `🗺️ ${player.adventures} · ⚔️ ${player.kills} · 💀 ${player.deaths} · 💰 ${player.gold}`,
  );
  if (!lines.length) return "Nobody has played yet.";
  return [
    "🏆 **Leaderboard**",
    "🗺️ adventures · ⚔️ player kills · 💀 deaths · 💰 gold",
    ...lines,
  ].join("\n");
}

/** What a score does besides swaying obstacles, which no one would guess. */
const raises: Partial<Record<Stat, string>> = {
  charisma: "Raises what you sell for",
  intelligence: "Strengthens your spells",
  wisdom: "Raises max mana, and reads and learns scrolls",
  strength: "Raises attack",
  dexterity: "Raises defence",
  constitution: "Raises max health",
};

/** How a hurt or spent character can recover, to go after what they've lost. */
function healing(me: ReturnType<typeof character>, now: number): string {
  if (me.health >= me.maxHealth && me.mana >= me.maxMana) return "";
  return canRest(me, now)
    ? " (/rest to recover)"
    : ` (rest again ${when(me.restedAt + restEvery)})`;
}

function sheet(db: Db, member: Member, now: number): Reply {
  // First, as it ends a run left too long, which can raise the level.
  const out = busyWith(db, member, now);
  const me = character(db, member);
  const spent = Object.values(me.spent).some((points) => points > 0);
  const lines = [
    mention(member.userId),
    `**Level** ${me.level}`,
    `**XP** ${me.xp} (${xpFor(me.level + 1) - me.xp} to level ${me.level + 1})`,
    `**Gold** ${me.gold}`,
    `**Health** ${me.health}/${me.maxHealth}`,
    `**Mana** ${me.mana}/${me.maxMana}${healing(me, now)}`,
    `**Attack** ${me.attack} · **Defence** ${me.defence}`,
    ...stats.map((stat) => `**${statName(stat)}** ${me.abilities[stat]}`),
  ];
  if (me.points > 0) lines.push(`**Points to spend** ${me.points}`);
  if (out && (me.points > 0 || spent)) lines.push(busy(db, member, out));

  const controls: Control[][] = [];
  if (!out && me.points > 0) {
    controls.push([
      {
        // The count changes the menu, so that the same score can be picked again.
        placeholder: `Spend a point (${me.points} left)…`,
        command: { name: "spend", player: member.userId },
        options: stats.map((stat) => ({
          label: statName(stat),
          value: stat,
          ...(raises[stat] ? { description: raises[stat] } : {}),
        })),
      },
    ]);
  }
  if (!out && spent) {
    const command = { name: "reset" as const, player: member.userId };
    controls.push([{ label: "Reset points", tone: "secondary", command }]);
  }
  return { text: lines.join("\n"), controls };
}

function inventory(db: Db, member: Member, now: number): Reply {
  const out = busyWith(db, member, now);
  const me = character(db, member);
  const { wisdom } = me.abilities;
  const line = (item: (typeof me.pack)[number]) =>
    item.spell
      ? title(item, wisdom)
      : `${item.name} (${item.rarity}, +${item.attack}/+${item.defence}${boost(item)})`;
  const worn = slots.map((slot) => {
    const item = me.equipped.find((equipped) => equipped.slot === slot);
    return `**${slot}**: ${item ? line(item) : "—"}`;
  });
  const carried = me.pack.map((item) => `${line(item)} · ${item.slot}`);
  const wearable = me.pack.filter((item) => !item.spell);
  const menu = (name: "equip" | "drop"): Control[] => [
    {
      placeholder: name === "equip" ? "Equip…" : "Drop for good…",
      command: { name },
      options: (name === "equip" ? wearable : me.pack).map((item) => ({
        label: `${tag(item)} ${title(item, wisdom)}`,
        description: about(item, wisdom),
        value: String(item.id),
      })),
    },
  ];
  const drinks = me.bag.map(({ kind }): Control => ({
    label: `Use ${consumables[kind].name}`,
    tone: "success",
    disabled: Boolean(out) || me.health >= me.maxHealth,
    command: { name: "drink", item: kind },
  }));
  return {
    title: `Attack ${me.attack} · Defence ${me.defence} · Health ${me.health}/${me.maxHealth}`,
    text: [
      ...worn,
      "",
      "**Items**",
      ...(me.bag.length
        ? me.bag.map(({ kind, count }) => `${consumables[kind].emoji} ${held(kind, count)}`)
        : ["None."]),
      "",
      "**Pack**",
      ...(carried.length ? carried : ["Empty."]),
      ...(out ? ["", busy(db, member, out)] : []),
    ].join("\n"),
    controls: [
      ...(wearable.length && !out ? [menu("equip")] : []),
      ...(me.pack.length && !out ? [menu("drop")] : []),
      ...(drinks.length ? [drinks] : []),
    ],
  };
}

function spellbook(db: Db, member: Member, now: number): Reply {
  const out = busyWith(db, member, now);
  const me = character(db, member);
  const { wisdom, intelligence } = me.abilities;
  const does = ({ spell }: (typeof me.spellbook)[number]) =>
    `${effect(spell, intelligence)} · ${spellCost(spell, intelligence)} mana`;
  const scrolls = me.pack.filter((item) => item.spell);
  const full = me.spellbook.length >= spellbookSize;
  const learnable = full ? [] : scrolls.filter((item) => wisdom >= scrollWisdom[item.rarity].learn);
  const forgettable = me.spellbook.filter(({ id }) => id !== 0);

  const controls: Control[][] = [];
  if (!out && learnable.length) {
    controls.push([
      {
        placeholder: "Learn a scroll, using it up…",
        command: { name: "learn" },
        options: learnable.map((item) => ({
          label: item.name,
          description: scrollFacts(item, wisdom, intelligence),
          value: String(item.id),
        })),
      },
    ]);
  }
  if (!out && forgettable.length) {
    controls.push([
      {
        placeholder: "Forget for good…",
        command: { name: "forget" },
        options: forgettable.map((known) => ({
          label: known.name,
          description: does(known),
          value: String(known.id),
        })),
      },
    ]);
  }
  return {
    title: `Mana ${me.mana}/${me.maxMana} · INT ${intelligence} · WIS ${wisdom}`,
    text: [
      "**Spells**",
      ...me.spellbook.map((known) => {
        const needs = canCast(known, wisdom)
          ? ""
          : ` · needs ${scrollWisdom[known.rarity].learn} WIS to cast`;
        return `**${known.name}**: ${does(known)}${needs}`;
      }),
      "",
      "**Scrolls**",
      ...(scrolls.length
        ? scrolls.map((item) => {
            const facts = scrollFacts(item, wisdom, intelligence);
            return `${title(item, wisdom)}: ${facts || about(item, wisdom)}`;
          })
        : ["None."]),
      "",
      "Cast spells from the Cast menu in a fight. Sell scrolls with /sell.",
      ...(full ? ["Your spellbook is full. Forget a spell to learn another."] : []),
      ...(out ? [busy(db, member, out)] : []),
    ].join("\n"),
    controls,
  };
}
