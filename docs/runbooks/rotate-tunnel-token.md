# Rotate a tunnel token

Give a VM's tunnel a new token, or move its token into git the first time. When
done, the VM connects with the token in git.

**Not tried yet.**

## Before you start

- [GitHub Pages is set up](setup.md) and the page has been published.
- A sign-in for the Cloudflare dashboard.
- Both VMs' [status](check-vms.md) is `ok`.

## Steps

1. In the Cloudflare dashboard, go to **Networking > Tunnels** and open `lab` or
   `lab-micro`.
2. To rotate, under **Tunnel token** select **Rotate token**. If the token
   leaked, also select **Also disconnect existing replicas**, which takes the
   site down until step 5. The first time, you can skip this and keep the
   current token.
3. Copy the token only (it starts with `eyJ`), not the install command around it.
4. [Encrypt it and add it](add-secret.md) as
   `deploy/hosts/<box>/secrets/tunnel/TUNNEL_TOKEN.age`. `<box>` must be the name
   of the tunnel you copied from: with the other one's token, a VM would take a
   share of the other's traffic.
5. Merge. The VM restarts `cloudflared` with the new token within about 20
   minutes. Until then the old connection stays up, unless you disconnected it or
   the VM reboots.

## Verify

The VM's [status](check-vms.md) is `ok` at the new commit, and the dashboard
shows the tunnel as healthy.

## If it fails

The site and its status page are down, but the VM still pulls from GitHub.
Encrypt the right token and merge it. Reverting only helps if the token was not
rotated.
