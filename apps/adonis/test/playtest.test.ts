// The play test is played as a person or an agent would, so that it keeps
// working.
import { execFileSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const script = join(import.meta.dirname, "../playtest/play.ts");

test("a game is played a line at a time, across runs", () => {
  const db = join(mkdtempSync(join(tmpdir(), "adonis-")), "game.db");
  const play = (input: string) =>
    execFileSync(process.execPath, [script, "--db", db], { input, encoding: "utf8" });
  expect(play("/fight bob\n")).toContain("[1] Accept");
  expect(play("bob: 1\n")).toContain("your move");
  expect(play("wait 60\n/wish gold\n")).toMatch(/Wish (granted|failed)!/);
});
