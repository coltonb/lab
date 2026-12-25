#!/usr/bin/env bash
# Apply this box's part of public main. Installed as /usr/local/sbin/lab-deploy
# and run as root by lab-deploy.timer.
#
# Three parts are tracked by git tree hash and applied on their own, so that a
# failure in one does not hold back the others:
#   agent   deploy/agent         this script and its units
#   tunnel  deploy/tunnel        cloudflared, compose project lab-tunnel
#   apps    deploy/hosts/<host>  this box's apps, compose project lab-apps
set -euo pipefail

# Overridable for testing.
repo_url=${LAB_REPO_URL:-https://github.com/coltonb/lab.git}
checkout=${LAB_CHECKOUT:-/opt/lab/repo}
state=${LAB_STATE_DIR:-/var/lib/lab-deploy}
host_file=${LAB_HOST_FILE:-/etc/lab/host}
lock=${LAB_LOCK:-/run/lock/lab-deploy.lock}
wait_timeout=${LAB_WAIT_TIMEOUT:-180}

# True for a container that cloud-init once started with plain `docker run`.
is_legacy() {
  local project
  project=$(docker inspect --type container \
    --format '{{ index .Config.Labels "com.docker.compose.project" }}' "$1" 2>/dev/null) || return 1
  [[ -z $project ]]
}

# `set -e` is off inside these (they run on the left of `||`), so each step
# that can fail returns explicitly.
compose_up() {
  docker compose -p "$1" -f "$2" up -d --remove-orphans --wait --wait-timeout "$wait_timeout"
}

apply_agent() {
  bash "$checkout/deploy/agent/install.sh" --update
}

apply_tunnel() {
  compose_up lab-tunnel "$checkout/deploy/tunnel/compose.yaml" || return
  # Only now that the new tunnel is healthy, remove the old one.
  if is_legacy cloudflared; then
    docker rm -f cloudflared || return
  fi
}

apply_apps() {
  local file=$checkout/deploy/hosts/$host/compose.yaml services
  services=$(docker compose -p lab-apps -f "$file" config --services) || return
  # `up` refuses a file with no services, so removing the last app needs `down`.
  if [[ -z $services ]]; then
    docker compose -p lab-apps -f "$file" down --remove-orphans
    return
  fi
  # The old hello holds port 8080. Pull first to keep the gap short.
  if is_legacy hello; then
    docker compose -p lab-apps -f "$file" pull --quiet || return
    docker rm -f hello || return
  fi
  compose_up lab-apps "$file"
}

# apply <part> <path in repo>
apply() {
  local part=$1 path=$2 tree record
  record=${state:?}/${part:?}
  if ! tree=$(git -C "$checkout" rev-parse --verify --quiet "HEAD:$path"); then
    echo "ERROR: $path is not on main; leaving $part as it is." >&2
    return 1
  fi
  [[ $(cat "$record" 2>/dev/null) != "$tree" ]] || return 0
  echo "Applying $part: $path at $tree"
  # Forget the old hash first: after a half-applied change, reverting it on
  # main must count as a change.
  rm -f "${state:?}/${part:?}"
  if ! "apply_$part"; then
    echo "ERROR: applying $part failed; will retry at the next run." >&2
    return 1
  fi
  echo "$tree" > "$record"
  echo "Applied $part."
}

main() {
  exec 9>"$lock"
  if ! flock -n 9; then
    echo "Another run is in progress."
    return 0
  fi

  host=$(<"$host_file")
  if [[ ! $host =~ ^[a-z0-9][a-z0-9-]*$ ]]; then
    echo "ERROR: invalid host name in $host_file" >&2
    return 1
  fi

  mkdir -p "$state" "$checkout"
  [[ -d $checkout/.git ]] || git init --quiet "$checkout"
  git -C "$checkout" fetch --quiet --depth=1 "$repo_url" main
  git -C "$checkout" checkout --quiet --force --detach FETCH_HEAD

  local failed=0
  apply agent deploy/agent || failed=1
  apply tunnel deploy/tunnel || failed=1
  apply apps "deploy/hosts/$host" || failed=1
  return "$failed"
}

main "$@"
