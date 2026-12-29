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
   - Set `cap_drop: [ALL]`, `security_opt: [no-new-privileges:true]`,
     `read_only: true` and the `logging` settings, as the box's other services do.
     On `lab`, logging to journald is what gets the app into
     [the logs](read-logs.md). `just lint` checks these: see
     `policy/compose.rego`.
   - Don't use `network_mode: host`. It gets past the metadata block, so the
     app could read the secrets key.
   - Don't use `build:`. The deploy does not rebuild when the source changes.
2. For a hostname, add it to the box's `sites` in `terraform/nodes.tf`.
3. Merge.

To remove an app, delete its service. To update one, change its `tag@digest`.
Compose does not notice edits inside a mounted file, so give the service a
`config` label holding the file's hash. `moon run deploy:test` says what it should be.

### Secrets

[Add a secret](add-secret.md), and give the service:

```yaml
env_file:
  - path: /etc/lab/env/<app>.env
    format: raw
    required: false
```

The app starts without a missing value, so it must exit when one is missing.

## Apps with source here

An app's tests, builds and checks are tasks in its `moon.yml`, of which `test`
is the one that `just check` and CI run. It runs for every change until its
`inputs` rule files out. Add the new app to the exclusions of the modules that
don't read it.

A Python app with dependencies is a member of the `uv` workspace: add it to
`members` in the root `pyproject.toml`, run `uv lock`, and run `ty check` in the
`test` task of its `moon.yml`. There is one lock file, at the root, so its
Dockerfile has to build from there.

A Rust app is a member of the Cargo workspace: add it to `members` in the root
`Cargo.toml`, give its `Cargo.toml` `edition.workspace = true`,
`publish.workspace = true` and `[lints] workspace = true`, run
`cargo update --workspace` (which leaves other versions alone), and run
`cargo test --locked` in the `test` task of its `moon.yml`. `just lint` already runs `rustfmt` and Clippy. Its Dockerfile
also builds from the root.

### Images built here

For an app whose source is in this repo, as `adonis` and `sand-server` are, also:

- Allow what its Dockerfile copies in `.dockerignore`.
- Add a build job to `ci.yml`, and to the `needs` of its `required` job.
- Add a workflow that publishes and pins the image, like `adonis.yml`. `just
  lint` says if its `paths` miss something that the Dockerfile copies. It pins
  only an image that a compose file already names, so copy the first
  `tag@digest` from its run's summary.
- Add its Dockerfile's directory to `dependabot.yml`.

A new image's package may be private at first; the VMs can only pull public ones.
An app behind `lab`'s hostname is a `location` in
`deploy/hosts/lab/nginx/default.conf`, in place of a port and step 2.

## Verify

The app works, for example at its hostname, and the VM's
[status](check-vms.md) is `ok`.

## If it fails

[Roll back](roll-back.md).
