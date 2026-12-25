# Reconciling hand-made state on the VMs: plan

Status: [step 1](#the-discord-token) is implemented: the status file and the
migration runner. No migration exists yet. Tracked in
[#29](https://github.com/coltonb/lab/issues/29), with the Discord token in
[#27](https://github.com/coltonb/lab/issues/27) and alerts and logs in
[#25](https://github.com/coltonb/lab/issues/25).

The owner has no SSH, so anything left on a box by hand, or by an older version
of this repo, has to be changed or removed by the box itself, from `main`, and
the owner has to be able to see that it happened.

## What is left over

| State | Where | What is known | Action |
| --- | --- | --- | --- |
| `/etc/lab/adonis.env`, placed by hand | `lab` | Holds the token in use | Rotate, encrypt, remove ([below](#the-discord-token)) |
| Containers from the first cloud-init (`cloudflared`, `hello`) | both | Each tunnel has one connector on the pinned version, so the old `cloudflared` looks gone. `hello` not checked | Confirm, then delete `is_legacy` and the token copy in `install.sh` |
| Original tunnel tokens | both | Were on a command line and in instance metadata. Rotating them is documented as an SSH job; not known if it was done | Needs its own migration; see [Open questions](#open-questions) |
| SSH: Access apps, tunnel routes, public key on each box | Cloudflare, both | The Access apps exist | Owner decides whether to remove it |
| Whatever the first cloud-init installed | both | Terraform ignores later cloud-init changes. The Compose version is unknown, and so is whether a reboot is pending | Report both in the status file |

Settings made once by hand in OCI, GitHub and Cloudflare are bootstrap, not box
state, and are not covered.

Docs that still tell the owner to use SSH:

- `deploy/README.md`: "Secrets", "Install", "Then rotate the tunnel tokens",
  "Status and logs" and "Roll back".
- `docs/2026-12-24-setup.md`: the "SSH" section and the key pair step.
- `docs/2026-12-25-encrypted-secrets-plan.md`: confirming step 1 "on both
  boxes", `systemctl start` when rotating, and keeping the tunnel token by hand
  because it "lets you reach a box".

Update each in the change that replaces what it describes.

Two related problems:

- **A replaced `lab` would not come up** while adonis's `env_file` was required,
  as the file only exists because someone made it. When it is missing, Compose
  refuses the whole project, the web server included (tried with Compose 5.8.1). Step 1
  makes it optional.
- **A change that stops the poller cannot be fixed from git.** `bash -n` only
  catches syntax errors, and the documented fix is SSH. The box would have to be
  replaced, which `prevent_destroy` blocks until Terraform is changed. Test
  poller changes end to end with stubs before merging, and see
  [Open questions](#open-questions).

## Tracking: migrations from a recorded commit

Each cleanup is a migration: a script that changes a box once.

```
deploy/migrations/all/2026-12-26-name.sh    both boxes
deploy/migrations/lab/2026-12-26-name.sh    one box
```

Each box keeps the commit it has migrated to in `/var/lib/lab-deploy/migrated`.
After applying, the poller runs the scripts added between that commit and the
fetched `main`, for its own box, in file name order, each with a time limit:

```sh
git diff --no-renames --diff-filter=A --name-only "$migrated" HEAD -- \
  deploy/migrations/all "deploy/migrations/$host"
```

The checkout is shallow, so fetch `$migrated` by its sha if it is missing. The
diff between two such commits was tried locally.

| Exit status | Meaning |
| --- | --- |
| 0 | Done |
| 75 | Waiting: a precondition does not hold yet |
| other | Failed; the run fails |

The run stops at the first script that does not exit 0. The record moves to the
fetched commit only when all of them have, so the next run starts again from the
first. So every script must be safe to re-run, and a waiting or failed one holds
back those after it.

Where a box starts:

- **A new box** records the commit it was installed from, and so skips every
  migration. `install.sh` writes it before the first deploy, only when not
  updating and only on a box that has never deployed.
- **The existing boxes** have no record and have deployed before. With no record
  the poller runs every migration, by diffing from the empty tree. It must not
  treat them as new.

This rests on one rule: the install and the normal deploy alone must leave a box
in a good state. Anything a box needs cannot come only from a migration. Today
`adonis.env` breaks the rule.

A new file is a new migration, and so is a renamed one. Editing a script changes
nothing on a box that has passed it, but does fix one that is still pending. A
script can be deleted once both boxes have passed it; a box that was off the
whole time misses it, and replacing that box covers it.

Reverting a commit does not undo what a migration did. One that deletes
something must first check that the replacement works.

Migrations are for one-time changes. Anything that has to be held in place
continuously belongs in the normal deploy.

## Seeing progress without SSH

Each run writes `status.json`, and `nginx` (until now the `hello` service) serves it from a read-only mount of
`/var/lib/lab-deploy/public/`. The owner opens
`https://lab.<domain>/status/status.json` or
`https://lab-micro.<domain>/status/status.json`
on the phone. It needs no new account, secret or Terraform change.

```json
{
  "time": "2026-12-26T10:15:04Z",
  "commit": "<sha fetched>",
  "result": "failed",
  "parts": { "agent": "ok", "tunnel": "ok", "apps": "failed" },
  "key": "ok",
  "unhealthy": ["lab-apps-adonis-1"],
  "migrated": "<sha>",
  "pending": { "2026-12-26-remove-adonis-env": "waiting" },
  "compose": "2.40.3",
  "reboot_required": false
}
```

- **It is public.** Write only these fields, never log lines or error text.
- A `time` more than about 30 minutes old means the box has stopped polling.
- Write it on every exit, failures included, and rename it into place.
- A compose file that does not load leaves the running `nginx` alone. A box
  whose `nginx` never started serves nothing, which is itself the signal.
- Bot Fight Mode challenges automated clients, so don't expect GitHub Actions or
  an agent session to read it (not tested). Paste or screenshot it into a
  session.

This shows state when you look. It does not alert, and it has no logs. Both stay
with #25. A push from the box fits better than polling it from outside, for
example a dead-man's switch whose ping URL is a secret in git. It could send the
same JSON.

## Encrypting from a phone

Add an **encrypt** workflow, so the value only ever goes into a GitHub secret:

1. The owner adds the value in the phone browser as `VALUE`, a secret of a new
   `encrypt` environment limited to `main`, with the owner as required reviewer.
2. The workflow checks that `deploy/age.recipient` matches the variable
   `AGE_RECIPIENT`, which the owner set in that environment. It checks that the
   value is one line, pipes it into `age`, and prints the ciphertext in base64.
3. The owner gives the run to Claude, which decodes the ciphertext into the
   `.age` file in a pull request. The ciphertext is going to be public anyway.
4. The owner deletes the `VALUE` secret.

GitHub sees the plaintext. It already holds the OCI and Cloudflare credentials.
An app on the phone that runs age 1.3 or later would avoid that, but which works
depends on the phone and none was tried.

## The Discord token

In this order, one pull request per step:

1. **Status and runner.** Add the status file, the `nginx` mount, the migration
   runner with no migrations, the record in `install.sh`, and `required: false`
   on the current `env_file`.
2. **Check from the phone.** Both boxes report `"key": "ok"`, and `lab` reports
   Compose 2.40.3 or later, which `format: raw` needs. Stop here if not.
3. **Tooling.** The encrypt workflow and the CI checks from the secrets plan.
4. **Rotate.** Reset the token in Discord, encrypt it, then merge in one pull
   request: the `.age` file, adonis reading `/etc/lab/env/adonis.env`, and the
   migration below. The bot is down from the reset until the deploy.
5. **Retire.** Once `lab` has passed the migration, delete it, and delete
   `is_legacy` if the status shows both boxes healthy.

The migration, as `deploy/migrations/lab/<date>-remove-adonis-env.sh`:

- Done if `/etc/lab/adonis.env` does not exist.
- Waiting unless the current `apps` tree applied, `/etc/lab/env/adonis.env` is
  not empty, and the adonis container is `healthy`. The old token stops working
  at the reset, so a healthy bot is using the new one.
- Otherwise delete the old file.

Roll forward after this. Reverting step 4 points adonis back at a file that is
gone.

## Not verified

- Anything on the boxes, including that either has the key.
- The status file and migration runner were tested with real git, bash and uv
  and a stand-in for docker, not under systemd or on a box.
- The encrypt workflow is a design, not code.

## Open questions

1. **Keep SSH at all?** If nobody holds the private key, it is only attack
   surface. Removing the key from existing boxes would be a migration, as
   Terraform ignores metadata changes.
2. **How should a new tunnel token reach an existing box?** It could be an
   encrypted secret that a migration writes to `/etc/cloudflared/token`, or the box
   could read it from OCI Vault, filled by Terraform. A bad token cuts the
   tunnel and with it the status file, but not polling.
3. **How does a box recover from a broken poller?** One option is for the
   installer to keep the previous copy, and a second small unit to restore it
   after repeated failures. The other is to accept replacing the box, and make
   sure that works.
