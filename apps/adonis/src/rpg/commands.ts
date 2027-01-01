// The game's slash commands, buttons and menus.
import {
  ActionRowBuilder,
  type ButtonInteraction,
  ButtonBuilder,
  ButtonStyle,
  type ChatInputCommandInteraction,
  InteractionContextType,
  MessageFlags,
  SlashCommandBuilder,
  StringSelectMenuBuilder,
  type StringSelectMenuInteraction,
} from "discord.js";

import type { Db } from "../db/open.ts";
import { failed } from "../log.ts";
import {
  act,
  actions,
  adventuring,
  boost,
  currentRun,
  start,
  type View,
  view,
} from "./adventure.ts";
import { character, drop, equip, leaders, type Member, respec, spend } from "./character.ts";
import { cannotFight, fight } from "./fight.ts";
import { type Rng, slots, type Stat, statName, stats, xpFor } from "./rules.ts";
import { cannotWish, makeWish, wishLimit } from "./wishes.ts";

const command = (name: string, description: string) =>
  new SlashCommandBuilder()
    .setName(name)
    .setDescription(description)
    .setContexts(InteractionContextType.Guild);

const fightCommand = command("fight", "Fight someone to the death");
fightCommand.addUserOption((option) =>
  option.setName("opponent").setDescription("Who to fight").setRequired(true),
);

const wishCommand = command("wish", "Ask for something, at your own risk");
wishCommand.addStringOption((option) =>
  option
    .setName("wish")
    .setDescription("What you want: gear, health, gold or experience")
    .setMaxLength(wishLimit)
    .setRequired(true),
);

export const gameCommands = [
  command("stats", "Your level, XP, health and ability scores"),
  command("inventory", "What you have, and equip or drop it"),
  command("adventure", "Go looking for trouble"),
  fightCommand,
  wishCommand,
  command("leaderboard", "The server's best, by level"),
];

const now = () => Date.now();
const rng: Rng = Math.random;
const broken = "My brain isn't working right now. Try again later.";
/** How long a challenge to fight stands. */
const challengeLimit = 5 * 60_000;

// Nothing the game says pings anyone but who it must.
const quiet = { parse: [] };

function memberOf(guildId: string | null, userId: string): Member {
  if (!guildId) throw new Error("the game is played in a server");
  return { guildId, userId };
}

export async function handleCommand(interaction: ChatInputCommandInteraction, db: Db) {
  const member = memberOf(interaction.guildId, interaction.user.id);
  switch (interaction.commandName) {
    case "stats":
      await interaction.reply(sheet(db, member));
      break;
    case "leaderboard":
      await interaction.reply({
        content: leaderboard(db, member.guildId),
        allowedMentions: quiet,
      });
      break;
    case "inventory":
      await interaction.reply({ ...inventory(db, member), flags: MessageFlags.Ephemeral });
      break;
    case "adventure": {
      // The model takes longer than the 3 seconds Discord waits for a reply.
      await interaction.deferReply();
      try {
        const shown = await start(db, member, now, rng);
        await interaction.editReply(
          shown ? message(member, shown) : { content: "I'm still writing the last one!" },
        );
      } catch (error) {
        failed("adventure", error);
        await interaction.editReply({ content: broken });
      }
      break;
    }
    case "wish": {
      const why = cannotWish(db, member, now());
      if (why) {
        await interaction.reply({ content: why, flags: MessageFlags.Ephemeral });
        break;
      }
      // The models take longer than the 3 seconds Discord waits for a reply.
      await interaction.deferReply();
      try {
        const words = interaction.options.getString("wish", true);
        const text = await makeWish(db, member, words, now, rng);
        await interaction.editReply({
          content: `<@${member.userId}>\n${text}`,
          allowedMentions: quiet,
        });
      } catch (error) {
        failed("wish", error);
        await interaction.editReply({ content: broken });
      }
      break;
    }
    case "fight": {
      const user = interaction.options.getUser("opponent", true);
      const opponent = memberOf(interaction.guildId, user.id);
      const why = user.bot ? "Bots don't bleed." : cannotFight(db, member, opponent, now());
      if (why) {
        await interaction.reply({
          content: why,
          flags: MessageFlags.Ephemeral,
          allowedMentions: quiet,
        });
        break;
      }
      const id = `${member.userId}:${opponent.userId}:${now() + challengeLimit}`;
      await interaction.reply({
        content: `<@${opponent.userId}>, <@${member.userId}> wants to fight you to the death.`,
        components: [
          row(
            button(`fight:accept:${id}`, "Accept", ButtonStyle.Danger),
            button(`fight:decline:${id}`, "Decline", ButtonStyle.Secondary),
          ),
        ],
        allowedMentions: { users: [opponent.userId] },
      });
    }
  }
}

export async function handleButton(interaction: ButtonInteraction, db: Db) {
  const [kind, ...rest] = interaction.customId.split(":");
  if (kind === "fight") await answerChallenge(interaction, db, rest);
  if (kind === "adventure") await playStep(interaction, db, rest);
  if (kind === "stats") await changeStats(interaction, db, rest);
}

const refuse = (interaction: ButtonInteraction | StringSelectMenuInteraction, content: string) =>
  interaction.reply({ content, flags: MessageFlags.Ephemeral, allowedMentions: quiet });

async function playStep(interaction: ButtonInteraction, db: Db, [userId, step, pressed]: string[]) {
  const action = actions.find((known) => known === pressed);
  if (!action || interaction.user.id !== userId) {
    await refuse(interaction, "Get your own adventure.");
    return;
  }
  const member = memberOf(interaction.guildId, userId);
  const run = currentRun(db, member, now());
  if (!run || run.step !== Number(step)) {
    await refuse(interaction, "That's over. Use /adventure.");
    return;
  }
  // Takes the buttons away while the model writes.
  await interaction.update({ content: "⏳ Hold on…", components: [] });
  try {
    const shown = await act(db, member, run.step, action, now, rng);
    if (shown) await interaction.editReply(message(member, shown));
  } catch (error) {
    failed("step", error);
    // Nothing was saved, so the same choice is there to make again.
    const again = view(db, member, run, now());
    await interaction.editReply(message(member, { ...again, text: `${again.text}\n\n${broken}` }));
  }
}

/** Spends a point, or takes them all back, from the menu and button of /stats. */
async function changeStats(
  interaction: ButtonInteraction | StringSelectMenuInteraction,
  db: Db,
  [change, userId]: string[],
) {
  // Anyone can see the reply, so anyone can press it.
  if (!userId || interaction.user.id !== userId) {
    await refuse(interaction, "Those aren't your stats. Use /stats.");
    return;
  }
  const member = memberOf(interaction.guildId, userId);
  if (!adventuring(db, member, now())) {
    if (change === "reset") respec(db, member);
    const stat = interaction.isStringSelectMenu()
      ? stats.find((known) => known === interaction.values[0])
      : undefined;
    if (change === "spend" && stat) spend(db, member, stat, now());
  }
  // Out on an adventure, this takes the controls off and says why.
  await interaction.update(sheet(db, member));
}

async function answerChallenge(
  interaction: ButtonInteraction,
  db: Db,
  [answer, challengerId, opponentId, until]: string[],
) {
  if (!challengerId || !opponentId || interaction.user.id !== opponentId) {
    await refuse(interaction, "This isn't your fight.");
    return;
  }
  const done = (content: string) =>
    interaction.update({ content, components: [], allowedMentions: quiet });
  if (now() > Number(until)) {
    await done("The challenge has lapsed.");
    return;
  }
  if (answer !== "accept") {
    await done(`<@${opponentId}> backs away.`);
    return;
  }
  const challenger = memberOf(interaction.guildId, challengerId);
  const opponent = memberOf(interaction.guildId, opponentId);
  // Nothing is awaited between the check and the fight, so it happens once.
  const why = cannotFight(db, challenger, opponent, now());
  if (why) {
    await refuse(interaction, why);
    return;
  }
  await done(fight(db, challenger, opponent, now(), rng));
}

export async function handleMenu(interaction: StringSelectMenuInteraction, db: Db) {
  const [kind, ...rest] = interaction.customId.split(":");
  if (kind === "stats") {
    await changeStats(interaction, db, rest);
    return;
  }
  const member = memberOf(interaction.guildId, interaction.user.id);
  const id = Number(interaction.values[0]);
  // The menus are on a reply that only its owner sees.
  if (interaction.customId === "inventory:equip") {
    // The menu may be from before the adventure began.
    if (!adventuring(db, member, now())) equip(db, member, id);
  } else if (interaction.customId === "inventory:drop") drop(db, member, id);
  else return;
  await interaction.update(inventory(db, member));
}

const row = <T extends ButtonBuilder | StringSelectMenuBuilder>(...parts: T[]) =>
  new ActionRowBuilder<T>().addComponents(...parts).toJSON();

const button = (id: string, label: string, style: ButtonStyle) =>
  new ButtonBuilder().setCustomId(id).setLabel(label).setStyle(style);

function message({ userId }: Member, { text, step, buttons }: View) {
  // An obstacle's options each need the whole width to be read.
  const rows = buttons.map(({ action, label }) =>
    button(
      `adventure:${userId}:${step}:${action}`,
      label,
      action === "stop" ? ButtonStyle.Secondary : ButtonStyle.Primary,
    ),
  );
  return {
    content: `<@${userId}>\n${text}`.slice(0, 2000),
    components: rows.map((part) => row(part)),
    allowedMentions: quiet,
  };
}

function leaderboard(db: Db, guildId: string): string {
  // Lines, not a table: Discord shows no names inside a code block.
  const lines = leaders(db, guildId).map(
    (player, place) =>
      `${place + 1}. <@${player.userId}> · **Level ${player.level}** · ` +
      `🗺️ ${player.adventures} · ⚔️ ${player.kills} · 💀 ${player.deaths} · 💰 ${player.gold}`,
  );
  if (!lines.length) return "Nobody has played yet.";
  return ["🏆 **Leaderboard**", "🗺️ adventures · ⚔️ player kills · 💀 deaths · 💰 gold", ...lines]
    .join("\n")
    .slice(0, 2000);
}

/** What a score does besides swaying obstacles, which no one would guess. */
const raises: Partial<Record<Stat, string>> = {
  strength: "Raises attack",
  dexterity: "Raises defence",
  constitution: "Raises max health",
};

function sheet(db: Db, member: Member) {
  // First, as it ends a run left too long, which can raise the level.
  const out = adventuring(db, member, now());
  const me = character(db, member, now());
  // Not from health, which stops at 0 while more can be lost.
  const minutes = Math.ceil(Math.max(0, me.fullAt - now()) / 60_000);
  const spent = Object.values(me.spent).some((points) => points > 0);
  const lines = [
    `<@${member.userId}>`,
    `**Level** ${me.level}`,
    `**XP** ${me.xp} (${xpFor(me.level + 1) - me.xp} to level ${me.level + 1})`,
    `**Gold** ${me.gold}`,
    `**Health** ${me.health}/${me.maxHealth}${minutes > 0 ? ` (full in ${minutes} min)` : ""}`,
    `**Attack** ${me.attack} · **Defence** ${me.defence}`,
    ...stats.map((stat) => `**${statName(stat)}** ${me.abilities[stat]}`),
  ];
  if (me.points > 0) lines.push(`**Points to spend** ${me.points}`);
  if (out && (me.points > 0 || spent)) lines.push("Points stay put while you're adventuring.");

  const components = [];
  if (!out && me.points > 0) {
    components.push(
      row(
        new StringSelectMenuBuilder()
          .setCustomId(`stats:spend:${member.userId}`)
          // The count changes the menu, so that the same score can be picked again.
          .setPlaceholder(`Spend a point (${me.points} left)…`)
          .addOptions(
            stats.map((stat) => ({
              label: statName(stat),
              value: stat,
              ...(raises[stat] ? { description: raises[stat] } : {}),
            })),
          ),
      ),
    );
  }
  if (!out && spent) {
    components.push(
      row(button(`stats:reset:${member.userId}`, "Reset points", ButtonStyle.Secondary)),
    );
  }
  return { content: lines.join("\n"), components, allowedMentions: quiet };
}

function inventory(db: Db, member: Member) {
  const out = adventuring(db, member, now());
  const me = character(db, member, now());
  const line = (item: (typeof me.pack)[number]) =>
    `${item.name} (${item.rarity}, +${item.attack}/+${item.defence}${boost(item)})`;
  const worn = slots.map((slot) => {
    const item = me.equipped.find((equipped) => equipped.slot === slot);
    return `**${slot}**: ${item ? line(item) : "—"}`;
  });
  const carried = me.pack.map((item) => `${line(item)} · ${item.slot}`);
  const menu = (action: "equip" | "drop") =>
    row(
      new StringSelectMenuBuilder()
        .setCustomId(`inventory:${action}`)
        .setPlaceholder(action === "equip" ? "Equip…" : "Drop for good…")
        .addOptions(
          me.pack.map((item) => ({
            label: `${item.slot} +${item.attack}/+${item.defence}${boost(item)} ${item.name}`.slice(
              0,
              100,
            ),
            description: item.description.slice(0, 100),
            value: String(item.id),
          })),
        ),
    );
  return {
    embeds: [
      {
        title: `Attack ${me.attack} · Defence ${me.defence} · Health ${me.health}/${me.maxHealth}`,
        description: [
          ...worn,
          "",
          "**Pack**",
          ...(carried.length ? carried : ["Empty."]),
          ...(out ? ["", "You can't change equipment while adventuring."] : []),
        ]
          .join("\n")
          .slice(0, 4096),
      },
    ],
    components: me.pack.length ? [...(out ? [] : [menu("equip")]), menu("drop")] : [],
  };
}
