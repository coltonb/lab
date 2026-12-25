# Agent instructions

## Pull requests

PR titles and commit messages follow Conventional Commits, with a lowercase
subject, e.g. `fix(adonis): handle empty replies`.

## Tools

Command-line tools are pinned in `aqua.yaml`; its comments say how to install
and update them.

## Checks

Before every commit, run `just check-changed` and fix what it reports. It checks
the areas touched by your uncommitted and new files. Don't skip the git hook
with `--no-verify`. If `just` isn't installed, install the tools first.
