// `pnpm run play` plays the game without Discord: see the README.
import { join } from "node:path";
import { createInterface } from "node:readline";
import { parseArgs } from "node:util";

import { models } from "../src/models.ts";
import { help, session } from "./session.ts";
import { stub } from "./stub.ts";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    // The models run by models.yaml, in place of the stub.
    real: { type: "boolean", default: false },
    db: { type: "string", default: join(import.meta.dirname, ".state/game.db") },
  },
});

const play = session(
  values.db,
  values.real
    ? models({
        llm: "http://127.0.0.1:8081",
        kev: "http://127.0.0.1:8082",
        babbler: "http://127.0.0.1:8083",
      })
    : stub,
  (text) => process.stdout.write(`${text}\n`),
);

// One line from the arguments, or else lines from the input until it ends.
if (positionals.length) await play(positionals.join(" "));
else {
  if (process.stdin.isTTY) process.stdout.write(`${help}\n`);
  for await (const line of createInterface({ input: process.stdin })) {
    if (line === "quit") break;
    await play(line);
  }
}
