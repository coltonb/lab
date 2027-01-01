// One JSON line for each thing that happens in the game, so that the logs can be
// queried by field: see docs/runbooks/read-logs.md.
export function log(event: string, fields: Record<string, unknown>): void {
  console.log(JSON.stringify({ event, ...fields }));
}
