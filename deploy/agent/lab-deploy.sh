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
# In memory only: the box unwraps it again after a reboot.
key_file=${LAB_KEY_FILE:-/run/lab/age.key}
block_metadata=${LAB_BLOCK_METADATA:-/usr/local/sbin/lab-block-metadata}
metadata_url=${LAB_METADATA_URL:-http://169.254.169.254/opc/v2}
# The OCI command line, to unwrap the key with this box's identity.
oci_image=${LAB_OCI_IMAGE:-ghcr.io/oracle/oci-cli@sha256:5ad53f08cbad4a1ea3656b522added41b2db9c9e1ad4cb5aca6823cb30f9c813}
env_dir=${LAB_ENV_DIR:-/etc/lab/env}
heartbeat_file=${LAB_HEARTBEAT_FILE:-/etc/lab/heartbeat-url}

# Recorded next to each tree hash. Raise it to have every part applied again
# after this script changes: the run that installs a new version still carries
# on with the old code.
format=2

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

# True if this box holds the private half of deploy/age.recipient.
have_key() {
  [[ -s $key_file ]] &&
    [[ $(age-keygen -y "$key_file" 2>/dev/null) == "$(cat "$checkout/deploy/age.recipient" 2>/dev/null)" ]]
}

# Unwrap the age key that all boxes share, if one is committed and this box does
# not have it yet. OCI allows this to the VMs' own identities.
ensure_key() {
  local wrapped=$checkout/deploy/age.key.kms tags key_id endpoint tmp
  [[ -f $wrapped ]] || return 0
  ! have_key || return 0
  # Terraform puts the KMS key and its endpoint in the VM's tags.
  tags=$(curl --fail --silent --show-error --max-time 10 \
    --header 'Authorization: Bearer Oracle' "$metadata_url/instance/") || return 1
  read -r key_id endpoint < <(python3 -I -c 'import json, sys
tags = json.load(sys.stdin)["freeformTags"]
print(tags["lab-kms-key"], tags["lab-kms-endpoint"])' <<<"$tags") || return 1
  install -d -m 0700 "$(dirname "$key_file")" || return 1
  timeout 10m docker pull --quiet "$oci_image" >/dev/null || return 1
  tmp=$(mktemp "$key_file.XXXXXX") || return 1
  # The time limit is inside the container, which would outlive a stopped client.
  if docker run --rm --network host --memory 256m --entrypoint timeout "$oci_image" -k 10 120 \
    oci --auth instance_principal --endpoint "$endpoint" kms crypto decrypt \
    --key-id "$key_id" --ciphertext "$(<"$wrapped")" --query data.plaintext --raw-output |
    base64 -d > "$tmp" && chmod 0400 "$tmp" && mv -f "$tmp" "$key_file" && have_key; then
    echo "Unwrapped the age key."
    return 0
  fi
  rm -f "$tmp" "$key_file"
  echo "ERROR: could not unwrap deploy/age.key.kms." >&2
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
  [[ $(cat "$record" 2>/dev/null) != "$tree format=$format" ]] || return 0
  echo "Applying $part: $path at $tree"
  # Forget the old hash first: after a half-applied change, reverting it on
  # main must count as a change.
  rm -f "${state:?}/${part:?}"
  if ! "apply_$part"; then
    echo "ERROR: applying $part failed; will retry at the next run." >&2
    return 1
  fi
  echo "$tree format=$format" > "$record"
  echo "Applied $part."
}

# A part is applied once, so this is what notices a container that goes bad
# later, such as one whose token was revoked.
check_health() {
  local project filter found failed=0
  for project in lab-tunnel lab-apps; do
    for filter in health=unhealthy status=restarting; do
      found=$(docker ps --filter "label=com.docker.compose.project=$project" \
        --filter "$filter" --format '{{.Names}}') || return 1
      if [[ -n $found ]]; then
        echo "ERROR: $project has containers with $filter: ${found//$'\n'/ }" >&2
        failed=1
      fi
    done
  done
  return "$failed"
}

# Tell an outside monitor how the run went, if this box has a URL for one.
# <url> means success and <url>/fail failure, as on healthchecks.io.
ping_heartbeat() {
  local url
  [[ -s $heartbeat_file ]] || return 0
  url=$(<"$heartbeat_file")
  [[ $1 == ok ]] || url=$url/fail
  # On stdin, so that the URL is not on a command line.
  printf 'url = "%s"\n' "$url" |
    curl --fail --silent --show-error --max-time 10 --retry 3 --output /dev/null --config - ||
    echo "WARNING: could not reach the heartbeat URL." >&2
}

main() {
  exec 9>"$lock"
  if ! flock -n 9; then
    echo "Another run is in progress."
    return 0
  fi

  # Any way out of this run, other than reaching the end cleanly, is a failure.
  outcome=fail
  trap 'ping_heartbeat "$outcome"' EXIT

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
  # Before any container starts, and before the box asks for the key.
  if bash "$block_metadata"; then
    ensure_key || failed=1
  else
    echo "ERROR: could not block the metadata service; not unwrapping the key." >&2
    failed=1
  fi
  apply tunnel deploy/tunnel || failed=1
  apply apps "deploy/hosts/$host" || failed=1
  check_health || failed=1
  [[ $failed -ne 0 ]] || outcome=ok
  return "$failed"
}

main "$@"
