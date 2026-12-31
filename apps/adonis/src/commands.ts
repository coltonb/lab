import { type Interaction, MessageFlags, SlashCommandBuilder } from "discord.js";

import { ask, questionLimit } from "./ask.ts";
import type { Db } from "./db/open.ts";
import { gameCommands, handleButton, handleCommand, handleMenu } from "./rpg/commands.ts";

export const commands = [
  new SlashCommandBuilder().setName("ping").setDescription("Check that Adonis is awake"),
  new SlashCommandBuilder()
    .setName("ask")
    .setDescription("Ask Adonis's very small brain something")
    .addStringOption((option) =>
      option
        .setName("question")
        .setDescription("What to ask")
        .setMaxLength(questionLimit)
        .setRequired(true),
    ),
  ...gameCommands,
];

export async function handle(interaction: Interaction, db: Db): Promise<void> {
  if (interaction.isButton()) return handleButton(interaction, db);
  if (interaction.isStringSelectMenu()) return handleMenu(interaction, db);
  if (!interaction.isChatInputCommand()) return;
  if (gameCommands.some(({ name }) => name === interaction.commandName)) {
    return handleCommand(interaction, db);
  }
  if (interaction.commandName === "ping") {
    await interaction.reply({
      content: "Pong!",
      flags: MessageFlags.Ephemeral,
    });
  }
  if (interaction.commandName === "ask") {
    // The model takes longer than the 3 seconds Discord waits for a reply.
    await interaction.deferReply();
    await interaction.editReply({
      content: await ask(interaction.options.getString("question", true)),
      // Anyone can get the model to say @everyone, so nothing in it pings.
      allowedMentions: { parse: [] },
    });
  }
}
