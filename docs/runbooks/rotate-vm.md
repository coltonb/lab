# Rotate a VM

Replace a VM with a new one and give its tunnel a new token. Use it when a VM is
broken, its token may have leaked, or you want a clean one. It costs nothing.
Its site is down from step 2 until the new VM finishes installing.

**Not tried yet.** Do one VM at a time, `lab-micro` first.

## Before you start

- Sign-ins for the Cloudflare dashboard, the OCI console and GitHub.
- Everything on the VM is lost. Secrets come back from git. The new VM runs none
  of the existing [migrations](../../deploy/README.md#migrations).
- `lab` is an Arm VM. Once terminated, Oracle may have no capacity to give you
  another for a while.

## Steps

1. In the Cloudflare dashboard, go to **Networking > Tunnels**, open `lab` or
   `lab-micro`, and under **Tunnel token** select **Rotate token**. If the token
   leaked, also select **Also disconnect existing replicas**, which takes the
   site down at once. You don't need to copy the token.
2. In the OCI console, go to **Compute > Instances**, open the VM and select
   **Terminate**. Select **Permanently delete the attached boot volume**, or it
   keeps using free storage.
3. Wait until the instance shows **Terminated**.
4. In GitHub, run Actions > **terraform** > **Run workflow** and approve it.
   Terraform creates the VM again with the new token.

## Verify

- The workflow succeeds, and its plan creates the instance and destroys nothing.
- `https://lab.<your domain>` or `https://lab-micro.<your domain>` loads.
- Its [status](check-vms.md) is `ok`.

## If it fails

- "Out of host capacity": run the workflow again later. Leave `AD_INDEX` alone,
  because the storage quota only allows the domains the VMs were in.
- The workflow succeeds but the site stays down: see [SSH](ssh.md). The new VM
  has a new public IP and host key.
