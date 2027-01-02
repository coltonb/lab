// One JSON line for each thing that happens, so that the logs can be queried by
// field: see docs/runbooks/read-logs.md. Game events are counted too, as metrics
// outlive the logs.
import { gameEvents } from "#/src/metrics.ts";

/** The fields that say what an event was about, and how it went. */
const counted: Record<string, [what: string, outcome: string]> = {
  wish: ["wish", "outcome"],
  choice: ["risk", "success"],
  encounter: ["kind", ""],
  battle: ["mode", "outcome"],
  flee: ["", "success"],
  item: ["item", "where"],
  cast: ["spell", "rarity"],
  learn: ["spell", "rarity"],
  drop: ["item", ""],
  stock: ["", ""],
  purchase: ["rarity", "outcome"],
  sale: ["rarity", ""],
  run_end: ["how", "how"],
  duel: ["", ""],
  model_refusal: ["", ""],
  error: ["where", ""],
};

export function log(event: string, fields: Record<string, unknown>): void {
  console.log(JSON.stringify({ event, ...fields }));
  const labels = counted[event];
  if (!labels) return;
  const [what, outcome] = labels.map((field) => {
    const value = fields[field];
    return typeof value === "string" || typeof value === "boolean" ? String(value) : "";
  });
  gameEvents.inc({ event, what: what ?? "", outcome: outcome ?? "" });
}

/** Logs something that went wrong but was carried on from. */
export function failed(where: string, error: unknown): void {
  const detail = error instanceof Error ? (error.stack ?? error.message) : String(error);
  log("error", { where, error: detail });
}
