# Add or remove an app

The VMs pick up the change within about 20 minutes of merging.

## Before you start

A published image. `lab` is arm64, `lab-micro` is x86.

## Steps

1. Add a service to `deploy/hosts/<box>/compose.yaml`:
   - Pin the image as `tag@digest`.
   - Give it a `healthcheck`. Without one, a crash-looping container can be
     recorded as a successful deploy.
   - Set `mem_limit`, and publish ports on `127.0.0.1` only.
   - Don't use `network_mode: host`. It gets past the metadata block, so the
     app could read the secrets key.
   - Don't use `build:`. The deploy does not rebuild when the source changes.
2. For a hostname, add to the `sites` variable (`lab`) or the tunnel ingress in
   `terraform/micro.tf` (`lab-micro`).
3. Merge. Changes under `deploy/` need no approval.

To remove an app, delete its service. To update one, change its `tag@digest`.
Compose does not notice edits inside a mounted file, so change the service too,
for example a label.

### Secrets

Secrets in git are not finished ([#27](https://github.com/coltonb/lab/issues/27),
[plan](../adrs/2026-12-25-encrypted-secrets-plan.md)). Until then a secret is a
root-only file on the VM, referenced with `env_file: /etc/lab/<app>.env` and
created over [SSH](ssh.md) **before** merging. If the file is missing, no app on
that VM deploys, unless the `env_file` has `required: false`, as adonis's does.
Then the app starts without it, so it must exit when a secret is missing.

## Verify

The app works, for example at its hostname, and the VM's
[status](check-vms.md) is `ok`.

## If it fails

[Roll back](roll-back.md).
