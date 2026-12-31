// The game as Discord sees it.
import { type Interaction, MessageFlags } from "discord.js";
import { expect, test, vi } from "vitest";

import { handle } from "../src/commands.ts";
import { open } from "../src/db/open.ts";
import { items } from "../src/db/schema.ts";

const db = open(":memory:");

type Sent = { content?: string; components?: any[]; embeds?: any[]; flags?: number };

/** Plays one interaction, and returns what was sent back. */
async function send(userId: string, what: Record<string, unknown>) {
  const sent: Sent[] = [];
  const record = async (message: Sent) => void sent.push(message);
  await handle(
    {
      guildId: "g",
      user: { id: userId },
      isButton: () => "button" in what,
      isStringSelectMenu: () => "menu" in what,
      isChatInputCommand: () => "commandName" in what,
      customId: what.button ?? what.menu,
      deferReply: async () => {},
      reply: record,
      update: record,
      editReply: record,
      options: { getUser: () => ({ id: "bob", bot: false }) },
      ...what,
    } as unknown as Interaction,
    db,
  );
  return sent;
}

const ids = (message: Sent | undefined): string[] =>
  (message?.components ?? []).flatMap((row) => row.components.map((part: any) => part.custom_id));

test("stats", async () => {
  const [reply] = await send("ann", { commandName: "stats" });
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

test("an adventure's buttons are its player's", async () => {
  vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
    Response.json({ choices: [{ message: { content: "no" } }] }),
  );
  vi.spyOn(Math, "random").mockReturnValue(0.9);
  const [shown] = await send("dee", { commandName: "adventure" });
  const [first] = ids(shown);
  expect(first).toMatch(/^adventure:dee:\d+:/);
  const [other] = await send("eve", { button: first });
  expect(other?.content).toContain("your own");
});
