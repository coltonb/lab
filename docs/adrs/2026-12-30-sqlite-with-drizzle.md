# Keep adonis's data in SQLite, migrated by drizzle

## Context

Adonis's game needs to keep characters and items, and to change their tables
later without losing them. It is one process on one VM.

## Decision

- **SQLite, through `node:sqlite`,** in a file on a volume of the bot's. No
  database server.
- **Drizzle for the schema, queries and migrations.** drizzle-kit writes SQL from
  the schema, which is committed and reviewed, and the bot applies it at startup.
- **Migrate with foreign keys off,** and check them afterwards. To change a
  column, SQLite often needs a table rebuilt, and dropping the old table with
  keys on deletes the rows that point at it. The pragma that drizzle-kit writes
  against this does nothing inside a transaction.

## Alternatives

- **Kysely:** migrations are written by hand, and it needs an adapter for
  `node:sqlite`.
- **dbmate:** plain SQL, but another binary in the image and no typed queries.

## Consequences

- Drizzle is pinned at a release candidate, the first line with a `node:sqlite`
  driver, and `node:sqlite` is itself not yet stable in Node 26. Upgrades may
  need code changes.
- The data lives and dies with the VM's boot volume. There are no backups.
- Migrations are forward only.
