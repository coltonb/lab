#!/usr/bin/env bash
# Pull main and reconcile this VM. Installed as a stable script outside the checkout.
set -euo pipefail
repo_dir=/opt/lab/repo
state_dir=/var/lib/lab-deploy
marker="$state_dir/applied-commit"
exec 9>/run/lock/lab-git-deploy.lock
flock -n 9 || exit 0
if [[ ! -d "$repo_dir/.git" ]]; then
  install -d -m 0755 /opt/lab
  git clone --no-checkout --depth=1 https://github.com/coltonb/lab.git "$repo_dir"
fi
git -C "$repo_dir" fetch --quiet --depth=1 origin main
target="$(git -C "$repo_dir" rev-parse FETCH_HEAD)"
applied=""
[[ ! -f "$marker" ]] || applied="$(cat "$marker")"
[[ "$target" != "$applied" ]] || exit 0
echo "Deploying lab revision $target"
git -C "$repo_dir" checkout --quiet --detach "$target"
# Refresh this stable entrypoint so future revisions can update the deployer itself.
install -m 0755 "$repo_dir/terraform/lab-git-deploy.sh" /usr/local/sbin/lab-git-deploy
bash "$repo_dir/terraform/reconcile-compose.sh"
install -d -m 0755 "$state_dir"
printf '%s\n' "$target" > "$marker.tmp"
chmod 0644 "$marker.tmp"
mv "$marker.tmp" "$marker"
echo "Successfully applied lab revision $target"
