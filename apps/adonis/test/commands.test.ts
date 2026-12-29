import assert from "node:assert/strict";
import { test, type TestContext } from "node:test";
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
  assert.deepEqual(ping.replies, [{ content: "Pong!", flags: MessageFlags.Ephemeral }]);
});

/** The model server's answer, in place of the real one. */
function model(t: TestContext, response: () => Response) {
  t.mock.method(globalThis, "fetch", async () => response());
  t.mock.method(console, "error", () => {});
}

const answering = (content: string) => () => Response.json({ choices: [{ message: { content } }] });

async function asked() {
  const ask = interaction("ask");
  await handle(ask.interaction);
  return ask.replies;
}

test("ask quotes the question and pings nobody", async (t) => {
  model(t, answering(" Because. "));
  assert.deepEqual(await asked(), [
    { content: "> why? @everyone\nBECAUSE.", allowedMentions: { parse: [] } },
  ]);
});

test("ask keeps to Discord's message limit", async (t) => {
  model(t, answering("a".repeat(3000)));
  const [reply] = (await asked()) as { content: string }[];
  assert.equal(reply?.content.length, 2000);
});

test("ask answers when the model can't, and again afterwards", async (t) => {
  model(t, () => new Response(null, { status: 503 }));
  for (let attempt = 0; attempt < 2; attempt++) {
    const [reply] = (await asked()) as { content: string }[];
    assert.match(reply?.content ?? "", /brain/);
  }
});

test("ask takes one question at a time", async (t) => {
  model(t, answering("Because."));
  const [first, second] = (await Promise.all([asked(), asked()])) as { content: string }[][];
  assert.match(first?.[0]?.content ?? "", /BECAUSE/);
  assert.match(second?.[0]?.content ?? "", /one thing at a time/);
});

test("anything else is left alone", async () => {
  for (const name of ["unknown", undefined]) {
    const other = interaction(name);
    await handle(other.interaction);
    assert.deepEqual(other.replies, []);
  }
});

test("every command listed is answered", async (t) => {
  model(t, answering("Because."));
  for (const command of commands) {
    const listed = interaction(command.name);
    await handle(listed.interaction);
    assert.equal(listed.replies.length, 1, command.name);
  }
});
