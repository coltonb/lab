// Every command, button and menu, and how long it took: one that never shows up
// here didn't reach the bot.
import type { Interaction } from "discord.js";

import { failed, log } from "#/src/log.ts";
import { interactionAge, interactions, interactionSeconds } from "#/src/metrics.ts";

/** What was used, without the IDs in a button's or menu's. */
function nameOf(interaction: Interaction): string {
  if (interaction.isChatInputCommand()) return `/${interaction.commandName}`;
  if (!interaction.isMessageComponent()) return "other";
  const [kind, ...rest] = interaction.customId.split(":");
  if (kind === "adventure") return `adventure:${rest.at(-1)}`;
  return `${kind}:${rest[0]}`;
}

export async function observe(interaction: Interaction, handle: () => Promise<void>) {
  const began = Date.now();
  const name = nameOf(interaction);
  const age = began - interaction.createdTimestamp;
  let ok = true;
  try {
    await handle();
  } catch (error) {
    ok = false;
    failed(name, error);
  } finally {
    const ms = Date.now() - began;
    interactions.inc({ name, ok: String(ok) });
    interactionSeconds.observe({ name }, ms / 1000);
    interactionAge.observe(Math.max(0, age) / 1000);
    const { guildId, user } = interaction;
    log("interaction", { name, guildId, userId: user.id, ageMs: age, ms, ok });
  }
}
