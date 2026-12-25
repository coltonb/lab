#!/usr/bin/env bash
# Set up pull deploys on this box: sudo bash deploy/agent/install.sh <host>
# Safe to re-run. The poller calls it with --update when deploy/agent changes.
set -euo pipefail

# Overridable for testing.
bin_dir=${LAB_BIN_DIR:-/usr/local/sbin}
unit_dir=${LAB_UNIT_DIR:-/etc/systemd/system}
host_file=${LAB_HOST_FILE:-/etc/lab/host}
token_file=${LAB_TOKEN_FILE:-/etc/cloudflared/token}
aqua_root=${LAB_AQUA_ROOT:-/opt/lab/aqua}
tool_dir=${LAB_TOOL_DIR:-/usr/local/bin}
state=${LAB_STATE_DIR:-/var/lib/lab-deploy}
oci_venv=${LAB_OCI_VENV:-/opt/lab/oci-cli}
python=${LAB_PYTHON:-/usr/bin/python3}

src=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

die() {
  echo "ERROR: $*" >&2
  exit 1
}

# Replace by rename, so that a running copy keeps reading the old file.
put() {
  install -m "$1" "$2" "$3.new"
  mv -f "$3.new" "$3"
}

install_files() {
  # A script that does not parse could never fetch its own fix.
  bash -n "$src/lab-deploy.sh"
  put 0755 "$src/lab-deploy.sh" "$bin_dir/lab-deploy"
  put 0644 "$src/lab-deploy.service" "$unit_dir/lab-deploy.service"
  put 0644 "$src/lab-deploy.timer" "$unit_dir/lab-deploy.timer"
  put 0755 "$src/block-metadata.sh" "$bin_dir/lab-block-metadata"
  put 0644 "$src/lab-metadata.service" "$unit_dir/lab-metadata.service"
  systemctl daemon-reload
  systemctl enable --quiet lab-metadata.service
  systemctl restart lab-metadata.service
}

# Install the tools in aqua.yaml, checked against aqua-checksums.json and, where
# a release has one, its GitHub build attestation. Installed tools are not
# downloaded again. A subshell, so that these variables stay in here.
install_tools() (
  export AQUA_ROOT_DIR=$aqua_root AQUA_CONFIG=$src/aqua.yaml
  export AQUA_ENFORCE_CHECKSUM=true AQUA_ENFORCE_REQUIRE_CHECKSUM=true
  # aqua checks attestations with gh, which needs a home directory, and the
  # poller has none. A separate one also keeps gh away from anyone's login.
  export HOME=$aqua_root/home
  install -d -m 0755 "$HOME"
  # Time limits, because apps and the tunnel deploy only after this returns.
  timeout 3m bash "$src/install-aqua.sh" "$aqua_root/bootstrap"
  bash "$src/retry.sh" timeout 3m "$aqua_root/bootstrap/aqua" install
  "$aqua_root/bootstrap/aqua" cp -o "$tool_dir" age age-keygen
  "$aqua_root/bootstrap/aqua" cp -o "$aqua_root/bootstrap" uv
  # The poller fetches the age key with the OCI CLI. A newer list of packages
  # changes deploy/agent, which brings us here.
  UV=$aqua_root/bootstrap/uv UV_CACHE_DIR=$aqua_root/uv-cache LAB_PYTHON=$python \
    bash "$src/install-oci-cli.sh" "$oci_venv"
)

# A box that has never deployed starts from this commit, so it runs none of the
# migrations that are already there. See lab-deploy.sh and runner.py.
record_migrated() {
  local part commit
  for part in migrated agent tunnel apps; do
    [[ ! -e $state/$part ]] || return 0
  done
  commit=$(git -C "$src" rev-parse HEAD) || die "cannot tell which commit is being installed"
  install -d -m 0755 "$state"
  echo "$commit" > "$state/migrated"
}

# Keep the token the box already has, or take it from the container that
# cloud-init used to start. It only ever passes through a pipe into the file.
install_token() {
  install -d -m 0755 "$(dirname "$token_file")"
  if [[ ! -s $token_file ]]; then
    (
      umask 077
      docker inspect --type container --format '{{range .Config.Cmd}}{{println .}}{{end}}' cloudflared |
        awk 'found && !done { printf "%s", $0; done = 1 } $0 == "--token" { found = 1 }' \
          > "$token_file.new"
    ) || die "no token in $token_file and no legacy cloudflared container"
    [[ -s $token_file.new ]] || die "the legacy cloudflared container has no --token argument"
    mv -f "$token_file.new" "$token_file"
  fi
  # The user that the cloudflared image runs as.
  chown 65532:65532 "$token_file"
  chmod 0400 "$token_file"
}

[[ $EUID -eq 0 ]] || die "run as root"

if [[ ${1-} == --update ]]; then
  install_files
  systemctl try-restart lab-deploy.timer
  # Last, so that a failed download never holds back a fix to the poller. The
  # poller retries, and a new VM gets here from its first deploy.
  install_tools
  exit
fi

host=${1-}
[[ $host =~ ^[a-z0-9][a-z0-9-]*$ && -f $src/../hosts/$host/compose.yaml ]] ||
  die "usage: install.sh <host>, where deploy/hosts/<host>/ exists"
if [[ -s $host_file && $(<"$host_file") != "$host" ]]; then
  die "this box is already '$(<"$host_file")' (see $host_file); not switching to '$host'"
fi
command -v git >/dev/null || die "git is not installed"
docker compose version >/dev/null || die "docker compose is not installed"
systemctl enable --now docker

install_token
install -d -m 0755 "$(dirname "$host_file")"
echo "$host" > "$host_file"
# Before the first deploy, which runs migrations.
record_migrated
install_files
systemctl enable lab-deploy.timer
systemctl restart lab-deploy.timer

# systemd runs the first deploy, so it finishes even if this SSH session drops.
echo "Installed. Deploying now; it is safe to disconnect."
systemctl start lab-deploy.service ||
  die "the first deploy failed; see journalctl -u lab-deploy (the timer will retry)"
echo "Deployed."
