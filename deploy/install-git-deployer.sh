#!/usr/bin/env bash
# One-time VM bootstrap and legacy-token migration for automatic pull deployment.
set -euo pipefail
if [[ ${EUID} -ne 0 ]]; then exec sudo -- "$0" "$@"; fi
command -v git >/dev/null || { echo "Install git first." >&2; exit 1; }
command -v docker >/dev/null || { echo "Install Docker first." >&2; exit 1; }
docker compose version >/dev/null

# Provision the token once. Fresh VMs receive it from cloud-init; legacy VMs
# recover it from the original bootstrap container before that container is removed.
token_file=/etc/cloudflared/token
install -d -m 0755 /etc/cloudflared
if [[ ! -s "$token_file" ]]; then
  command -v python3 >/dev/null || { echo "python3 is required to migrate the legacy tunnel token." >&2; exit 1; }
  if ! docker inspect cloudflared >/dev/null 2>&1; then
    echo "Cloudflare tunnel token is missing and the legacy cloudflared container is unavailable." >&2
    echo "Provision $token_file before installing the deployer." >&2
    exit 1
  fi

  if ! token="$(docker inspect --format '{{json .Config.Cmd}}' cloudflared |
    python3 -c 'import json,sys
args=json.load(sys.stdin)
try:
    index=args.index("--token")
    token=args[index+1]
except (ValueError, IndexError):
    sys.exit("legacy cloudflared command has no --token value")
if not token:
    sys.exit("legacy cloudflared --token value is empty")
print(token, end="")')"; then
    echo "Could not recover the Cloudflare tunnel token from the legacy container." >&2
    exit 1
  fi
  if [[ -z "$token" ]]; then
    echo "Recovered Cloudflare tunnel token is empty." >&2
    exit 1
  fi

  token_tmp="$(mktemp /etc/cloudflared/token.XXXXXX)"
  trap 'rm -f "$token_tmp"; unset token' EXIT
  printf '%s' "$token" > "$token_tmp"
  chown 65532:65532 "$token_tmp"
  chmod 0400 "$token_tmp"
  mv "$token_tmp" "$token_file"
  unset token
  trap - EXIT
fi
chown 65532:65532 "$token_file"
chmod 0400 "$token_file"

repo_dir=/opt/lab/repo
install -d -m 0755 /opt/lab
if [[ ! -d "$repo_dir/.git" ]]; then
  git clone --no-checkout --depth=1 https://github.com/coltonb/lab.git "$repo_dir"
else
  git -C "$repo_dir" remote set-url origin https://github.com/coltonb/lab.git
fi

git -C "$repo_dir" fetch --quiet --depth=1 origin main
git -C "$repo_dir" checkout --quiet --detach FETCH_HEAD
install -D -m 0755 "$repo_dir/deploy/lab-git-deploy.sh" /usr/local/sbin/lab-git-deploy
install -D -m 0644 "$repo_dir/deploy/lab-git-deploy.service" /etc/systemd/system/lab-git-deploy.service
install -D -m 0644 "$repo_dir/deploy/lab-git-deploy.timer" /etc/systemd/system/lab-git-deploy.timer

# Remove only legacy docker-run containers. Leave containers already owned by
# this Compose project alone if the installer is run again.
for name in cloudflared hello; do
  if docker inspect "$name" >/dev/null 2>&1; then
    compose_project="$(docker inspect --format '{{ index .Config.Labels "com.docker.compose.project" }}' "$name")"
    if [[ -z "$compose_project" || "$compose_project" == "<no value>" ]]; then
      docker rm -f "$name" >/dev/null
    fi
  fi
done

systemctl enable --now docker
systemctl daemon-reload
# Enable retries before the first deployment so an initial failure is recoverable.
systemctl enable --now lab-git-deploy.timer
/usr/local/sbin/lab-git-deploy
