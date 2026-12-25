#!/usr/bin/env bash
# One-time VM bootstrap for automatic pull-based deployment.
set -euo pipefail
if [[ \${EUID} -ne 0 ]]; then exec sudo -- "$0" "$@"; fi
command -v git >/dev/null || { echo "Install git first." >&2; exit 1; }
command -v docker >/dev/null || { echo "Install Docker first." >&2; exit 1; }
docker compose version >/dev/null
repo_dir=/opt/lab/repo
install -d -m 0755 /opt/lab
if [[ ! -d "$repo_dir/.git" ]]; then
  git clone --no-checkout --depth=1 https://github.com/coltonb/lab.git "$repo_dir"
else
  git -C "$repo_dir" remote set-url origin https://github.com/coltonb/lab.git
fi
git -C "$repo_dir" fetch --quiet --depth=1 origin main
git -C "$repo_dir" checkout --quiet --detach FETCH_HEAD
install -D -m 0755 "$repo_dir/terraform/lab-git-deploy.sh" /usr/local/sbin/lab-git-deploy
install -D -m 0644 "$repo_dir/terraform/lab-git-deploy.service" /etc/systemd/system/lab-git-deploy.service
install -D -m 0644 "$repo_dir/terraform/lab-git-deploy.timer" /etc/systemd/system/lab-git-deploy.timer
systemctl enable --now docker
systemctl daemon-reload
/usr/local/sbin/lab-git-deploy
systemctl enable --now lab-git-deploy.timer
