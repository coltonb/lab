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
import {
  act,
  actions,
  adventuring,
  boost,
  canRest,
  currentRun,
  describe,
  drink,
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
  leaders,
  type Member,
  packSize,
  respec,
  spend,
} from "./character.ts";
import { cannotFight, fight } from "./fight.ts";
import {
  type Consumable,
  consumableNames,
  consumables,
  restEvery,
  slots,
  type Stat,
  statName,
  stats,
  sellPercent,
  xpFor,
} from "./rules.ts";
import {
  beingStocked,
  buy,
  currentStock,
  forSale,
  restockEvery,
  sell,
  type Stock,
  stockUp,
  type Trade,
} from "./shop.ts";
import { cannotWish, makeWish } from "./wishes.ts";

const broken = "My brain isn't working right now. Try again later.";
/** How long a challenge to fight stands. */
const challengeLimit = 5 * 60_000;

function memberOf(guildId: string | null, userId: string): Member {
  if (!guildId) throw new Error("the game is played in a server");
  return { guildId, userId };
}

const plain = (text: string): Reply => ({ text, controls: [] });

/** A reply for the asker alone. */
const refusal = (text: string): Reply => ({ ...plain(text), private: true });

type GameCommand = Exclude<Command, { name: "ping" | "help" | "ask" }>;

export async function play(game: Game, actor: Actor, command: GameCommand, screen: Screen) {
  const { db, now } = game;
  const me = () => memberOf(actor.guildId, actor.userId);
  switch (command.name) {
    case "stats":
      await screen.show({ ...sheet(db, me(), now()), private: true });
      break;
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
      if (command.rest) rest(db, member, now());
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
    case "sell": {
      const member = me();
      const out = adventuring(db, member, now());
      await screen.show(
        out ? refusal("No trading while you're adventuring.") : counter(db, member, now()),
      );
      break;
    }
    case "fight":
      await challenge(game, me(), memberOf(actor.guildId, command.opponent), command.bot, screen);
      break;
    case "answer":
      await answerChallenge(game, actor, command, screen);
      break;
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
      drink(db, member, item, now());
      await screen.show(inventory(db, member, now()));
      break;
    }
    case "equip":
    case "drop": {
      const member = me();
      const id = Number(command.value);
      if (command.name === "drop") drop(db, member, id);
      // The menu may be from before the adventure began.
      else if (!adventuring(db, member, now())) equip(db, member, id);
      await screen.show(inventory(db, member, now()));
    }
  }
}

/** Offered before an adventure, to whoever is hurt and can rest. */
function restFirst(db: Db, member: Member, now: number): Reply | undefined {
  if (adventuring(db, member, now)) return undefined;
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
    buttons.push({ label: "Set off hurt", tone: "secondary", command: embark(false) });
  }
  return {
    text: `${mention(member.userId)}\nYou're hurt: ❤️ ${me.health}/${me.maxHealth}.`,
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
  if (adventuring(db, member, now())) {
    await screen.show(refusal("No trading while you're adventuring."));
    return;
  }
  let stock = currentStock(db, member, now());
  if (!stock) {
    if (beingStocked(member)) {
      await screen.show(refusal("I'm still stocking the shelves!"));
      return;
    }
    // The model takes a while.
    await screen.wait();
    try {
      stock = await stockUp(game, member);
    } catch (error) {
      failed("shop", error);
    }
  }
  await screen.show(stock ? shop(db, member, stock, now()) : plain(broken));
}

/** Buys or sells, from a button of /shop or the menu of /sell. */
async function trade(
  { db, now }: Game,
  actor: Actor,
  command: Extract<Command, { name: "buy" | "sold" }>,
  screen: Screen,
) {
  // Anyone can see the reply, so anyone can press it.
  if (!command.player || actor.userId !== command.player) {
    await screen.show(refusal("That isn't yours. Use /shop or /sell."));
    return;
  }
  const member = memberOf(actor.guildId, command.player);
  const result: Trade =
    command.name === "buy"
      ? buy(db, member, command.stock, command.offer, now())
      : sell(db, member, Number(command.value), now());
  if (!result.done) {
    // Leaves the message as it is.
    await screen.show(refusal(result.why));
    return;
  }
  const stock = currentStock(db, member, now());
  const shown = command.name === "buy" && stock;
  await screen.show(
    shown ? shop(db, member, stock, now(), result.text) : counter(db, member, now(), result.text),
  );
}

function shop(db: Db, member: Member, stock: Stock, now: number, news?: string): Reply {
  const { gold } = character(db, member);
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
      ...left.map(
        ({ item, price }) => `\n${describe(item)} · **${price} gold**\n> ${item.description}`,
      ),
      ...(left.length ? [] : ["Sold out."]),
      "",
      `New stock ${when(stock.stockedAt + restockEvery)}.`,
    ].join("\n"),
    controls: buttons.length ? [buttons] : [],
  };
}

function counter(db: Db, member: Member, now: number, news?: string): Reply {
  const { offers, gold, charisma } = forSale(db, member);
  const menu: Menu = {
    placeholder: "Sell for good…",
    command: { name: "sold", player: member.userId },
    options: offers.map(({ item, price }) => ({
      label: `${price} gold · ${item.slot} +${item.attack}/+${item.defence}${boost(item)} ${item.name}`,
      description: item.description,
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

async function challenge(
  { db, now }: Game,
  member: Member,
  opponent: Member,
  bot: boolean,
  screen: Screen,
) {
  const why = bot ? "Bots don't bleed." : cannotFight(db, member, opponent, now());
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
    text: `${mention(opponent.userId)}, ${mention(member.userId)} wants to fight you to the death.`,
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
  { db, now, rng }: Game,
  actor: Actor,
  { accept, challenger, opponent, until }: Extract<Command, { name: "answer" }>,
  screen: Screen,
) {
  if (!challenger || !opponent || actor.userId !== opponent) {
    await screen.show(refusal("This isn't your fight."));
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
  // Nothing is awaited between the check and the fight, so it happens once.
  const why = cannotFight(db, a, b, now());
  if (why) {
    await screen.show(refusal(why));
    return;
  }
  await screen.show(plain(fight(db, a, b, now(), rng)));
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
  const run = currentRun(db, member, now());
  if (!run || run.step !== step) {
    await screen.show(over);
    return;
  }
  const move = moves.find((known) => known === action);
  if (move) {
    // A turn needs nothing from the model, so it is answered at once.
    const item = consumableNames.find((known) => known === value);
    const shown = turn(db, member, run.step, move, item, now(), rng);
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
  if (!adventuring(db, member, now())) {
    if (command.name === "reset") respec(db, member);
    else {
      const stat = stats.find((known) => known === command.value);
      if (stat) spend(db, member, stat);
    }
  }
  // Out on an adventure, this takes the controls off and says why.
  await screen.show(sheet(db, member, now()));
}

function message({ db, now }: Game, member: Member, view: View): Reply {
  const { text, step, buttons, bag } = view;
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
    // A fight's moves sit side by side. An obstacle's options each need the
    // whole width to be read.
    controls: bag ? fightRows(command("item"), parts, bag) : parts.map((part) => [part]),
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
  strength: "Raises attack",
  dexterity: "Raises defence",
  constitution: "Raises max health",
};

/** How a hurt character can heal, to go after their health. */
function healing(me: ReturnType<typeof character>, now: number): string {
  if (me.health >= me.maxHealth) return "";
  return canRest(me, now) ? " (/rest to heal)" : ` (rest again ${when(me.restedAt + restEvery)})`;
}

function sheet(db: Db, member: Member, now: number): Reply {
  // First, as it ends a run left too long, which can raise the level.
  const out = adventuring(db, member, now);
  const me = character(db, member);
  const spent = Object.values(me.spent).some((points) => points > 0);
  const lines = [
    mention(member.userId),
    `**Level** ${me.level}`,
    `**XP** ${me.xp} (${xpFor(me.level + 1) - me.xp} to level ${me.level + 1})`,
    `**Gold** ${me.gold}`,
    `**Health** ${me.health}/${me.maxHealth}${healing(me, now)}`,
    `**Attack** ${me.attack} · **Defence** ${me.defence}`,
    ...stats.map((stat) => `**${statName(stat)}** ${me.abilities[stat]}`),
  ];
  if (me.points > 0) lines.push(`**Points to spend** ${me.points}`);
  if (out && (me.points > 0 || spent)) lines.push("Points stay put while you're adventuring.");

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
  const out = adventuring(db, member, now);
  const me = character(db, member);
  const line = (item: (typeof me.pack)[number]) =>
    `${item.name} (${item.rarity}, +${item.attack}/+${item.defence}${boost(item)})`;
  const worn = slots.map((slot) => {
    const item = me.equipped.find((equipped) => equipped.slot === slot);
    return `**${slot}**: ${item ? line(item) : "—"}`;
  });
  const carried = me.pack.map((item) => `${line(item)} · ${item.slot}`);
  const menu = (name: "equip" | "drop"): Control[] => [
    {
      placeholder: name === "equip" ? "Equip…" : "Drop for good…",
      command: { name },
      options: me.pack.map((item) => ({
        label: `${item.slot} +${item.attack}/+${item.defence}${boost(item)} ${item.name}`,
        description: item.description,
        value: String(item.id),
      })),
    },
  ];
  const drinks = me.bag.map(({ kind }): Control => ({
    label: `Use ${consumables[kind].name}`,
    tone: "success",
    disabled: me.fighting || me.health >= me.maxHealth,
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
      ...(out ? ["", "You can't change equipment while adventuring."] : []),
      ...(me.fighting && me.bag.length ? ["In a fight, use items from its Item menu."] : []),
    ].join("\n"),
    controls: [
      ...(me.pack.length ? [...(out ? [] : [menu("equip")]), menu("drop")] : []),
      ...(drinks.length ? [drinks] : []),
    ],
  };
}
