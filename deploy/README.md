# What runs on the VMs

Each VM pulls public `main` every 15 minutes (plus up to 5 minutes of jitter)
and applies only what belongs to it. Nothing connects in to deploy.

| Path | Applied to | Compose project |
| --- | --- | --- |
| `agent/` | both: the poller and its systemd units | none |
| `migrations/` | one-time changes, for both or one | none |
| `tunnel/` | both: `cloudflared` | `lab-tunnel` |
| `hosts/lab/` | the Arm VM | `lab-apps` |
| `hosts/lab-micro/` | the AMD micro VM | `lab-apps` |

The box's name is in `/etc/lab/host`. The poller (`agent/lab-deploy.sh`) keeps a
git tree hash for each of its three parts in `/var/lib/lab-deploy/`. A part is
applied when its hash changes and recorded only once that works, so a failure is
retried at the next run without holding back the other parts. Other commits,
such as docs, change nothing.

## Trust boundary

The poller runs as root. **Anyone who can merge to `main` gets root on both
VMs**, and changes under `deploy/` do **not** wait for the `production`
approval that Terraform does.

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
that CI signs in as, and the public half is `age.recipient`.
A box fetches the key into `/run/lab/age.key` when it needs it, so a replacement
box needs nothing copied to it. Containers are blocked from the instance metadata
service, which is what would let them read it too.

The **age key** workflow manages it, after approval as for Terraform. Run `create`
once Terraform is applied, then commit the public key it prints as
`age.recipient`. `show` prints it again. `rotate` makes a new key; merge its
public key together with every secret encrypted again.

Nothing is encrypted to it yet. See
[the plan](../docs/2026-12-25-encrypted-secrets-plan.md).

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
the run. It stops at the first script that does not exit 0, and moves the record
only once all have, so **every script must be safe to run again**.

- Scripts run as root from the checkout, with `LAB_HOST` set.
- A new box records the commit it was installed from and skips the older ones.
  So **the install and the normal deploy alone must leave a box working**.
- Editing a script only affects boxes that have not passed it. Renaming one runs
  it again.
- Reverting a commit does not undo a migration. Check that a replacement works
  before deleting anything.

## Status

Each run writes `status.json`, which `hello` serves at
`https://lab.<domain>/status/status.json` and
`https://lab-micro.<domain>/status/status.json`. **It is public.**

| Field | Meaning |
| --- | --- |
| `time` | when the last run ended; over 30 minutes old means the box stopped polling |
| `commit` | what is checked out |
| `result` | `ok` or `failed`, for the whole run |
| `parts` | `ok` if that part of the checked out commit is applied |
| `key` | the secrets key: `ok`, `missing`, or `unused` if none is committed |
| `unhealthy` | containers that are unhealthy or restarting |
| `migrated` | the recorded commit; `null` until every migration has succeeded |
| `pending` | migrations still to run: `waiting`, `failed` or `queued` |
| `compose` | Docker Compose version |
| `reboot_required` | Ubuntu has an update that needs a reboot |

Bot Fight Mode may challenge scripts that fetch it, so open it in a browser.

## Failed runs

A run fails if a part cannot be applied, a migration fails, or a container is
unhealthy or restarting. Nothing sends an alert yet
([#25](https://github.com/coltonb/lab/issues/25)).

## Add an app

Add a service to `hosts/<box>/compose.yaml` in a pull request.

- Pin the image as `tag@digest`. `lab` is arm64, `lab-micro` is x86.
- Give it a `healthcheck`. Without one, a crash-looping container can be
  recorded as a successful deploy.
- Set `mem_limit`, and publish ports on `127.0.0.1` only.
- Don't use `network_mode: host`. It gets past the metadata block, so the app
  could read the secrets key.
- Use published images. The deploy does not rebuild a `build:` service when its
  source changes.
- Compose does not notice edits inside a mounted file. Change the service
  definition too, for example a label.
- To give it a hostname, see the `sites` variable (`lab`) or the tunnel
  ingress in `terraform/micro.tf` (`lab-micro`).

Removing a service from the file removes its container.

### Secrets

Keep them in a root-only file on the box, never in the repo:

```sh
sudo install -m 0600 /dev/null /etc/lab/<app>.env
sudoedit /etc/lab/<app>.env
```

and reference it with `env_file: /etc/lab/<app>.env`. Create the file before
merging. Editing it later does not trigger a deploy; see "Apply again" below.

## Install

New VMs run the installer from cloud-init. VMs that already exist need it once,
after this is on `main`. Do `lab-micro` first and check its site before `lab`.
Over SSH:

```sh
git clone https://github.com/coltonb/lab.git
sudo bash lab/deploy/agent/install.sh lab-micro   # on the other box: lab
```

The installer copies the tunnel token from the old `cloudflared` container to
`/etc/cloudflared/token`, then starts the first deploy under systemd, which
carries on if your SSH session drops. The new tunnel starts next to the old one,
and the old one is removed only once the new one is connected. If it never
connects, the old one stays. The old `hello` container holds port 8080, so it is
removed just before the new one starts, and its site is briefly down.

Running the installer again is safe. It refuses to change a box's name.

### Then rotate the tunnel tokens

The old token was on a command line and is still in instance metadata. For each
tunnel, rotate the token in the Cloudflare dashboard, then on its box:

```sh
read -rs TOKEN   # paste the new token, then Enter
printf %s "$TOKEN" | sudo install -o 65532 -g 65532 -m 0400 /dev/stdin /etc/cloudflared/token
unset TOKEN
sudo docker restart lab-tunnel-cloudflared-1
```

## Status and logs

See [Status](#status) first. Logs are still only on the box:

```sh
systemctl status lab-deploy            # "failed" if the last run failed
systemctl list-timers lab-deploy.timer
journalctl -u lab-deploy
sudo docker compose -p lab-apps ps
sudo docker compose -p lab-tunnel logs
```

Deploy now instead of waiting: `sudo systemctl start lab-deploy`.

Apply again although nothing changed on `main` (`apps`, `tunnel` or `agent`):

```sh
sudo rm /var/lib/lab-deploy/apps
sudo systemctl start lab-deploy
```

## Roll back

Revert the commit on `main`. The boxes pick it up at the next run. This also
works when a bad change took a tunnel down, because the boxes pull directly from
GitHub.

The exception is a change to `agent/` that stops the poller itself from working.
Revert it, then on each box update the clone and run the installer again.
