# adonis

A Discord bot in TypeScript. It is a member of the repo's `pnpm` workspace, so
its lock file is at the root.

## Configuration

| Variable        | Value                                                                                          |
| --------------- | ---------------------------------------------------------------------------------------------- |
| `DISCORD_TOKEN` | the bot token from the [Discord developer portal](https://discord.com/developers/applications) |

Invite the bot to a server with the `bot` and `applications.commands` scopes. It
needs no privileged intents. `/ping` checks that it is awake.

## Run locally

Use a separate test bot: the bot replaces its global commands when it starts.

```sh
docker build -t adonis -f apps/adonis/Dockerfile .   # from the repo root
docker run --rm -e DISCORD_TOKEN adonis
```

## Release

Merging a change here or to the workspace files to `main` publishes an arm64
image to `ghcr.io/coltonb/adonis`, and opens a pull request that pins it in the
compose file. Merging that one deploys it.
