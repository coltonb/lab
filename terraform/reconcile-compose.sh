#!/usr/bin/env bash
# Reconcile a VM with the Compose and systemd configuration checked into Git.
# Run from a checkout on the VM after SSH access is available.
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

command -v docker >/dev/null || { echo "Docker is not installed." >&2; exit 1; }
docker compose version >/dev/null
install -d -m 0755 /etc/cloudflared /opt/lab

# Preserve the token from the original cloudflared container on first reconciliation.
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

# Stop the bootstrap containers; Compose now owns both services.
docker rm -f cloudflared hello >/dev/null 2>&1 || true
systemctl enable docker
systemctl enable lab-compose.service
systemctl daemon-reload
systemctl restart lab-compose.service
