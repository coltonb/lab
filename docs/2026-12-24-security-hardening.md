# Security hardening

This change hardens the infrastructure bootstrap and deployment workflow.
It removes direct inbound SSH; the Cloudflare Access SSH route is supplied by
PR #2 and must be deployed/configured before relying on remote SSH access.

## Changes

- Pin GitHub Actions to reviewed commit SHAs and disable checkout credential
  persistence.
- Keep PR validation credential-free and grant the workflow only
  `contents: read`.
- Generate one Terraform plan and apply that exact plan, avoiding a second
  calculation between plan and apply. The saved plan remains on the ephemeral
  runner because Terraform plans can contain sensitive values.
- Store the Cloudflare tunnel token in a UID 65532-owned `0400` file and mount it
  read-only into cloudflared. This removes the token from Docker's command-line
  arguments and container configuration.
- Use versioned cloudflared and nginx image tags rather than `latest`.
- Run the nginx container read-only, with bounded memory/CPU/PIDs and only the
  capability needed to bind its container port. Drop all capabilities from
  cloudflared and enable no-new-privileges for both.
- Protect the AMD micro VM from Terraform destruction, matching the Arm VM.
- Remove direct inbound SSH and the admin source-CIDR variable. SSH is intended
  to use the Cloudflare Access tunnel from PR #2; the VM's SSH public-key
  authentication remains enabled.
- Fail with a useful precondition message if the AMD micro shape is unavailable
  in every availability domain.

## Important residual risks and operational notes

- Terraform state and OCI instance metadata still contain the tunnel token
  because Terraform renders it into cloud-init user data. Keep the state
  bucket private, enable versioning, and restrict read access. Anyone with
  the token can run that tunnel; rotate it if you suspect exposure.
- Existing instances have `ignore_changes = [metadata]`. Terraform will not
  update their user data, and this PR does not restart or replace either VM.
  The new cloud-init behavior applies only to a newly created instance.
- Version tags reduce accidental floating updates but are not immutable.
  For stronger supply-chain pinning, resolve and review multi-architecture
  image digests, then update them deliberately.
- Cloudflare Tunnel does not provide visitor authentication. Any hostname
  intended to be private needs a Cloudflare Access application/policy (or
  equivalent authentication) configured separately.
- The current zone WAF resource manages the zone's custom ruleset. Review
  existing dashboard-managed rules before applying changes to that ruleset.
- The budget alert is notification-only, not a hard spending limit.
- A saved Terraform plan can contain sensitive values. Do not publish it as a
  build artifact or commit it.
