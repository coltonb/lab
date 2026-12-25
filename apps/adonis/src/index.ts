import { writeFileSync } from "node:fs";
import {
  Client,
  Events,
  GatewayIntentBits,
  MessageFlags,
  SlashCommandBuilder,
} from "discord.js";

const token = process.env.DISCORD_TOKEN;
if (!token) {
  throw new Error("DISCORD_TOKEN is not set");
}

// The Dockerfile's HEALTHCHECK fails once this file stops being updated.
const heartbeatFile = "/tmp/heartbeat";

const commands = [
  new SlashCommandBuilder()
    .setName("ping")
    .setDescription("Check that Adonis is awake"),
];

const client = new Client({ intents: [GatewayIntentBits.Guilds] });

client.once(Events.ClientReady, async (ready) => {
  // Replaces all of the application's global commands with this list.
  await ready.application.commands.set(commands);
  console.log(`Logged in as ${ready.user.tag}`);

  const beat = () => {
    if (client.isReady()) writeFileSync(heartbeatFile, "");
  };
  beat();
  setInterval(beat, 15_000);
});

client.on(Events.InteractionCreate, async (interaction) => {
  if (!interaction.isChatInputCommand()) return;
  if (interaction.commandName === "ping") {
    await interaction.reply({
      content: "Pong!",
      flags: MessageFlags.Ephemeral,
    });
  }
});

// Log failed handlers instead of crashing.
client.on(Events.Error, (error) => console.error(error));

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, async () => {
    await client.destroy();
    process.exit(0);
  });
}

await client.login(token);
