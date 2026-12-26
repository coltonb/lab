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

Add new checks to `justfile`, not `ci.yml`; CI runs `just check`.

## Principles

- Spend no money. Use free tiers only.
- Keep this file terse.
- The repo and CI logs are public.
- Merging `deploy/` runs it as root on the VMs, without approval.
- VMs are replaceable and the owner has no SSH. Deploy, migrate and roll back
  through git only.
- Finish a feature or leave it out, and file an issue.
- Update the runbooks a change affects. See `docs/AGENTS.md`.
