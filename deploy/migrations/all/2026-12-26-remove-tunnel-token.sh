#!/usr/bin/env bash
# Remove the tunnel token that cloud-init wrote, once cloudflared runs on the one
# from git. The directory stays: an older compose file mounts it.
set -euo pipefail

# Overridable for testing.
old=${LAB_OLD_TUNNEL_TOKEN:-/etc/cloudflared/token}
new=${LAB_ENV_DIR:-/etc/lab/env}/tunnel.env
state=${LAB_STATE_DIR:-/var/lib/lab-deploy}

waiting() {
  echo "Waiting: $*"
  exit 75
}

[[ -e $old ]] || exit 0

tree=$(git rev-parse --verify HEAD:deploy/tunnel)
read -r applied _ < "$state/tunnel" 2>/dev/null || waiting "the tunnel is not applied"
[[ $applied == "$tree" ]] || waiting "the tunnel is not applied"
[[ -s $new ]] || waiting "there is no $new"
health=$(docker inspect --type container --format '{{.State.Health.Status}}' lab-tunnel-cloudflared-1) ||
  waiting "there is no cloudflared container"
[[ $health == healthy ]] || waiting "cloudflared is $health"

rm -f -- "$old"
echo "Removed $old."
