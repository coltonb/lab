import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, test } from "vitest";

import { open } from "../src/db/open.ts";

const app = join(import.meta.dirname, "..");
const real = join(app, "drizzle");

/** A directory holding a copy of the migrations. */
function copy() {
  const dir = mkdtempSync(join(tmpdir(), "adonis-"));
  cpSync(real, join(dir, "drizzle"), { recursive: true });
  return { dir, migrations: join(dir, "drizzle"), path: join(dir, "adonis.db") };
}

function add(migrations: string, name: string, sql: string) {
  mkdirSync(join(migrations, name));
  writeFileSync(join(migrations, name, "migration.sql"), sql);
}

const counts = (client: DatabaseSync) =>
  Object.fromEntries(
    ["players", "items", "runs", "fight_rewards"].map((table) => [
      table,
      client.prepare(`SELECT count(*) AS n FROM ${table}`).get()?.n,
    ]),
  );

test("the migrations match the schema", () => {
  const { dir, migrations } = copy();
  const out = execFileSync(
    "pnpm",
    [
      "exec",
      "drizzle-kit",
      "generate",
      "--dialect",
      "sqlite",
      "--schema",
      "./src/db/schema.ts",
    ].concat("--out", migrations),
    { cwd: app, encoding: "utf8" },
  );
  expect(readdirSync(migrations), `${dir}: ${out}`).toStrictEqual(readdirSync(real));
}, 30_000);

// Add a row here for each new table, and leave the old rows be: they stand for
// what the bot already holds.
test("no migration loses rows", () => {
  const { migrations, path } = copy();
  const [first] = readdirSync(migrations).toSorted();
  const before = mkdtempSync(join(tmpdir(), "adonis-first-"));
  cpSync(join(migrations, first ?? ""), join(before, first ?? ""), { recursive: true });
  open(path, before).$client.close();

  const client = new DatabaseSync(path);
  client.exec(readFileSync(join(import.meta.dirname, "fixtures/seed.sql"), "utf8"));
  const seeded = counts(client);
  client.close();

  const db = open(path, migrations);
  expect(counts(db.$client)).toStrictEqual(seeded);
  db.$client.close();
});

test("rebuilding a table keeps what points at it, after a backup", () => {
  const { migrations, path } = copy();
  const db = open(path, migrations);
  db.$client.exec(readFileSync(join(import.meta.dirname, "fixtures/seed.sql"), "utf8"));
  // Newer than the first migration, which the seed is written for.
  db.$client.exec("INSERT INTO consumables VALUES ('g', 'u', 'potion', 1)");
  db.$client.exec(
    "INSERT INTO shops (guildId, userId, stockedAt, offers) VALUES ('g', 'u', 1, '[]')",
  );
  db.$client.exec(
    "INSERT INTO learned_spells VALUES (1, 'g', 'u', 'common', 'ZAP', 'A ZAP!', '{}')",
  );
  db.$client.close();

  // As drizzle-kit writes it, to change a column of players.
  add(
    migrations,
    "99990101000000_rebuild",
    [
      "PRAGMA foreign_keys=OFF;",
      "CREATE TABLE `__new_players` (`guildId` text NOT NULL, `userId` text NOT NULL, `xp` integer DEFAULT 1 NOT NULL, `spent` text DEFAULT '{}' NOT NULL, `wishedAt` integer DEFAULT 0 NOT NULL, `gold` integer DEFAULT 0 NOT NULL, `adventures` integer DEFAULT 0 NOT NULL, `kills` integer DEFAULT 0 NOT NULL, `deaths` integer DEFAULT 0 NOT NULL, `damage` integer DEFAULT 0 NOT NULL, `restedAt` integer DEFAULT 0 NOT NULL, `manaSpent` integer DEFAULT 0 NOT NULL, PRIMARY KEY(`guildId`, `userId`));",
      "INSERT INTO `__new_players` SELECT * FROM `players`;",
      "DROP TABLE `players`;",
      "ALTER TABLE `__new_players` RENAME TO `players`;",
      "PRAGMA foreign_keys=ON;",
    ].join("--> statement-breakpoint\n"),
  );
  const migrated = open(path, migrations);
  expect(counts(migrated.$client)).toMatchObject({ players: 1, items: 1, runs: 1 });
  expect(migrated.$client.prepare("SELECT count FROM consumables").get()?.count).toBe(1);
  expect(migrated.$client.prepare("SELECT count(*) AS n FROM shops").get()?.n).toBe(1);
  expect(migrated.$client.prepare("SELECT count(*) AS n FROM learned_spells").get()?.n).toBe(1);
  migrated.$client.close();

  const backup = new DatabaseSync(`${path}.before-migration`, { readOnly: true });
  expect(counts(backup)).toMatchObject({ players: 1, items: 1 });
  backup.close();
});
