# adonis

A Discord bot in TypeScript. It is a member of the repo's `pnpm` workspace, so
its lock file is at the root.

## Configuration

| Variable        | Value                                                                                          |
| --------------- | ---------------------------------------------------------------------------------------------- |
| `DISCORD_TOKEN` | the bot token from the [Discord developer portal](https://discord.com/developers/applications) |

Invite the bot to a server with the `bot` and `applications.commands` scopes. It
needs no privileged intents. Adventures get a thread each if the bot may create
public threads and send messages in them, and otherwise stay in one message.
`/ping` checks that it is awake,
and `/help` links to the game's wiki.

`/ask` is answered by a very small model, the `llm` service in
[`lab`'s compose file](../../deploy/hosts/lab/compose.yaml). It is for fun: expect
it to be wrong.

## Game

A small RPG, played in a server. Each server has its own characters. Players read
the rules in [the wiki](https://lab-pages.coltonb.net/adonis/), whose source is
[in the site](../github-pages/src/adonis/index.md).

| Command        | Does                                                                 |
| -------------- | -------------------------------------------------------------------- |
| `/leaderboard` | the server's best by level, with adventures, kills, deaths and gold  |
| `/stats`       | level, XP, gold, ability scores and health, shown to you alone       |
| `/inventory`   | what is worn, in Old School RuneScape's slots, and potions           |
| `/adventure`   | loot, monsters and obstacles: stop to keep the haul, die and lose it |
| `/duel`        | a fight to the death, once the other accepts; the loser is reset     |
| `/rest`        | restores health and mana; once an hour                               |
| `/spells`      | spells known and scrolls carried: learn or forget                    |
| `/wish`        | gear, health, gold or XP by asking for it, or a mishap; once an hour |
| `/shop`        | gear for your level to buy, restocked at most hourly                 |
| `/sell`        | sells what is in your pack, for more with Charisma                   |

Gold is won on adventures, and kept or lost with the rest of the haul.

Adonis rants at each visit to the shop and grumbles at each purchase, in lines
written ahead, or stock ones when there are none.

The shop is each player's own. It stocks when asked, and what is on offer stays
for an hour, less what has been bought; after that its buttons do nothing. An
item is worth more the rarer it is and the higher the level it was rolled at,
as players earn more at higher levels. The shop asks that much, and buys back
for a share of it that Charisma raises. Prices are in [`rules.ts`](src/rpg/rules.ts).

Max health comes from Constitution, attack from Strength and defence from
Dexterity, with equipment's attack and defence on top; levels give only points.
Lowering max health, by changing equipment or points, keeps the health lost.
Health doesn't come back with time, only by resting, potions or a wish. Resting
is also offered before and after an adventure to whoever is hurt and can.

Spells are cast from a menu in a monster fight, each taking a turn and costing
mana, which only resting restores. Everyone starts with one bolt; the rest are
learned from scrolls, which drop as loot and are stocked, sold and dropped like
gear. Intelligence strengthens spells, and Wisdom raises max mana. An escape
never fails, so what a better one buys is a lower cost. Wisdom, with no roll, decides whether a
scroll can be read and whether it can be learned. Casting a spell takes the same
Wisdom, as points are free to move and gear to swap. The numbers are in
[`rules.ts`](src/rpg/rules.ts).

A `/duel` is played in turns like a monster fight, with the same blows and spells
([`battle.ts`](src/rpg/battle.ts)). Losing deletes the loser's character, so
nothing gets out of it: there is no fleeing or auto battle, escape spells can't
be cast, and whoever leaves their turn idle dies.
An adventure holds nobody else up, so it waits for good.

A character does one thing at a time: an adventure, a duel, or a
wish or shop stock being written. Until it is over, nothing else starts and
nothing changes them from outside it, so that `/inventory` is no way to heal on
the side. [`activity.ts`](src/rpg/activity.ts) answers what they are doing; ask
it, rather than adding a guard for one activity.

Each option at an obstacle uses one of D&D's ability scores, and a higher score
makes it likelier to work. An option shows a CR: the higher, the harder and the
better paid. Equipment raises them, as do the points each level
gives, which are spent from `/stats` and can be taken back for free.

Monsters are fought a turn at a time: attack, use an item or flee, and the
monster replies. Auto battle, offered before the first move, attacks until one
side is dead. Fleeing uses Dexterity against the monster's CR; getting away
pays nothing and keeps the haul, and failing gives the monster a free hit. The
model writes the monster once, so a turn is
answered at once.

In a thread, each choice leaves the message it was made on in place and posts
what came of it below, so the thread is a log of the adventure. A fight's turns
change one message, as one apiece would bury the rest.

Health potions drop from beaten monsters and can be wished for. They are kept
on death to a monster, and can be drunk from `/inventory` outside a fight. To add another
item, add it to `consumables` in [`rules.ts`](src/rpg/rules.ts).

A wish is sorted into one of a fixed list by `kev`, a
[decision model](https://github.com/jaredpalmer/kev) in the same compose file,
so that words can't change what it gives or how likely it is. Add wishes in
[`wishes.ts`](src/rpg/wishes.ts).

The `llm` service writes all the names, descriptions and options, as they are
needed, which takes it some seconds. So the bot
[writes ahead](src/rpg/ahead.ts) a pool of what adventures and shops may want,
and players wait only when they outpace it. The play test doesn't. The code rolls
everything that counts: see [`rules.ts`](src/rpg/rules.ts).

## Code

The bot takes abstract commands and gives abstract replies, defined in
[`protocol.ts`](src/protocol.ts): who asked for what, what to show, and which
buttons and menus can follow. [`commands.ts`](src/commands.ts) carries them out,
with the game in `src/rpg/`. What the game runs on (database, clock, dice and
models) is passed in as a [`Game`](src/game.ts), so that a test can bring its
own.

Two things use it: [`src/discord/`](src/discord), the bot, and
[`playtest/`](playtest). Nothing else may import from Discord, which lint
checks. This is a directory boundary and not a workspace package, as both are
part of this app and nothing else uses the game.

## Play test

The game without Discord, a line at a time, for a person or an agent. In this
directory:

```sh
pnpm run play                      # then type commands and button numbers
pnpm run play /adventure           # or one line at a time
pnpm run play 1
pnpm run play 'bob: /fight ann'    # as another player
```

The game is kept in `playtest/.state/`, with the events it logged in
`game.db.log`. Delete it to start again, or name another with `--db`.

By default a stub stands in for the models: it writes back what it was asked
for, and grants a wish by the word in it, such as `gold`. Use it to try how the
game works, as the same request always gets the same text. To judge what the
real ones write, which download a few GB the first time, start them from the repo
root, then add `--real`:

```sh
docker compose -f deploy/hosts/lab/compose.yaml -f apps/adonis/playtest/models.yaml up -d --wait llm kev
pnpm --filter adonis run play --real
docker compose -f deploy/hosts/lab/compose.yaml -f apps/adonis/playtest/models.yaml down
```

## Metrics and logs

The bot serves Prometheus metrics to `lab`'s VictoriaMetrics, and logs a line for
each thing that happens. [Read both](../../docs/runbooks/read-logs.md), or open
the `adonis` dashboard there.

## Database

SQLite, in the file that `ADONIS_DB` names, on the `adonis-data` volume. It
survives restarts and deploys, but [rotating the VM](../../docs/runbooks/rotate-vm.md)
deletes it, and nothing backs it up.

To change a table, edit [`schema.ts`](src/db/schema.ts), then in this directory:

```sh
pnpm exec drizzle-kit generate
```

Commit the new folder in `drizzle/`. The bot applies it when it starts, after
copying the database to `adonis.db.before-migration`. Reverting a deploy does not
undo a migration, and the older code must still work: add first, and remove in a
later change. Don't edit or delete a migration that has been merged.

## Run locally

Use a separate test bot: the bot replaces its global commands when it starts.

```sh
docker build -t adonis -f apps/adonis/Dockerfile .   # from the repo root
docker run --rm -e DISCORD_TOKEN adonis
```

`/ask` says its brain isn't working unless the `llm` service is on the same Docker
network.

## Release

Merging a change here or to the workspace files to `main` publishes an arm64
image to `ghcr.io/coltonb/adonis`, and the same workflow then pins it in the
compose file on `main`, which deploys it.
