# Security hardening

This change hardens the Terraform deployment workflow, removes direct inbound
SSH, and moves VM service lifecycle from ad-hoc `docker run` commands to
Docker Compose managed by systemd.

## Changes

- Pin GitHub Actions to reviewed commit SHAs and disable checkout credential
  persistence.
- Keep PR validation credential-free and grant the workflow only
  `contents: read`.
- Generate one Terraform plan and apply that exact plan, avoiding a second
  calculation between plan and apply. The saved plan remains on the ephemeral
  runner because Terraform plans can contain sensitive values.
- Configure SSH through a Cloudflare Tunnel hostname protected by a
  Cloudflare Access policy restricted to `SSH_ACCESS_EMAIL`. Remove direct
  inbound SSH and the admin source-CIDR variable. Keep VM-side SSH public-key
  authentication.
- Store the tunnel token in a UID 65532-owned `0400` file and mount it
  read-only into cloudflared. This removes it from Docker command-line
  arguments and container configuration.
- Define cloudflared and nginx in `terraform/compose.yaml`, with versioned
  image tags, restricted container privileges, and bounded nginx resources.
- Use a systemd unit to pull the pinned images and start/stop the Compose
  project at boot and on deliberate restarts.
- Protect the AMD micro VM from Terraform destruction, matching the Arm VM.
- Fail with a useful precondition message if the AMD micro shape is unavailable
  in every availability domain.

## Important residual risks and operational notes

- Terraform state and OCI instance metadata still contain the tunnel token
  because Terraform renders it into cloud-init user data. Keep the state
  bucket private, enable versioning, and restrict read access. Anyone with
  the token can run that tunnel; rotate it if you suspect exposure.
- Existing instances have `ignore_changes = [metadata]`. Terraform will not
  update their user data, and this PR does not automatically migrate their
  running containers to Compose. Follow the documented in-place migration
  steps; do not replace VMs just to apply cloud-init changes.
- Version tags reduce accidental floating updates but are not immutable.
  For stronger supply-chain pinning, resolve and review multi-architecture
  image digests, then update them deliberately.
- Cloudflare Tunnel does not authenticate ordinary web visitors. Any hostname
  intended to be private needs a Cloudflare Access application/policy (or
  equivalent authentication) configured separately.
- The current zone WAF resource manages the zone's custom ruleset. Review
  existing dashboard-managed rules before applying changes to that ruleset.
- The budget alert is notification-only, not a hard spending limit.
- A saved Terraform plan can contain sensitive values. Do not publish it as a
  build artifact or commit it.
