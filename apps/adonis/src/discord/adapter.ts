// Discord's slash commands, buttons and menus, as the bot's commands and replies.
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  type ChatInputCommandInteraction,
  type Interaction,
  InteractionContextType,
  MessageFlags,
  SlashCommandBuilder,
  StringSelectMenuBuilder,
} from "discord.js";

import { questionLimit } from "../ask.ts";
import { perform } from "../commands.ts";
import type { Game } from "../game.ts";
import { type Button, type Command, type Control, fill, type Reply } from "../protocol.ts";
import { wishLimit } from "../rpg/wishes.ts";
import { decode, encode } from "./ids.ts";

const command = (name: string, description: string) =>
  new SlashCommandBuilder().setName(name).setDescription(description);

const inServer = (name: string, description: string) =>
  command(name, description).setContexts(InteractionContextType.Guild);

const ask = command("ask", "Ask Adonis's very small brain something");
ask.addStringOption((option) =>
  option
    .setName("question")
    .setDescription("What to ask")
    .setMaxLength(questionLimit)
    .setRequired(true),
);

const fight = inServer("fight", "Fight someone to the death");
fight.addUserOption((option) =>
  option.setName("opponent").setDescription("Who to fight").setRequired(true),
);

const wish = inServer("wish", "Ask for something, at your own risk");
wish.addStringOption((option) =>
  option
    .setName("wish")
    .setDescription("What you want: gear, health, gold or experience")
    .setMaxLength(wishLimit)
    .setRequired(true),
);

export const commands = [
  command("ping", "Check that Adonis is awake"),
  ask,
  inServer("stats", "Your level, XP, health and ability scores"),
  inServer("inventory", "What you have, and equip or drop it"),
  inServer("adventure", "Go looking for trouble"),
  inServer("rest", "Heal to full, at most hourly"),
  fight,
  wish,
  inServer("shop", "Gear for your level, restocked at most hourly"),
  inServer("sell", "Sell what is in your pack"),
  inServer("leaderboard", "The server's best, by level"),
];

function slash(interaction: ChatInputCommandInteraction): Command | undefined {
  const { commandName: name, options } = interaction;
  switch (name) {
    case "ping":
    case "stats":
    case "inventory":
    case "adventure":
    case "rest":
    case "shop":
    case "sell":
    case "leaderboard":
      return { name };
    case "ask":
      return { name, question: options.getString("question", true) };
    case "wish":
      return { name, wish: options.getString("wish", true) };
    case "fight": {
      const user = options.getUser("opponent", true);
      return { name, opponent: user.id, bot: user.bot };
    }
    default:
      return undefined;
  }
}

const styles: Record<Button["tone"], ButtonStyle> = {
  primary: ButtonStyle.Primary,
  secondary: ButtonStyle.Secondary,
  danger: ButtonStyle.Danger,
  success: ButtonStyle.Success,
};

function component(control: Control) {
  const id = encode(control.command);
  if ("options" in control) {
    return new StringSelectMenuBuilder()
      .setCustomId(id)
      .setPlaceholder(control.placeholder)
      .addOptions(
        control.options.map(({ label, description, value }) => ({
          label: label.slice(0, 100),
          value,
          ...(description === undefined ? {} : { description: description.slice(0, 100) }),
        })),
      );
  }
  const button = new ButtonBuilder()
    .setCustomId(id)
    .setLabel(control.label)
    .setStyle(styles[control.tone]);
  return control.disabled === undefined ? button : button.setDisabled(control.disabled);
}

/** A reply as a Discord message, cut to Discord's limits. */
function message({ text, title, controls, notify }: Reply) {
  const shown = fill(text, {
    mention: (userId) => `<@${userId}>`,
    // Discord shows this as a time from now.
    when: (seconds) => `<t:${seconds}:R>`,
  });
  // Given when empty too, which takes old controls off an edited message.
  const components = controls.map((row) =>
    new ActionRowBuilder<ButtonBuilder | StringSelectMenuBuilder>()
      .addComponents(...row.map(component))
      .toJSON(),
  );
  if (title !== undefined) {
    return { embeds: [{ title, description: shown.slice(0, 4096) }], components };
  }
  return {
    content: shown.slice(0, 2000),
    components,
    // Anyone can get a model to say @everyone, so nothing pings but who must.
    allowedMentions: notify ? { users: [notify] } : { parse: [] },
  };
}

export async function handle(interaction: Interaction, game: Game): Promise<void> {
  const pressed = interaction.isButton() || interaction.isStringSelectMenu();
  if (!pressed && !interaction.isChatInputCommand()) return;
  const asked = pressed
    ? decode(
        interaction.customId,
        interaction.isStringSelectMenu() ? interaction.values[0] : undefined,
      )
    : slash(interaction);
  if (!asked) return;

  let waited = false;
  const { guildId, user } = interaction;
  await perform(game, { guildId, userId: user.id }, asked, {
    // Discord gives up on a reply after 3 seconds.
    wait: async () => {
      waited = true;
      // Takes the buttons away meanwhile.
      if (pressed) await interaction.update({ content: "⏳ Hold on…", components: [] });
      else await interaction.deferReply();
    },
    show: async (reply) => {
      const shown = message(reply);
      if (waited) await interaction.editReply(shown);
      else if (reply.private) {
        await interaction.reply({ ...shown, flags: MessageFlags.Ephemeral });
      } else if (pressed) await interaction.update(shown);
      else await interaction.reply(shown);
    },
  });
}
