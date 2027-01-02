import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { drizzle } from "drizzle-orm/node-sqlite";
import { migrate } from "drizzle-orm/node-sqlite/migrator";

// Beside src/, here and in the image.
const migrations = join(import.meta.dirname, "../../drizzle");

export type Db = ReturnType<typeof open>;

/** Opens the database, creating it if need be, and applies pending migrations. */
export function open(path: string, migrationsFolder = migrations) {
  // Off while migrating: a migration that rebuilds a table drops the old one,
  // which would cascade to the rows that point at it. The pragma that
  // drizzle-kit writes for this does nothing inside the migration's transaction.
  const client = new DatabaseSync(path, { enableForeignKeyConstraints: false });
  client.exec("PRAGMA journal_mode = WAL");
  if (path !== ":memory:") backUp(client, path, migrationsFolder);
  const db = drizzle({ client });
  migrate(db, { migrationsFolder });
  const broken = client.prepare("PRAGMA foreign_key_check").all();
  if (broken.length > 0) throw new Error(`a migration broke ${broken.length} references`);
  client.exec("PRAGMA foreign_keys = ON");
  return db;
}

/** Copies the database beside itself before migrations change it. */
function backUp(client: DatabaseSync, path: string, migrationsFolder: string): void {
  const table = "__drizzle_migrations";
  // A new database has nothing to keep.
  if (!client.prepare("SELECT 1 FROM sqlite_master WHERE name = ?").get(table)) return;
  const applied = new Set(
    client
      .prepare(`SELECT name FROM ${table}`)
      .all()
      .map((row) => row.name),
  );
  if (readdirSync(migrationsFolder).every((name) => applied.has(name))) return;
  const copy = `${path}.before-migration`;
  if (existsSync(copy)) rmSync(copy);
  client.prepare("VACUUM INTO ?").run(copy);
}
