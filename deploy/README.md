# VM deployment

This directory contains the runtime configuration and the small pull-based
deployment mechanism used by the lab VMs. It is deliberately separate from
`terraform/`: Terraform provisions infrastructure; these files reconcile
what runs inside an already-provisioned VM.

## Files

- `compose.yaml`: cloudflared and nginx service definitions. Both images are
  pinned to multi-platform OCI index digests so ARM64 and AMD64 select their
  matching architecture-specific image while resolving to immutable content.
- `lab-compose.service`: systemd unit that starts/stops the Compose project.
- `reconcile-compose.sh`: idempotent host-side reconciliation of Compose and
  systemd configuration. It requires the tunnel token to have been provisioned
  already; it does not recover or migrate secrets.
- `install-git-deployer.sh`: one-time bootstrap for a VM, including migration
  of the tunnel token and cleanup of legacy standalone containers when needed.
- `lab-git-deploy.sh`: fetches public `main`, applies a changed revision,
  and records the commit only after reconciliation succeeds.
- `lab-git-deploy.service` and `lab-git-deploy.timer`: systemd oneshot and
  calendar timer for periodic checks.

## Deployment behavior

Each VM checks the public `main` branch on a 15-minute calendar cadence, with
up to five minutes of randomized delay to avoid synchronized requests. It also
checks shortly after boot. The timer is persistent, so a missed calendar run
is caught after the VM returns. This is a normal Git fetch over HTTPS, not a
GitHub API polling loop; the two VMs together average about eight scheduled
checks per hour, plus boot/retry checks.

When a new commit is found, the VM checks out that exact commit and runs
`reconcile-compose.sh`. The last-applied marker is written only after the
reconciliation succeeds. A failed deployment therefore retries on the next
scheduled check. The deploy script is installed under `/usr/local/sbin` and
refreshes itself from the checked-out revision.

## Fresh VMs

Cloud-init installs Docker, Compose, and Git, writes the tunnel token directly
to `/etc/cloudflared/token`, clones this public repository, and runs
`install-git-deployer.sh`. It does not start containers itself. The installer
sets up the pull deployer, and the reconciler starts the services from
`compose.yaml`. No GitHub credential is required on the VM.

## Existing VMs: one-time migration

Terraform intentionally ignores existing instance metadata, so cloud-init
will not be replayed on existing instances. From a checkout on each VM, run:

```sh
sudo bash ./deploy/install-git-deployer.sh
```

If the token file is already present, the installer preserves it. Otherwise,
it extracts the token from the legacy `cloudflared` container and writes it
once with owner UID/GID 65532 and mode 0400. If neither source is available,
installation stops with an actionable error; provision the token before
retrying. The installer also removes old standalone `cloudflared` and
`hello` containers so Compose can take ownership. It skips containers already
managed by Compose, making a repeat installer run safe. The ongoing reconciler
never attempts token migration or removes containers directly.

The installer enables the periodic deployment timer before its first deploy,
so a failed initial reconciliation is retried automatically.

After this one-time setup, merging to `main` is sufficient for normal
deployments; no manual SSH or `git pull` is needed.

## Trust boundary

The deployer runs as root because it manages Docker and systemd. Anyone who
can merge code to `main` can therefore execute root-level code on both VMs.
Protect `main` with pull requests and restrict who can approve and merge.
