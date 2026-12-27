import assert from "node:assert/strict";
import { test } from "node:test";
import { type Interaction, MessageFlags } from "discord.js";

import { commands, handle } from "../src/commands.ts";

/** An interaction that records what was replied. */
function interaction(commandName: string | undefined) {
  const replies: unknown[] = [];
  const fake = {
    isChatInputCommand: () => commandName !== undefined,
    commandName,
    reply: async (reply: unknown) => void replies.push(reply),
  };
  return { interaction: fake as unknown as Interaction, replies };
}

test("ping is answered, to the asker only", async () => {
  const ping = interaction("ping");
  await handle(ping.interaction);
  assert.deepEqual(ping.replies, [{ content: "Pong!", flags: MessageFlags.Ephemeral }]);
});

test("anything else is left alone", async () => {
  for (const name of ["unknown", undefined]) {
    const other = interaction(name);
    await handle(other.interaction);
    assert.deepEqual(other.replies, []);
  }
});

test("every command listed is answered", async () => {
  for (const command of commands) {
    const listed = interaction(command.name);
    await handle(listed.interaction);
    assert.equal(listed.replies.length, 1, command.name);
  }
});
