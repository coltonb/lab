// What victoriametrics scrapes. Labels take only values the code knows, never a
// player's ID or words, which would make a series each: the logs hold those.
import { createServer } from "node:http";
import { collectDefaultMetrics, Counter, Gauge, Histogram, Registry } from "prom-client";

export const registry = new Registry();
// The process's memory and CPU, and how far behind the event loop runs.
collectDefaultMetrics({ register: registry });

const registers = [registry];
// Wide, as a press takes milliseconds and a model on a busy box, a minute.
const buckets = [0.01, 0.1, 0.5, 1, 2, 3, 5, 10, 20, 30, 60];

export const interactions = new Counter({
  name: "adonis_interactions_total",
  help: "Commands, buttons and menus handled",
  labelNames: ["name", "ok"],
  registers,
});
export const interactionSeconds = new Histogram({
  name: "adonis_interaction_seconds",
  help: "How long handling one took",
  labelNames: ["name"],
  buckets,
  registers,
});
export const interactionAge = new Histogram({
  name: "adonis_interaction_age_seconds",
  help: "How old one was on arrival: Discord gives up at 3",
  buckets,
  registers,
});
export const modelSeconds = new Histogram({
  name: "adonis_model_seconds",
  help: "How long a model took to answer",
  labelNames: ["model", "ok"],
  buckets,
  registers,
});
export const gameEvents = new Counter({
  name: "adonis_game_events_total",
  help: "What happened in the game, and how it went",
  labelNames: ["event", "what", "outcome"],
  registers,
});
export const gatewayEvents = new Counter({
  name: "adonis_gateway_events_total",
  help: "Trouble and recovery on the connection to Discord",
  labelNames: ["type"],
  registers,
});
export const gatewayPing = new Gauge({
  name: "adonis_gateway_ping_seconds",
  help: "The last heartbeat's round trip to Discord",
  registers,
});

/** Runs a call to a model, and records how long it took and whether it worked. */
export async function timed<T>(
  model: "llm" | "kev",
  call: () => Promise<T>,
  signal?: AbortSignal,
): Promise<T> {
  const stop = modelSeconds.startTimer({ model });
  try {
    const answer = await call();
    stop({ ok: "true" });
    return answer;
  } catch (error) {
    // Hung up on by us, which is no fault of the model's.
    if (!signal?.aborted) stop({ ok: "false" });
    throw error;
  }
}

export function serveMetrics(port: number): void {
  createServer((_request, response) => {
    void registry.metrics().then((text) => {
      response.setHeader("content-type", registry.contentType);
      response.end(text);
    });
  }).listen(port);
}
