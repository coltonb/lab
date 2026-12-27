# What runs on the VMs

Each VM pulls public `main` every 3 minutes (plus a few seconds of jitter)
and applies only what belongs to it. Nothing connects in to deploy.

| Path               | Applied to                             | Compose project |
| ------------------ | -------------------------------------- | --------------- |
| `agent/`           | both: the poller and its systemd units | none            |
| `migrations/`      | one-time changes, for both or one      | none            |
| `tunnel/`          | both: `cloudflared`                    | `lab-tunnel`    |
| `hosts/lab/`       | the Arm VM                             | `lab-apps`      |
| `hosts/lab-micro/` | the AMD micro VM                       | `lab-apps`      |

The box's name is in `/etc/lab/host`. The poller (`agent/lab-deploy.sh`) keeps a
git tree hash for each of its three parts in `/var/lib/lab-deploy/`, with a hash
of the poller, so that a new poller applies every part again. A part is
applied when its hash changes and recorded only once that works, so a failure is
retried at the next run without holding back the other parts. Other commits,
such as docs, change nothing.

## Images

Third-party images are pinned as `tag@digest`, and change only through git. Images
built in this repo run as `latest`, with `pull_policy: always`: the poller pulls
them at every run and recreates a container whose image has changed. So merging an
app's source deploys it. `images` in the [status](#status) says which commit each
one was built from.

## Reboots

`unattended-upgrades` installs updates but does not reboot. `lab-reboot.timer`
reboots each box at 09:00 UTC on Tuesdays, only if `/var/run/reboot-required`
exists. It waits for a poller run in progress. Both boxes reboot at the same
time, so both apps are down together for a few minutes.

## Trust boundary

The poller runs as root. **Anyone who can merge to `main` gets root on both
VMs.** Nothing asks for approval after the merge.

The [images built here](#images) are a second way in: whoever can push their
`latest` tag runs code in that app's container, with its secrets, and that
includes a workflow on any branch of this repo that asks for `packages: write`.

## Tools

The installer puts the tools in `agent/aqua.yaml` in `/usr/local/bin`, checked
against `agent/aqua-checksums.json` and, where a release has one, its GitHub
build attestation. aqua itself is pinned in `agent/install-aqua.sh` and lives in
`/opt/lab/aqua`. The OCI CLI is a Python package, so uv installs it in
`/opt/lab/oci-cli` from `agent/oci-cli/requirements.txt`, which has a hash for
every package. To change its version, edit `requirements.in` and run, in that
directory:

```sh
uv pip compile --generate-hashes --universal --python-version 3.12 requirements.in -o requirements.txt
```

If a download or check fails, `lab-deploy` shows as failed and
retries; apps and the tunnel still deploy.

## Secrets key

All boxes share one age key. The private half is a secret in OCI Vault that these
VMs may read with their own identity (`terraform/kms.tf`), as can the OCI user
that CI signs in as. A box fetches it into `/run/lab/age.key` when it needs it,
so a replacement box needs nothing copied to it. Containers are blocked from the
instance metadata service, which is what would let them read it too.

## Tunnel token

`hosts/<box>/secrets/tunnel/TUNNEL_TOKEN.age` is the box's tunnel token, so
`tunnel` can't be the name of an app. It is the only way a box gets one, so a new
box has no tunnel until it has fetched the [age key](#secrets-key). See
[rotate a tunnel token](../docs/runbooks/rotate-tunnel-token.md).

## Migrations

A migration is a bash script that changes a box once, for state that applying the
parts does not reach, such as a file left by hand.

```
migrations/all/2026-12-26-name.sh    both boxes
migrations/lab/2026-12-26-name.sh    one box
```

After applying, `agent/runner.py` runs the scripts added since the commit in
`/var/lib/lab-deploy/migrated`, in file name order, each for at most 5 minutes.
Exit 0 means done, 75 means waiting for a precondition, and anything else fails
the run. So does waiting for more than a day. It stops at the first script that does not exit 0, and moves the record
only once all have, so **every script must be safe to run again**.

- Scripts run as root from the checkout, with `LAB_HOST` set.
- A new box records the commit it was installed from and skips the older ones.
  So **the install and the normal deploy alone must leave a box working**.
- Editing a script only affects boxes that have not passed it. Renaming one runs
  it again.
- Delete a script once every box's `migrated` commit is past it.
- Reverting a commit does not undo a migration. Check that a replacement works
  before deleting anything.

## Status

Each run writes `status.json`, which `nginx` serves at
`https://lab.<domain>/status/status.json` and
`https://lab-micro.<domain>/status/status.json`. **It is public.**

| Field             | Meaning                                                                    |
| ----------------- | -------------------------------------------------------------------------- |
| `time`            | when the last run ended; over 10 minutes old means the box stopped polling |
| `commit`          | what is checked out                                                        |
| `result`          | `ok` or `failed`, for the whole run                                        |
| `parts`           | `ok` if that part of the checked out commit is applied                     |
| `key`             | the secrets key: `ok`, `missing`, or `unused` if none is committed         |
| `images`          | the commit that each running image built here comes from                   |
| `unhealthy`       | containers that are unhealthy or restarting                                |
| `migrated`        | the recorded commit; `null` until every migration has succeeded            |
| `pending`         | migrations still to run: `waiting`, `failed` or `queued`                   |
| `waiting_since`   | when the `waiting` one was first found so                                  |
| `compose`         | Docker Compose version                                                     |
| `reboot_required` | Ubuntu has an update that needs a reboot                                   |

Bot Fight Mode may challenge scripts that fetch it, so open it in a browser.

## Failed runs

A run fails if a part cannot be applied, a migration fails, or a container is
unhealthy or restarting. The poller restarts an unhealthy container, as Docker
only restarts one that exits. The wait between restarts doubles from 3 minutes to
an hour, and starts again once it has stayed healthy. Nothing sends an alert yet
([#25](https://github.com/coltonb/lab/issues/25)).

## Operations

- [Add or remove an app](../docs/runbooks/add-app.md)
- [Check on the VMs](../docs/runbooks/check-vms.md)
- [Roll back](../docs/runbooks/roll-back.md)
- [Rotate a tunnel token](../docs/runbooks/rotate-tunnel-token.md)
- [Rotate a VM](../docs/runbooks/rotate-vm.md)
- [Create or rotate the age key](../docs/runbooks/age-key.md)
- [SSH (breakglass)](../docs/runbooks/ssh.md)

New VMs install all of this from cloud-init.
