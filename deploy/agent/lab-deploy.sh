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
# In memory only: the box fetches it again after a reboot.
key_file=${LAB_KEY_FILE:-/run/lab/age.key}
block_metadata=${LAB_BLOCK_METADATA:-/usr/local/sbin/lab-block-metadata}
metadata_url=${LAB_METADATA_URL:-http://169.254.169.254/opc/v2}
# The OCI command line, to fetch the key with this box's identity.
oci=${LAB_OCI:-/opt/lab/oci-cli/bin/oci}
env_dir=${LAB_ENV_DIR:-/etc/lab/env}
# uv runs runner.py, for migrations and the status file.
uv=${LAB_UV:-/opt/lab/aqua/bootstrap/uv}
uv_cache=${LAB_UV_CACHE:-/opt/lab/aqua/uv-cache}

# `set -e` is off inside these (they run on the left of `||`), so each step
# that can fail returns explicitly.
compose_up() {
  docker compose -p "$1" -f "$2" up -d --remove-orphans --wait --wait-timeout "$wait_timeout"
}

apply_agent() {
  bash "$checkout/deploy/agent/install.sh" --update
}

# The tunnel's token, from git.
tunnel_env() {
  local dir=$checkout/deploy/hosts/$host/secrets/tunnel out=$env_dir/tunnel.env
  if [[ ! -e $dir ]]; then
    rm -f -- "$out"
    return
  fi
  if ! have_key; then
    echo "ERROR: no key for deploy/age.recipient; leaving $out as it is." >&2
    return 1
  fi
  install -d -m 0700 "$env_dir" || return 1
  assemble_env "$dir" "$out" "$key_file"
}

apply_tunnel() {
  local failed=0
  tunnel_env || failed=1
  compose_up lab-tunnel "$checkout/deploy/tunnel/compose.yaml" || failed=1
  return "$failed"
}

# True if a key file holds the private half of deploy/age.recipient.
have_key() {
  local file=${1:-$key_file} recipient=$checkout/deploy/age.recipient public
  [[ -s $file && -s $recipient ]] &&
    public=$(age-keygen -y "$file" 2>/dev/null) &&
    [[ $public == "$(cat "$recipient")" ]]
}

# Fetch the age key that all boxes share from OCI Vault, if its public key is
# committed and this box does not have it. The VMs' own identities may read it.
ensure_key() {
  local tags vault_id stage tmp
  [[ -f $checkout/deploy/age.recipient ]] || return 0
  ! have_key || return 0
  # Terraform puts the vault's ID in the VM's tags.
  tags=$(curl --fail --silent --show-error --max-time 10 \
    --header 'Authorization: Bearer Oracle' "$metadata_url/instance/") || return 1
  vault_id=$(python3 -I -c 'import json, sys
print(json.load(sys.stdin)["freeformTags"]["lab-vault"])' <<<"$tags") || return 1
  install -d -m 0700 "$(dirname "$key_file")" || return 1
  tmp=$(mktemp "$key_file.XXXXXX") || return 1
  # PREVIOUS covers a rotation whose new public key is not merged yet.
  for stage in CURRENT PREVIOUS; do
    # The CLI wants a home directory, and the poller has none.
    if HOME=${key_file%/*} timeout -k 10 120 "$oci" --auth instance_principal \
      secrets secret-bundle get-secret-bundle-by-name --secret-name lab-age-key \
      --vault-id "$vault_id" --stage "$stage" \
      --query 'data."secret-bundle-content".content' --raw-output |
      base64 -d > "$tmp" && have_key "$tmp" && chmod 0400 "$tmp" && mv -f "$tmp" "$key_file"; then
      echo "Fetched the age key."
      return 0
    fi
  done
  rm -f "$tmp"
  echo "ERROR: could not fetch the key for deploy/age.recipient." >&2
  return 1
}

# assemble_env <secrets dir of one app> <env file> <key>
# Writes NAME=value for each NAME.age, or leaves the env file as it was.
assemble_env() (
  dir=$1 out=$2 key=$3
  umask 077
  tmp=$(mktemp "$out.XXXXXX") || exit 1
  val=$(mktemp "$out.XXXXXX") || exit 1
  trap 'rm -f -- "$tmp" "$val"' EXIT
  for file in "$dir"/*.age; do
    name=$(basename "$file" .age)
    [[ -f $file && ! -L $file && $name =~ ^[A-Z_][A-Z0-9_]*$ ]] ||
      { echo "ERROR: bad secret file: $file" >&2; exit 1; }
    # On failure age can leave part of the plaintext behind, so check it.
    age -d -i "$key" -o "$val" "$file" || { echo "ERROR: cannot decrypt $file" >&2; exit 1; }
    [[ -s $val && $(LC_ALL=C tr -d '\0\r\n' < "$val" | wc -c) -eq $(wc -c < "$val") ]] ||
      { echo "ERROR: not a single-line value: $file" >&2; exit 1; }
    { printf '%s=' "$name" && cat "$val" && echo; } >> "$tmp" || exit 1
  done
  mv -f -- "$tmp" "$out"
)

# Turn hosts/<host>/secrets/<app>/*.age into <env_dir>/<app>.env. One app's
# failure leaves its last good file and does not stop the others.
apply_secrets() {
  local secrets=$checkout/deploy/hosts/$host/secrets dir app out failed=0
  if [[ -d $secrets ]]; then
    if ! have_key; then
      echo "ERROR: no key for deploy/age.recipient; leaving env files as they are." >&2
      return 1
    fi
    install -d -m 0700 "$env_dir" || return 1
    for dir in "$secrets"/*/; do
      dir=${dir%/}
      app=${dir##*/}
      if [[ ! -d $dir || -L $dir || ! $app =~ ^[a-z0-9][a-z0-9-]*$ ]]; then
        echo "ERROR: bad secrets directory: $dir" >&2
        failed=1
        continue
      fi
      assemble_env "$dir" "$env_dir/$app.env" "$key_file" || failed=1
    done
  fi
  # Drop the env files of apps that no longer have secrets.
  for out in "$env_dir"/*.env; do
    [[ -f $out ]] || continue
    app=$(basename "$out" .env)
    [[ -d $secrets/$app ]] || rm -f -- "$out" || failed=1
  done
  return "$failed"
}

apply_apps() {
  local failed=0
  apply_secrets || failed=1
  compose_apps || failed=1
  return "$failed"
}

compose_apps() {
  local file=$checkout/deploy/hosts/$host/compose.yaml services
  services=$(docker compose -p lab-apps -f "$file" config --services) || return
  # `up` refuses a file with no services, so removing the last app needs `down`.
  if [[ -z $services ]]; then
    docker compose -p lab-apps -f "$file" down --remove-orphans
    return
  fi
  compose_up lab-apps "$file"
}

# Images built in this repo run as `latest`, which moves without git changing, so
# their services have `pull_policy: always` and are brought up at every run.
# Compose recreates a container only if its image or service changed.
update_images() {
  local file=$checkout/deploy/hosts/$host/compose.yaml
  grep -q '^ *pull_policy: always$' "$file" || return 0
  docker compose -p lab-apps -f "$file" up -d --quiet-pull || return 1
  # What `latest` was before, which nothing names now.
  docker image prune --force \
    --filter label=org.opencontainers.image.source=https://github.com/coltonb/lab > /dev/null
}

# apply <part> <path in repo> [other paths the part is made from]
# A change to any of the paths applies the part again.
apply() {
  local part=$1 path=$2 tree inputs record stamp
  record=${state:?}/${part:?}
  if ! tree=$(git -C "$checkout" rev-parse --verify --quiet "HEAD:$path"); then
    echo "ERROR: $path is not on main; leaving $part as it is." >&2
    return 1
  fi
  # A path that is not there is left out of the list, so adding or removing one
  # changes the hash too.
  inputs=$(git -C "$checkout" ls-tree HEAD -- "${@:2}" | git hash-object --stdin) || return 1
  # runner.py reads the tree hash, which must stay first.
  stamp="$tree inputs=$inputs poller=$poller"
  [[ $(cat "$record" 2>/dev/null) != "$stamp" ]] || return 0
  echo "Applying $part: $path at $tree"
  # Forget the old hash first: after a half-applied change, reverting it on
  # main must count as a change.
  rm -f "${state:?}/${part:?}"
  if ! "apply_$part"; then
    echo "ERROR: applying $part failed; will retry at the next run." >&2
    return 1
  fi
  echo "$stamp" > "$record"
  echo "Applied $part."
}

# restart_unhealthy <container>
# Docker only restarts a container that exits, not one that fails its
# healthcheck. The wait before the next restart doubles from 3 minutes up to an
# hour, so that a bad one doesn't loop, and one that was waiting on something
# else still recovers. A redeploy makes a new container, which starts again.
restart_unhealthy() {
  local name=$1 id record now count=0 last=0 wait=180
  id=$(docker inspect --type container --format '{{.Id}}' "$name") || return 1
  record=${state:?}/restarts/$id
  now=$(date +%s) || return 1
  mkdir -p "$state/restarts" || return 1
  # How often it has been restarted, and when last.
  [[ ! -f $record ]] || read -r count last < "$record" || return 1
  if ((count > 0)); then
    wait=$((count < 6 ? 180 << (count - 1) : 3600))
    # Less a little, as runs are not exactly 3 minutes apart.
    if ((now - last < wait - 30)); then
      echo "$name is still unhealthy; not restarting it again yet."
      return
    fi
  fi
  # Recorded first, so that a restart that fails counts too.
  echo "$((count + 1)) $now" > "$record" || return 1
  echo "Restarting $name, which is unhealthy."
  docker restart "$name" > /dev/null
}

# Start from the shortest wait again for a container that is healthy 10 minutes
# after its last restart, and drop the records of containers that are gone.
forget_restarts() {
  local record count last now health
  now=$(date +%s) || return 1
  for record in "${state:?}"/restarts/*; do
    [[ -f $record ]] || continue
    read -r count last < "$record" || continue
    ((now - last >= 600)) || continue
    health=$(docker inspect --type container --format '{{.State.Health.Status}}' \
      "${record##*/}" 2> /dev/null) || health=gone
    [[ $health != healthy && $health != gone ]] || rm -f -- "$record"
  done
}

# A part is applied once, so this is what notices a container that goes bad
# later, such as one whose token was revoked.
check_health() {
  local project filter found name failed=0
  forget_restarts || failed=1
  for project in lab-tunnel lab-apps; do
    for filter in health=unhealthy status=restarting; do
      found=$(docker ps --filter "label=com.docker.compose.project=$project" \
        --filter "$filter" --format '{{.Names}}') || return 1
      if [[ -n $found ]]; then
        echo "ERROR: $project has containers with $filter: ${found//$'\n'/ }" >&2
        failed=1
      fi
      if [[ $filter == health=unhealthy ]]; then
        for name in $found; do
          restart_unhealthy "$name" || echo "ERROR: could not restart $name." >&2
        done
      fi
    done
  done
  return "$failed"
}

# runner <command> [args...]: deploy/agent/runner.py from the checkout. It is
# not installed, so that a mistake in it cannot stop the next poll.
runner() {
  LAB_REPO_URL=$repo_url LAB_CHECKOUT=$checkout LAB_STATE_DIR=$state LAB_HOST_FILE=$host_file \
    UV_CACHE_DIR=$uv_cache UV_PYTHON_DOWNLOADS=never UV_NO_CONFIG=1 \
    "$uv" run --quiet --offline --no-project --python /usr/bin/python3 \
    --script "$checkout/deploy/agent/runner.py" "$@"
}

# Write the public status file, however the run ended.
report() {
  local result=$? key=unused
  if [[ -f $checkout/deploy/age.recipient ]]; then
    key=missing
    ! have_key || key=ok
  fi
  LAB_STATUS_KEY=$key runner status "$result" ||
    echo "ERROR: could not write the status file." >&2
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

  # Recorded next to each tree hash, so that a new version of this script
  # applies every part again: the run that installs it carries on with the old
  # code. Read now, before that run replaces the file.
  poller=$(git hash-object "$0")

  mkdir -p "$state/public" "$checkout"
  trap report EXIT
  [[ -d $checkout/.git ]] || git init --quiet "$checkout"
  git -C "$checkout" fetch --quiet --depth=1 "$repo_url" main
  git -C "$checkout" checkout --quiet --force --detach FETCH_HEAD

  local failed=0
  apply agent deploy/agent || failed=1
  # Before any container starts, and before the box asks for the key.
  if bash "$block_metadata"; then
    ensure_key || failed=1
  else
    echo "ERROR: could not block the metadata service; not fetching the key." >&2
    failed=1
  fi
  apply tunnel deploy/tunnel "deploy/hosts/$host/secrets/tunnel" || failed=1
  apply apps "deploy/hosts/$host" || failed=1
  update_images || failed=1
  # After applying, so that a migration can check that what replaces the old
  # state is in place.
  runner migrate || failed=1
  check_health || failed=1
  return "$failed"
}

main "$@"
