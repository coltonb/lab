import { writeFileSync } from "node:fs";
import { Client, Events, GatewayIntentBits } from "discord.js";

import { commands, handle } from "./commands.ts";
import { open } from "./db/open.ts";

const token = process.env.DISCORD_TOKEN;
if (!token) {
  throw new Error("DISCORD_TOKEN is not set");
}

// Before connecting, so that a failed migration stops the bot here.
const db = open(process.env.ADONIS_DB ?? "adonis.db");

// The Dockerfile's HEALTHCHECK fails once this file stops being updated.
const heartbeatFile = "/tmp/heartbeat";

const client = new Client({ intents: [GatewayIntentBits.Guilds] });

// discord.js reports a listener's rejected promise as an Error event, below, so
// async listeners are safe here. `void` would crash the bot instead.
// oxlint-disable-next-line typescript/no-misused-promises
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

// oxlint-disable-next-line typescript/no-misused-promises
client.on(Events.InteractionCreate, (interaction) => handle(interaction, db));

// Log failed handlers instead of crashing.
client.on(Events.Error, (error) => console.error(error));

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => {
    void client.destroy().then(() => process.exit(0));
  });
}

await client.login(token);
