# What runs on the VMs

Each VM pulls public `main` every 15 minutes (plus up to 5 minutes of jitter)
and applies only what belongs to it. Nothing connects in to deploy.

| Path | Applied to | Compose project |
| --- | --- | --- |
| `agent/` | both: the poller and its systemd units | none |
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
that CI signs in as. A box fetches it into `/run/lab/age.key` when it needs it,
so a replacement box needs nothing copied to it. Containers are blocked from the
instance metadata service, which is what would let them read it too.

## Failed runs

A run fails if a part cannot be applied, or if a container is unhealthy or
restarting. Nothing sends an alert yet
([#25](https://github.com/coltonb/lab/issues/25)).

## Operations

- [Add or remove an app](../docs/runbooks/add-app.md)
- [Roll back](../docs/runbooks/roll-back.md)
- [Create or rotate the age key](../docs/runbooks/age-key.md)
- [Rotate a tunnel token](../docs/runbooks/rotate-tunnel-token.md)
- [SSH (breakglass)](../docs/runbooks/ssh.md)

New VMs install all of this from cloud-init.
