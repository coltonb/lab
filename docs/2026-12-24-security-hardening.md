# Security hardening

This change hardens the Terraform workflow, removes direct inbound SSH, and
makes each VM pull and apply the desired service configuration from the public
Git repository.

## Changes

- Pin GitHub Actions to reviewed commit SHAs and disable checkout credential
  persistence.
- Keep PR validation credential-free and grant the workflow only
  \`contents: read\`.
- Generate one Terraform plan and apply that exact plan. Keep the saved plan on
  the ephemeral runner because it can contain sensitive values.
- Configure SSH through a Cloudflare Tunnel hostname protected by a
  Cloudflare Access policy restricted to \`SSH_ACCESS_EMAIL\`. Remove direct
  inbound SSH and the admin source-CIDR variable. Keep VM-side SSH public-key
  authentication.
- Store the tunnel token in a UID 65532-owned \`0400\` file and mount it
  read-only into cloudflared.
- Define cloudflared and nginx in \`terraform/compose.yaml\`, with versioned
  image tags, restricted container privileges, and bounded nginx resources.
- Keep cloud-init focused on first-boot prerequisites and temporary tunnel
  bootstrap; fresh VMs then clone the public repo and install the pull deployer.
- Install a root-owned systemd oneshot service and timer on each VM. The stable
  deploy script fetches \`main\`, checks out the exact commit, invokes the
  Compose reconciler, and records success only after reconciliation. Failures
  retry on the next timer run.
- Keep GitHub Actions out of the VM access path: no SSH private key, GitHub
  deploy key, inbound deployment endpoint, or self-hosted runner is required.
- Protect the AMD micro VM from Terraform destruction, matching the Arm VM.
- Fail with a useful precondition message if the AMD micro shape is unavailable
  in every availability domain.

## Trust boundary and residual risks

- The deployer runs as root to manage Docker and systemd. Anyone who can merge
  code to \`main\` can therefore execute root-level code on both VMs. Protect
  \`main\` with pull requests and restrict who can approve and merge.
- Existing instances have \`ignore_changes = [metadata]\`. Terraform will not
  update their user data. Install the pull deployer once on each existing VM
  over the current Cloudflare Access SSH path; after that, merges deploy
  automatically.
- Terraform state and OCI instance metadata still contain the tunnel token
  because Terraform renders it into cloud-init user data. Keep the state
  bucket private, enable versioning, and restrict read access. Anyone with
  the token can run that tunnel; rotate it if you suspect exposure.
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
