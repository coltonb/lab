# Security hardening

This change hardens the Terraform workflow, removes direct inbound SSH, and
moves VM service configuration into version-controlled Docker Compose and
systemd files with a repeatable reconciliation script.

## Changes

- Pin GitHub Actions to reviewed commit SHAs and disable checkout credential
  persistence.
- Keep PR validation credential-free and grant the workflow only
  `contents: read`.
- Generate one Terraform plan and apply that exact plan. Keep the saved plan on
  the ephemeral runner because it can contain sensitive values.
- Configure SSH through a Cloudflare Tunnel hostname protected by a
  Cloudflare Access policy restricted to `SSH_ACCESS_EMAIL`. Remove direct
  inbound SSH and the admin source-CIDR variable. Keep VM-side SSH public-key
  authentication.
- Store the tunnel token in a UID 65532-owned `0400` file and mount it
  read-only into cloudflared.
- Define cloudflared and nginx in `terraform/compose.yaml`, with versioned
  image tags, restricted container privileges, and bounded nginx resources.
- Keep cloud-init focused on first-boot prerequisites and temporary tunnel
  bootstrap. It no longer embeds the Compose project or systemd unit.
- Use `terraform/reconcile-compose.sh` as a repeatable reconciliation command
  to install the checked-in Compose/systemd configuration and converge
  services. Deployments are deliberately initiated by an operator over the
  existing Cloudflare Access SSH path; GitHub receives no VM SSH credential.
- Protect the AMD micro VM from Terraform destruction, matching the Arm VM.
- Fail with a useful precondition message if the AMD micro shape is unavailable
  in every availability domain.

## Important residual risks and operational notes

- Terraform state and OCI instance metadata still contain the tunnel token
  because Terraform renders it into cloud-init user data. Keep the state
  bucket private, enable versioning, and restrict read access. Anyone with
  the token can run that tunnel; rotate it if you suspect exposure.
- Existing instances have `ignore_changes = [metadata]`. Terraform will not
  update their user data. Use the checked-in reconciliation script to migrate
  or update their running services; do not replace VMs just to apply cloud-init
  changes.
- Version tags reduce accidental floating updates but are not immutable.
  Resolve and review multi-architecture image digests, then update them
  deliberately.
- The HTTP hostnames routed through Cloudflare Tunnel are intentionally public.
  Cloudflare Tunnel provides connectivity, not visitor authentication.
- The current zone WAF resource manages the zone's custom ruleset. Review
  existing dashboard-managed rules before applying changes to that ruleset.
- The budget alert is notification-only, not a hard spending limit.
- A saved Terraform plan can contain sensitive values. Do not publish it as a
  build artifact or commit it.
