# adonis

A Discord bot in TypeScript. It is a member of the repo's `pnpm` workspace, so
its lock file is at the root.

## Configuration

| Variable        | Value                                                                                          |
| --------------- | ---------------------------------------------------------------------------------------------- |
| `DISCORD_TOKEN` | the bot token from the [Discord developer portal](https://discord.com/developers/applications) |

Invite the bot to a server with the `bot` and `applications.commands` scopes. It
needs no privileged intents. `/ping` checks that it is awake.

`/ask` is answered by a very small model, the `llm` service in
[`lab`'s compose file](../../deploy/hosts/lab/compose.yaml). It is for fun: expect
it to be wrong.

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
