import { writeFileSync } from "node:fs";
import { Client, Events, GatewayIntentBits } from "discord.js";

import { commands, handle } from "./commands.ts";

const token = process.env.DISCORD_TOKEN;
if (!token) {
  throw new Error("DISCORD_TOKEN is not set");
}

// The Dockerfile's HEALTHCHECK fails once this file stops being updated.
const heartbeatFile = "/tmp/heartbeat";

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

client.on(Events.InteractionCreate, handle);

// Log failed handlers instead of crashing.
client.on(Events.Error, (error) => console.error(error));

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, async () => {
    await client.destroy();
    process.exit(0);
  });
}

await client.login(token);
