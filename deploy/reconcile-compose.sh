#!/usr/bin/env bash
# Reconcile a VM with the Compose and systemd configuration checked into Git.
set -euo pipefail

if [[ ${EUID} -ne 0 ]]; then
  exec sudo -- "$0" "$@"
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
compose_source="$repo_root/deploy/compose.yaml"
unit_source="$repo_root/deploy/lab-compose.service"
token_file=/etc/cloudflared/token

if [[ ! -f "$compose_source" || ! -f "$unit_source" ]]; then
  echo "Run this script from a checkout of the lab repository." >&2
  exit 1
fi

command -v docker >/dev/null || { echo "Docker is not installed." >&2; exit 1; }
docker compose version >/dev/null
if [[ ! -s "$token_file" ]]; then
  echo "Cloudflare tunnel token is missing: $token_file. Run deploy/install-git-deployer.sh to provision it." >&2
  exit 1
fi

install -d -m 0755 /etc/cloudflared /opt/lab
chown 65532:65532 "$token_file"
chmod 0400 "$token_file"
install -m 0644 "$compose_source" /opt/lab/compose.yaml
install -m 0644 "$unit_source" /etc/systemd/system/lab-compose.service

# Stop the bootstrap containers; Compose now owns both services.
docker rm -f cloudflared hello >/dev/null 2>&1 || true
systemctl enable docker
systemctl enable lab-compose.service
systemctl daemon-reload
systemctl restart lab-compose.service
