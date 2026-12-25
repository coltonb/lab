#!/usr/bin/env bash
# One-time migration for VMs created before the Compose/systemd bootstrap.
set -euo pipefail

if [[ ${EUID} -ne 0 ]]; then
  exec sudo -- "$0" "$@"
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
compose_source="$repo_root/terraform/compose.yaml"
unit_source="$repo_root/terraform/lab-compose.service"

if [[ ! -f "$compose_source" || ! -f "$unit_source" ]]; then
  echo "Run this script from a checkout of the lab repository." >&2
  exit 1
fi

install -d -m 0755 /etc/cloudflared /opt/lab

# Older cloud-init passed the token as a Docker command argument. Preserve it
# before removing the old container. Newer hosts already have the token file.
if [[ ! -s /etc/cloudflared/token ]]; then
  token="$(docker inspect --format '{{json .Config.Cmd}}' cloudflared |
    python3 -c 'import json,sys; a=json.load(sys.stdin); i=a.index("--token"); print(a[i+1])')"
  printf '%s' "$token" > /etc/cloudflared/token
  unset token
fi

chown 65532:65532 /etc/cloudflared/token
chmod 0400 /etc/cloudflared/token
install -m 0644 "$compose_source" /opt/lab/compose.yaml
install -m 0644 "$unit_source" /etc/systemd/system/lab-compose.service

# Replace the ad-hoc containers with the Compose-managed equivalents.
docker rm -f cloudflared hello >/dev/null 2>&1 || true
systemctl daemon-reload
systemctl enable --now lab-compose.service
