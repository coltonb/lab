// Discord's slash commands, buttons and menus, as the bot's commands and replies.
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  type ChatInputCommandInteraction,
  type Interaction,
  InteractionContextType,
  type Message,
  MessageFlags,
  SlashCommandBuilder,
  StringSelectMenuBuilder,
  ThreadAutoArchiveDuration,
} from "discord.js";

import { questionLimit } from "#/src/ask.ts";
import { perform } from "#/src/commands.ts";
import type { Game } from "#/src/game.ts";
import { failed } from "#/src/log.ts";
import {
  type Button,
  type Command,
  type Control,
  fill,
  type Reply,
  type Screen,
} from "#/src/protocol.ts";
import { wishLimit } from "#/src/rpg/wishes.ts";
import { decode, encode } from "#/src/discord/ids.ts";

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

const duel = inServer("duel", "Challenge someone to a duel to the death");
duel.addUserOption((option) =>
  option.setName("opponent").setDescription("Who to duel").setRequired(true),
);

const wish = inServer("wish", "Ask for something, at your own risk");
wish.addStringOption((option) =>
  option
    .setName("wish")
    .setDescription("What you want: gear, a spell, health, gold or experience")
    .setMaxLength(wishLimit)
    .setRequired(true),
);

export const commands = [
  command("ping", "Check that Adonis is awake"),
  command("help", "How to play, and the rules"),
  ask,
  inServer("stats", "Your level, XP, health and ability scores"),
  inServer("inventory", "What you have, and equip or drop it"),
  inServer("adventure", "Go looking for trouble"),
  inServer("rest", "Restore health and mana, at most hourly"),
  inServer("spells", "Your spells, and learn scrolls"),
  duel,
  wish,
  inServer("shop", "Gear for your level, restocked at most hourly"),
  inServer("sell", "Sell what is in your pack"),
  inServer("leaderboard", "The server's best, by level"),
];

function slash(interaction: ChatInputCommandInteraction): Command | undefined {
  const { commandName: name, options } = interaction;
  switch (name) {
    case "ping":
    case "help":
    case "stats":
    case "inventory":
    case "adventure":
    case "rest":
    case "shop":
    case "sell":
    case "spells":
    case "leaderboard":
      return { name };
    case "ask":
      return { name, question: options.getString("question", true) };
    case "wish":
      return { name, wish: options.getString("wish", true) };
    case "duel": {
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

const filled = (text: string): string =>
  fill(text, {
    mention: (userId) => `<@${userId}>`,
    // Discord shows this as a time from now.
    when: (seconds) => `<t:${seconds}:R>`,
  });

/** A reply as a Discord message, cut to Discord's limits. */
function message({ text, title, controls, notify }: Reply) {
  const shown = filled(text);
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

/**
 * Moves an adventure into a thread under the reply just sent, so that the channel
 * has one message for it. Without the permissions, it stays where it was.
 */
async function openThread(
  { user }: Interaction,
  sent: Message,
  first: ReturnType<typeof message>,
): Promise<{ url?: string } | undefined> {
  try {
    const thread = await sent.startThread({
      name: `${user.displayName}'s adventure`.slice(0, 100),
      autoArchiveDuration: ThreadAutoArchiveDuration.OneHour,
    });
    const posted = await thread.send(first);
    // Puts it in their sidebar, which the adventure can do without.
    await thread.members.add(user.id).catch((error) => failed("thread", error));
    return { url: posted?.url };
  } catch (error) {
    failed("thread", error);
    return undefined;
  }
}

const restarted = "⚠️ I restarted before I could finish. Try that again.";

// What gives up on each reply still being written.
const unfinished = new Set<() => Promise<unknown>>();

/**
 * Answers whoever is still waiting, as Discord would leave them so for good once
 * the bot stops.
 */
export async function abandon(): Promise<void> {
  const pending = [...unfinished];
  unfinished.clear();
  const edits = await Promise.allSettled(pending.map((giveUp) => giveUp()));
  for (const edit of edits) if (edit.status === "rejected") failed("abandon", edit.reason);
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
  let following = false;
  let abandoned = false;
  // The message as it was pressed, to put back along with its controls.
  const before = pressed
    ? {
        content: interaction.message?.content ?? "",
        components: interaction.message?.components.map((row) => row.toJSON()) ?? [],
      }
    : undefined;
  const giveUp = () => {
    abandoned = true;
    // Nothing was saved, so the same controls work again.
    const content = [before?.content.replace(`\n\n${restarted}`, ""), restarted]
      .filter(Boolean)
      .join("\n\n")
      .slice(0, 2000);
    return interaction.editReply({ ...before, content });
  };
  const { guildId, user, channel } = interaction;
  const screen: Screen = {
    // Discord gives up on a reply after 3 seconds.
    wait: async (options) => {
      waited = true;
      // Only a thread keeps a record: in a channel it would bury the talk.
      following = pressed && options?.follows === true && channel?.isThread() === true;
      if (following && pressed) {
        await interaction.update({ components: [] });
        // Only for show, so the adventure goes on without it.
        if (channel?.isThread()) await channel.sendTyping().catch(() => {});
      } else if (pressed) {
        // Takes the buttons away meanwhile.
        await interaction.update({ content: "⏳ Hold on…", components: [] });
      } else await interaction.deferReply();
      unfinished.add(giveUp);
    },
    show: async (reply) => {
      unfinished.delete(giveUp);
      if (abandoned) return;
      const url = await send(reply);
      if (url) reply.onShown?.(url);
    },
  };
  /** Shows a reply, and says where, if others can go there. */
  const send = async (reply: Reply): Promise<string | undefined> => {
    const shown = message(reply);
    if (following) return (await interaction.followUp(shown))?.url;
    if (waited) {
      const { opening } = reply;
      if (opening === undefined || channel?.isThread()) {
        return (await interaction.editReply(shown))?.url;
      }
      const header = { content: filled(opening), components: [], allowedMentions: { parse: [] } };
      const sent = await interaction.editReply(header);
      const posted = await openThread(interaction, sent, shown);
      // Back to the one message, if there is to be no thread.
      return posted ? posted.url : (await interaction.editReply(shown))?.url;
    }
    if (reply.private) await interaction.reply({ ...shown, flags: MessageFlags.Ephemeral });
    else if (pressed) {
      await interaction.update(shown);
      return interaction.message?.url;
    } else await interaction.reply(shown);
    return undefined;
  };
  try {
    await perform(game, { guildId, userId: user.id }, asked, screen);
  } finally {
    unfinished.delete(giveUp);
  }
}
