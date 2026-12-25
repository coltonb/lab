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
- Put VM runtime configuration and deployment scripts in \`deploy/\`, separate
  from Terraform provisioning. The directory has a README describing its
  contents, bootstrap, reconciliation, and trust boundary.
- Pin cloudflared and nginx to reviewed multi-platform OCI index digests. The
  same immutable index reference selects ARM64 or AMD64 child manifests.
- Keep cloud-init focused on first-boot prerequisites and temporary tunnel
  bootstrap; fresh VMs then clone the public repo and install the pull deployer.
- Install a root-owned systemd oneshot service and timer on each VM. The stable
  deploy script fetches \`main\` on a 15-minute calendar cadence with up to five
  minutes of jitter, checks out the exact commit, invokes the Compose
  reconciler, and records success only after reconciliation. Failures retry
  on the next scheduled check.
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
- The HTTP hostnames routed through Cloudflare Tunnel are intentionally public.
  Cloudflare Tunnel provides connectivity, not visitor authentication.
- A saved Terraform plan can contain sensitive values. Do not publish it as a
  build artifact or commit it.
