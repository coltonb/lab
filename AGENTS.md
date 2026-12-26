# Agent instructions

## Pull requests

PR titles and commit messages follow Conventional Commits, with a lowercase
subject, e.g. `fix(adonis): handle empty replies`.

## Tools

Command-line tools are pinned in `aqua.yaml`; its comments say how to install
and update them.

## Checks

Before every commit, run `just check-changed` and fix what it reports. It lints
your uncommitted and new files and tests the modules they are in. Don't skip the git hook
with `--no-verify`. If `just` isn't installed, install the tools first.

`just lint` checks single files by type, in the root `justfile`; the git hook
runs it. Tests, builds and whole-project checks go in the `test` recipe of the
module's own `justfile`. `just check` runs both, and so does CI: don't add
checks to `ci.yml`.

## Principles

- Spend no money. Use free tiers only.
- Keep this file terse.
- Layout descriptions don't list subfolders.
- In the repo, say "agents", not the name of one.
- The repo and CI logs are public.
- Merging `deploy/` runs it as root on the VMs, without approval.
- The owner develops from a phone. Don't require a local terminal.
- VMs are replaceable. Deploy, migrate and roll back through git only. SSH is
  breakglass, never part of a normal change.
- Fix a broken or compromised VM by rotating it, not by patching it by hand.
- Prefer a GitHub workflow to manual steps. A runbook covers what isn't
  automated yet.
- Finish a feature or leave it out, and file an issue.
- Update the runbooks a change affects. See `docs/AGENTS.md`.
