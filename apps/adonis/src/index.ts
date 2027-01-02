import { writeFileSync } from "node:fs";
import { Client, Events, GatewayIntentBits } from "discord.js";

import { open } from "#/src/db/open.ts";
import { abandon, commands, handle } from "#/src/discord/adapter.ts";
import { observe } from "#/src/discord/observe.ts";
import type { Game } from "#/src/game.ts";
import { failed, log } from "#/src/log.ts";
import { gatewayEvents, gatewayPing, serveMetrics } from "#/src/metrics.ts";
import { models } from "#/src/models.ts";
import { writeAhead } from "#/src/rpg/ahead.ts";

const token = process.env.DISCORD_TOKEN;
if (!token) {
  throw new Error("DISCORD_TOKEN is not set");
}

// Before connecting, so that a failed migration stops the bot here.
const db = open(process.env.ADONIS_DB ?? "adonis.db");
const ahead = writeAhead(models(), () => Math.random(), db);
// So that the first adventure needn't wait.
ahead.refill();

const game: Game = {
  db,
  now: () => Date.now(),
  rng: () => Math.random(),
  models: ahead.models,
  ahead,
};

// For victoriametrics, on the compose network only.
serveMetrics(9464);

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
    if (!client.isReady()) return;
    writeFileSync(heartbeatFile, "");
    // -1 until the first heartbeat.
    if (client.ws.ping >= 0) gatewayPing.set(client.ws.ping / 1000);
  };
  beat();
  setInterval(beat, 15_000);
});

// oxlint-disable-next-line typescript/no-misused-promises
client.on(Events.InteractionCreate, (interaction) =>
  observe(interaction, () => handle(interaction, game)),
);

// Log failed handlers instead of crashing.
client.on(Events.Error, (error) => failed("client", error));

/** A drop in the connection is when presses go missing. */
function gateway(type: string, fields: Record<string, unknown> = {}): void {
  gatewayEvents.inc({ type });
  log("gateway", { type, ...fields });
}
client.on(Events.ShardDisconnect, ({ code }) => gateway("disconnect", { code }));
client.on(Events.ShardReconnecting, () => gateway("reconnecting"));
client.on(Events.ShardResume, (_shard, replayed) => gateway("resume", { replayed }));
client.on(Events.ShardReady, () => gateway("ready"));
client.on(Events.ShardError, (error) => gateway("error", { error: error.message }));
client.on(Events.Invalidated, () => gateway("invalidated"));
client.on(Events.Warn, (message) => gateway("warn", { message }));
client.rest.on("rateLimited", ({ route, retryAfter }) =>
  gateway("rate_limited", { route, retryAfter }),
);

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => {
    // Nothing new, as it wouldn't be finished either.
    client.removeAllListeners(Events.InteractionCreate);
    void abandon()
      .then(() => client.destroy())
      .then(() => process.exit(0));
  });
}

await client.login(token);
