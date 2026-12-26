# Rotate a VM

Replace a VM with a new one. The last resort, for a VM that is broken or may be
compromised. It costs nothing. Its site is down until the new VM finishes
installing.

It keeps the tunnel token. If the VM was compromised, also
[rotate the token](rotate-tunnel-token.md), the [age key](age-key.md) and every
[secret](add-secret.md).

**Tried on `lab-micro`, not on `lab`.** Do one VM at a time.

- Don't merge a change that runs **terraform** during a rotation: the new run
  cancels it. If that happens, run **rotate vm** again.

- Until the new VM finishes installing, Cloudflare shows error 1033. That is
  normal: don't run the workflow again or change the token.
- Successful run: `lab-micro`, 2026-12-26. The tunnel was connected again about
  13 minutes after the old VM was terminated.

## Before you start

- A GitHub sign-in with access to approve the `production` environment.
- Everything on the VM is lost. Secrets come back from git. The new VM runs none
  of the existing [migrations](../../deploy/README.md#migrations).
- `lab` is an Arm VM. Once terminated, Oracle may have no capacity to give you
  another for a while.

## Steps

1. In GitHub, go to Actions > **rotate vm** > **Run workflow**, choose the `vm`,
   and approve the `production` deployment.
2. The workflow terminates the VM and its boot volume, and creates a new VM with
   Terraform. Its plan must create that one VM and delete nothing, or it stops
   before creating it.

## Verify

- The run succeeds, and its plan lists `create oci_core_instance.<name>` and no
  deletions.
- `https://lab.<your domain>` or `https://lab-micro.<your domain>` loads.
- Its [status](check-vms.md) is `ok`.

## If it fails

- "Out of host capacity": run the workflow again later. Don't move the VM to
  another availability domain: the storage quota only allows the ones in use.
- The run failed after the VM was terminated: run the workflow again with the
  same `vm`. It skips what is already done and creates the VM.
- The workflow succeeds but the site stays down: see [SSH](ssh.md). The new VM
  has a new public IP and host key.
