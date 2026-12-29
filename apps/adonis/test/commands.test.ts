import { expect, test, vi } from "vitest";
import { type Interaction, MessageFlags } from "discord.js";

import { commands, handle } from "../src/commands.ts";

/** An interaction that records what was replied. */
function interaction(commandName: string | undefined) {
  const replies: unknown[] = [];
  const fake = {
    isChatInputCommand: () => commandName !== undefined,
    commandName,
    reply: async (reply: unknown) => void replies.push(reply),
    deferReply: async () => {},
    editReply: async (reply: unknown) => void replies.push(reply),
    options: { getString: () => "why?\n@everyone" },
  };
  return { interaction: fake as unknown as Interaction, replies };
}

test("ping is answered, to the asker only", async () => {
  const ping = interaction("ping");
  await handle(ping.interaction);
  expect(ping.replies).toStrictEqual([{ content: "Pong!", flags: MessageFlags.Ephemeral }]);
});

/** The model server's answer, in place of the real one. */
function model(response: () => Response) {
  vi.spyOn(globalThis, "fetch").mockImplementation(async () => response());
  vi.spyOn(console, "error").mockImplementation(() => {});
}

const answering = (content: string) => () => Response.json({ choices: [{ message: { content } }] });

async function asked() {
  const ask = interaction("ask");
  await handle(ask.interaction);
  return ask.replies;
}

test("ask quotes the question and pings nobody", async () => {
  model(answering(" Because. "));
  expect(await asked()).toStrictEqual([
    { content: "> why? @everyone\nBECAUSE.", allowedMentions: { parse: [] } },
  ]);
});

test("ask keeps to Discord's message limit", async () => {
  model(answering("a".repeat(3000)));
  const [reply] = (await asked()) as { content: string }[];
  expect(reply?.content.length).toBe(2000);
});

test("ask answers when the model can't, and again afterwards", async () => {
  model(() => new Response(null, { status: 503 }));
  for (let attempt = 0; attempt < 2; attempt++) {
    const [reply] = (await asked()) as { content: string }[];
    expect(reply?.content ?? "").toMatch(/brain/);
  }
});

test("ask takes one question at a time", async () => {
  model(answering("Because."));
  const [first, second] = (await Promise.all([asked(), asked()])) as { content: string }[][];
  expect(first?.[0]?.content ?? "").toMatch(/BECAUSE/);
  expect(second?.[0]?.content ?? "").toMatch(/one thing at a time/);
});

test("anything else is left alone", async () => {
  for (const name of ["unknown", undefined]) {
    const other = interaction(name);
    await handle(other.interaction);
    expect(other.replies).toStrictEqual([]);
  }
});

test("every command listed is answered", async () => {
  model(answering("Because."));
  for (const command of commands) {
    const listed = interaction(command.name);
    await handle(listed.interaction);
    expect(listed.replies.length, command.name).toBe(1);
  }
});
