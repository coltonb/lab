# adonis

A Discord bot in TypeScript. This directory is self-contained: it has its own
dependencies and Dockerfile, and uses nothing else in the repo.

## Configuration

| Variable        | Value                                                                                          |
| --------------- | ---------------------------------------------------------------------------------------------- |
| `DISCORD_TOKEN` | the bot token from the [Discord developer portal](https://discord.com/developers/applications) |

Invite the bot to a server with the `bot` and `applications.commands` scopes. It
needs no privileged intents. `/ping` checks that it is awake.

## Run locally

Use a separate test bot: the bot replaces its global commands when it starts.

```sh
docker build -t adonis .
docker run --rm -e DISCORD_TOKEN adonis
```

## Release

Merging a change in this directory to `main` publishes an arm64 image to
`ghcr.io/coltonb/adonis`. The workflow run's summary shows the `tag@digest` to
pin in the compose file.
