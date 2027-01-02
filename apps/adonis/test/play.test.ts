// The game as Discord sees it.
import { type Interaction, MessageFlags } from "discord.js";
import { beforeEach, expect, test } from "vitest";

import { stub } from "../playtest/stub.ts";
import { open } from "../src/db/open.ts";
import { items } from "../src/db/schema.ts";
import { abandon, handle } from "../src/discord/adapter.ts";
import { encode } from "../src/discord/ids.ts";
import type { Game } from "../src/game.ts";
import { addGold, addXp, give, setHealth } from "../src/rpg/character.ts";
import { xpFor } from "../src/rpg/rules.ts";

const db = open(":memory:");

let dice = Math.random;
const game: Game = { db, now: () => Date.now(), rng: () => dice(), models: stub };
beforeEach(() => {
  dice = Math.random;
});

type Sent = { content?: string; components?: any[]; embeds?: any[]; flags?: number };

/** Plays one interaction, and returns what was sent back. */
async function send(userId: string, what: Record<string, unknown>, sent: Sent[] = []) {
  const record = async (message: Sent) => {
    sent.push(message);
    // What the reply can do, as a thread is opened under it.
    return what.message;
  };
  await handle(
    {
      guildId: "g",
      user: { id: userId, displayName: userId },
      isButton: () => "button" in what,
      isStringSelectMenu: () => "menu" in what,
      isChatInputCommand: () => "commandName" in what,
      customId: what.button ?? what.menu,
      deferReply: async () => {},
      reply: record,
      update: record,
      editReply: record,
      followUp: record,
      channel: null,
      options: { getUser: () => ({ id: "bob", bot: false }) },
      ...what,
    } as unknown as Interaction,
    game,
  );
  return sent;
}

const ids = (message: Sent | undefined): string[] =>
  (message?.components ?? []).flatMap((row) => row.components.map((part: any) => part.custom_id));

test("stats", async () => {
  const [reply] = await send("ann", { commandName: "stats" });
  expect(reply?.flags).toBe(MessageFlags.Ephemeral);
  expect(reply?.content).toContain("**Health** 100/100");
  expect(reply?.content).toContain("**Charisma** 10");
});

test("a challenge is only the challenged's to accept, and only once", async () => {
  const [challenge] = await send("ann", { commandName: "fight" });
  const [accept] = ids(challenge);
  const [own] = await send("ann", { button: accept });
  expect(own?.flags).toBe(MessageFlags.Ephemeral);
  const [fought] = await send("bob", { button: accept });
  expect(fought?.content).toContain("is dead");
  const [again] = await send("bob", { button: accept });
  expect(again?.content).toContain("no state to fight");
});

test("the inventory equips and drops", async () => {
  const [empty] = await send("cat", { commandName: "inventory" });
  expect(empty?.components).toStrictEqual([]);
  const item = {
    guildId: "g",
    userId: "cat",
    slot: "head" as const,
    rarity: "rare" as const,
    name: "HAT",
    description: "A HAT!",
    attack: 0,
    defence: 7,
  };
  db.insert(items).values([item, item]).run();
  const [full] = await send("cat", { commandName: "inventory" });
  expect(ids(full)).toStrictEqual(["inventory:equip", "inventory:drop"]);
  const value = full?.components?.[0].components[0].options[0].value as string;
  const [worn] = await send("cat", { menu: "inventory:equip", values: [value] });
  expect(worn?.embeds?.[0].description).toContain("**head**: HAT");
});

test("points from levels are spent, and taken back, by their owner", async () => {
  addXp(db, { guildId: "g", userId: "fay" }, xpFor(3));
  const [shown] = await send("fay", { commandName: "stats" });
  expect(shown?.content).toContain("**Points to spend** 2");
  const [menu] = ids(shown);
  const [other] = await send("eve", { menu, values: ["wisdom"] });
  expect(other?.content).toContain("aren't your stats");
  await send("fay", { menu, values: ["wisdom"] });
  const [done] = await send("fay", { menu, values: ["wisdom"] });
  expect(done?.content).toContain("**Wisdom** 12");
  expect(ids(done)).toStrictEqual(["stats:reset:fay"]);
  // An old menu gives no more than there is.
  const [again] = await send("fay", { menu, values: ["wisdom"] });
  expect(again?.content).toContain("**Wisdom** 12");
  const [reset] = await send("fay", { button: "stats:reset:fay" });
  expect(reset?.content).toContain("**Wisdom** 10");
  expect(reset?.content).toContain("**Points to spend** 2");
});

test("equipment and points stay put during an adventure", async () => {
  const gus = { guildId: "g", userId: "gus" };
  addXp(db, gus, xpFor(2));
  const hat = { slot: "head", rarity: "common", name: "HAT", description: "A HAT!" } as const;
  db.insert(items)
    .values({ ...gus, ...hat, attack: 0, defence: 1 })
    .run();
  const [before] = await send("gus", { commandName: "inventory" });
  const value = before?.components?.[0].components[0].options[0].value as string;
  const [sheet] = await send("gus", { commandName: "stats" });
  dice = () => 0.9;
  await send("gus", { commandName: "adventure" });

  // Menus from before it began do nothing.
  const [bag] = await send("gus", { menu: "inventory:equip", values: [value] });
  expect(bag?.embeds?.[0].description).toContain("**head**: —");
  expect(ids(bag)).toStrictEqual(["inventory:drop"]);
  const [after] = await send("gus", { menu: ids(sheet)[0], values: ["wisdom"] });
  expect(after?.content).toContain("**Wisdom** 10");
  expect(after?.components).toStrictEqual([]);
});

test("an adventure's buttons are its player's", async () => {
  dice = () => 0.9;
  const shown = (await send("dee", { commandName: "adventure" })).at(-1);
  const [first] = ids(shown);
  expect(first).toMatch(/^adventure:dee:\d+:/);
  const [other] = await send("eve", { button: first });
  expect(other?.content).toContain("your own");
});

test("the leaderboard counts fights, in order of level", async () => {
  // Someone no earlier test has fought.
  const ivy = { getUser: () => ({ id: "ivy", bot: false }) };
  const [challenge] = await send("hal", { commandName: "fight", options: ivy });
  addXp(db, { guildId: "g", userId: "hal" }, xpFor(9));
  await send("ivy", { button: ids(challenge)[0] });
  const [board] = await send("hal", { commandName: "leaderboard" });
  expect(board?.content).toMatch(/1\. <@hal> · \*\*Level 9/);
  // Either may win.
  expect(board?.content).toMatch(/⚔️ 1 · 💀 0/);
  expect(board?.content).toMatch(/⚔️ 0 · 💀 1/);
});

test("a fight is played through Discord", async () => {
  // A monster, which the player moves before.
  dice = () => 0;
  const kim = { guildId: "g", userId: "kim" };
  // Hurt, so that a potion is of use.
  setHealth(db, kim, 40);
  give(db, kim, "potion");
  const [offer] = await send("kim", { commandName: "adventure" });
  const shown = (await send("kim", { button: ids(offer)[1] })).at(-1);
  const [attack, flee, auto, item] = ids(shown);
  expect([attack, flee, auto, item].map((id) => id?.split(":").at(-1))).toStrictEqual([
    "attack",
    "flee",
    "auto",
    "item",
  ]);
  const [other] = await send("eve", { menu: item, values: ["potion"] });
  expect(other?.content).toContain("your own");
  const [used] = await send("kim", { menu: item, values: ["potion"] });
  expect(used?.content).toContain("You use a Health potion");
  // The potion is gone, and spells are still there to cast.
  expect(ids(used)).toHaveLength(4);
  expect(ids(used).at(-1)).toMatch(/:cast$/);
  // The message it came from is a turn old.
  const [late] = await send("kim", { button: attack });
  expect(late?.flags).toBe(MessageFlags.Ephemeral);
});

test("a spell is cast from its menu, and learned from another", async () => {
  dice = () => 0;
  const shown = (await send("sam", { commandName: "adventure" })).at(-1);
  const cast = ids(shown).find((id) => id.endsWith(":cast"));
  const [after] = await send("sam", { menu: cast, values: ["0"] });
  expect(after?.content).toContain("You cast SPARK");

  const ivy = { guildId: "g", userId: "ivy" };
  addXp(db, ivy, xpFor(3));
  await send("ivy", { commandName: "stats" });
  await send("ivy", { menu: "stats:spend:ivy", values: ["wisdom"] });
  await send("ivy", { menu: "stats:spend:ivy", values: ["wisdom"] });
  const scroll = { ...ivy, slot: "scroll", rarity: "common", name: "ZAP" } as const;
  const spell = { kind: "bolt", power: 15 } as const;
  db.insert(items)
    .values({ ...scroll, description: "A ZAP!", attack: 0, defence: 0, spell })
    .run();
  const [book] = await send("ivy", { commandName: "spells" });
  expect(ids(book)).toStrictEqual(["spells:learn"]);
  const value = book?.components?.[0].components[0].options[0].value as string;
  const [learned] = await send("ivy", { menu: "spells:learn", values: [value] });
  expect(learned?.embeds?.[0].description).toContain("**ZAP**");
  expect(ids(learned)).toStrictEqual(["spells:forget"]);
});

test("a potion is used from the inventory", async () => {
  const lou = { guildId: "g", userId: "lou" };
  setHealth(db, lou, 10);
  give(db, lou, "potion");
  const [bag] = await send("lou", { commandName: "inventory" });
  expect(bag?.embeds?.[0].description).toContain("Health potion ×1");
  const [drunk] = await send("lou", { button: ids(bag)[0] });
  expect(drunk?.embeds?.[0].title).toContain("Health 60/100");
  expect(drunk?.components).toStrictEqual([]);
});

test("a hurt player is offered a rest before setting off", async () => {
  dice = () => 0;
  const ned = { guildId: "g", userId: "ned" };
  setHealth(db, ned, 40);
  const [offer] = await send("ned", { commandName: "adventure" });
  expect(offer?.content).toContain("40/100");
  const [rested, hurt] = ids(offer);
  expect(hurt).toBeDefined();
  const [other] = await send("eve", { button: rested });
  expect(other?.flags).toBe(MessageFlags.Ephemeral);
  const replies = await send("ned", { button: rested });
  expect(replies.at(-1)?.content).toContain("100/100");
});

test("whoever dies is offered a rest, which leaves the story up", async () => {
  dice = () => 0;
  const ora = { guildId: "g", userId: "ora" };
  const shown = (await send("ora", { commandName: "adventure" })).at(-1);
  setHealth(db, ora, 1);
  // The monster's hit is taken from the fight's own count.
  db.$client.exec("UPDATE runs SET battle = json_set(battle, '$.hp', 1) WHERE userId = 'ora'");
  // Attacks, and the monster hits back.
  const [died] = await send("ora", { button: ids(shown)[0] });
  expect(died?.content).toContain("You died");
  const [rest] = ids(died);
  const [rested] = await send("ora", { button: rest });
  expect(rested?.flags).toBe(MessageFlags.Ephemeral);
  expect(rested?.content).toContain("100/100");
});

test("the shop sells to its owner, and buys back", async () => {
  const mo = { guildId: "g", userId: "mo" };
  addGold(db, mo, 5000);
  const [waiting] = await send("mo", { commandName: "shop" });
  expect(ids(waiting)).toHaveLength(3);
  const [first] = ids(waiting);
  const [other] = await send("eve", { button: first });
  expect(other?.flags).toBe(MessageFlags.Ephemeral);
  const [bought] = await send("mo", { button: first });
  expect(bought?.content).toContain("You bought");
  expect(ids(bought)).toHaveLength(2);
  const [again] = await send("mo", { button: first });
  expect(again?.flags).toBe(MessageFlags.Ephemeral);
  const [counter] = await send("mo", { commandName: "sell" });
  const value = counter?.components?.[0].components[0].options[0].value as string;
  const [sold] = await send("mo", { menu: ids(counter)[0], values: [value] });
  expect(sold?.content).toContain("You sold");
  expect(sold?.components).toStrictEqual([]);
});

/** Where a thread's messages go, and the message it is opened under. */
function threaded() {
  const posted: Sent[] = [];
  const thread = {
    send: async (message: Sent) => void posted.push(message),
    members: { add: async () => {} },
  };
  return { posted, message: { startThread: async () => thread } };
}

const inThread = { isThread: () => true, sendTyping: async () => {} };

test("an adventure has a thread, where each choice leaves the last in place", async () => {
  // A treasureless first encounter: an obstacle, which this roll then passes.
  dice = () => 0.6;
  const { posted, message } = threaded();
  const replies = await send("tia", { commandName: "adventure", message });
  expect(replies.at(-1)?.content).toBe("<@tia> sets off on an adventure.");
  expect(ids(replies.at(-1))).toStrictEqual([]);
  const [choice] = ids(posted[0]);

  dice = () => 0;
  const [left, next] = await send("tia", { button: choice, channel: inThread });
  expect(left).toStrictEqual({ components: [] });
  expect(next?.content).toContain("It works!");
  expect(ids(next)).toHaveLength(2);
});

test("without a thread, an adventure is one message", async () => {
  dice = () => 0.6;
  const message = { startThread: async () => Promise.reject(new Error("Missing Permissions")) };
  const replies = await send("uma", { commandName: "adventure", message });
  expect(ids(replies.at(-1))).toHaveLength(3);
});

test("a restart answers whoever is waiting, and gives buttons back", async () => {
  const writing = Promise.withResolvers<string>();
  const slow = { ...game, models: { ...stub, complete: () => writing.promise } };
  const row = { type: 1, components: [] };
  const sent: Sent[] = [];
  const record = async (message: Sent) => void sent.push(message);
  const asking = handle(
    {
      user: { id: "ann" },
      guildId: "g",
      isButton: () => false,
      isStringSelectMenu: () => false,
      isChatInputCommand: () => true,
      commandName: "ask",
      options: { getString: () => "why?" },
      deferReply: async () => {},
      editReply: record,
    } as unknown as Interaction,
    slow,
  );
  const pressing = handle(
    {
      user: { id: "dan" },
      guildId: "g",
      isButton: () => true,
      isStringSelectMenu: () => false,
      isChatInputCommand: () => false,
      // Setting off, which has writing to wait for.
      customId: encode({ name: "embark", player: "dan", rest: false }),
      message: { content: "before", components: [{ toJSON: () => row }] },
      update: async () => {},
      editReply: record,
      channel: null,
    } as unknown as Interaction,
    slow,
  );
  await new Promise((resolve) => setImmediate(resolve));
  await abandon();
  expect(sent).toStrictEqual([
    { content: expect.stringContaining("restarted") },
    { content: expect.stringMatching(/^before\n\n.*restarted/), components: [row] },
  ]);
  // Too late to be shown.
  writing.resolve("done");
  await Promise.all([asking, pressing]);
  expect(sent).toHaveLength(2);
});
