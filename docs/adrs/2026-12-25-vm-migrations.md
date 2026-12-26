# Change VM state with migrations from a recorded commit

Status: accepted

## Context

Applying `deploy/` does not reach what was put on a VM by hand, such as
`/etc/lab/adonis.env`. SSH is breakglass only, and the owner works from a phone,
so a box has to make such a change itself, from `main`, and show that it did.

## Decision

- **One-time changes are migrations,** bash scripts under `deploy/migrations/`.
  A box runs those added since the commit it has recorded. A new box records the
  commit it was installed from, so it runs none that are already there.
- **The install and the normal deploy alone must leave a box working.** Anything
  that has to be held in place belongs in the deploy, not in a migration.
- **A Python runner, run by uv, is separate from the bash poller.** A mistake in
  it fails a run without stopping the next poll, which could bring the fix.
- **Each box serves a public `status.json`** of fixed fields, so it can be
  checked from a phone without an account.
- **The boxes are taken to match `main`.** The code that moved them off the first
  cloud-init was removed, not turned into migrations.
- **A poller records its own hash** with each part it applies, so that a new one
  applies every part again. This replaces the `format=2` number in the
  [secrets plan](2026-12-25-encrypted-secrets-plan.md).

See [deploy/README.md](../../deploy/README.md) for how they behave.

## Alternatives

- **Scripts that check the box at every run:** they also catch later drift, but
  every one has to stay correct forever. A recorded commit lets a new box skip
  them.
- **A database migration tool:** none found fits host state.
- **Ansible (`ansible-pull`):** would replace the poller, and still needs run-once
  tracking and a status file. Worth another look if the boxes come to manage
  packages, users or firewall rules.
- **Images (bootc) or NixOS:** remove most host cleanup, but mean rebuilding both
  VMs. Neither was tried.
- **The poller in Python too:** a broken poller cannot be fixed through git, so
  it was left as it is.

## Consequences

- A migration must be safe to run again, and reverting its commit does not undo
  it. A waiting or failed one holds back those after it.
- The status file shows state, not logs, and sends no alert
  ([#25](https://github.com/coltonb/lab/issues/25)). Bot Fight Mode may keep
  scripts from reading it.
- The first use is removing `/etc/lab/adonis.env`
  ([#27](https://github.com/coltonb/lab/issues/27)). Once adonis reads the
  encrypted token, a migration deletes the old file, waiting until the current
  `apps` tree is applied and the bot is healthy.
- Encrypting that token from a phone is proposed, not built: a workflow that
  takes the value from a GitHub environment secret and prints only ciphertext.
