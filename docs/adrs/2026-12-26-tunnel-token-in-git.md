# Keep tunnel tokens in git, encrypted

Status: accepted

## Context

A VM's tunnel token reached it only through cloud-init, so changing it meant
[replacing the VM](../runbooks/rotate-vm.md). Other secrets are already in git,
[encrypted](2026-12-25-encrypted-secrets-plan.md) to a key the VMs hold.

## Decision

Each VM's token is a secret in git, and `cloudflared` takes it over the file
that cloud-init wrote. Rotating a VM is the last resort and keeps the token.

The file stays as a fallback until both VMs have run from git. Then Terraform and
cloud-init can stop delivering it.

## Alternatives

- **Rotate the token by rotating the VM:** nothing secret is added to git, but a
  new token costs a whole VM, and the site is down while it installs.
- **The VM fetches the token from Cloudflare:** it would need a Cloudflare
  credential.

## Consequences

- A token is rotated with a merge, with little downtime. A wrong one can be fixed
  the same way, because the VMs pull from GitHub and not through the tunnel.
- Once the file is gone, a new VM's tunnel will depend on it fetching the age
  key.
- The VMs share the age key, so each can decrypt the other's token.
- After a VM is compromised, the token has to be rotated through git, with the
  age key.
