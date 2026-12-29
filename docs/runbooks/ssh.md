# SSH into a VM (breakglass)

Only for what can't be seen or fixed through git. Try the
[status page](check-vms.md) first. Anything you change by hand is
lost when the VM is replaced.

## Before you start

The private key for `SSH_PUBLIC_KEY`. Access is off until you enable one of:

- **Cloudflare Access:** in **Zero Trust**, choose a team name and the Free plan,
  and add the **One-time PIN** identity provider. Give the Cloudflare token
  **Account > Access: Apps and Policies > Edit**. Add the `SSH_ACCESS_EMAIL`
  secret, which also lets that
  address [read the logs](read-logs.md). Connecting needs
  [`cloudflared`](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/downloads/).
- **Direct, when a tunnel is down:** set the `ADMIN_SSH_CIDR` secret to your IP
  as `x.x.x.x/32`. This opens port 22 to it on both VMs.

Then run Actions > **terraform** > **Run workflow**.

## Steps

1. Through Cloudflare, add to `~/.ssh/config`, with your domain:

   ```
   Host ssh-lab.example.com ssh-lab-micro.example.com
     User ubuntu
     ProxyCommand cloudflared access ssh --hostname %h
   ```

   and `ssh` to `ssh-lab` (Arm VM) or `ssh-lab-micro` (micro VM). Directly,
   `ssh ubuntu@<public IP>`, with the IP from the OCI console.

2. Look around:

   ```sh
   systemctl status lab-deploy            # "failed" if the last run failed
   journalctl -u lab-deploy
   sudo docker compose -p lab-apps ps
   sudo docker compose -p lab-tunnel logs
   ```

3. To deploy now, `sudo systemctl start lab-deploy`. To apply a part again
   (`apps`, `tunnel` or `agent`) although `main` has not changed, first
   `sudo rm /var/lib/lab-deploy/<part>`.

## Verify

`systemctl status lab-deploy` does not show "failed".

## If it fails

If a VM can't be fixed, [rotate it](rotate-vm.md). To
[read `lab`'s logs](read-logs.md), you don't need SSH.

When done, remove `ADMIN_SSH_CIDR` if you set it, and run the workflow again.
