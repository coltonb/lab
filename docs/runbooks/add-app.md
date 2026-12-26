# Add or remove an app

The VMs pick up the change within about 5 minutes of merging.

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

[Add a secret](add-secret.md), and give the service:

```yaml
env_file:
  - path: /etc/lab/env/<app>.env
    format: raw
    required: false
```

The app starts without a missing value, so it must exit when one is missing.

A Python app with dependencies is a member of a `uv` workspace, so that one
`ty check` sees every dependency. The first one creates it: add a root
`pyproject.toml` listing the app in `[tool.uv.workspace]` `members`, commit the
root `uv.lock`, and run `ty check` in `just lint` through
`uv run --locked --all-packages`. Its Dockerfile has to build from the root, to
reach the lock file.

## Verify

The app works, for example at its hostname, and the VM's
[status](check-vms.md) is `ok`.

## If it fails

[Roll back](roll-back.md).
