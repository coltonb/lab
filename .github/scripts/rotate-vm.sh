#!/usr/bin/env bash
# Replace one VM with a new one, with a new tunnel token: rotate-vm.sh lab|lab-micro
#
# Needs a signed-in oci, terraform initialised in terraform/, and
# CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID. Logs are public, so this prints
# only resource IDs and planned actions, never a token or the plan itself.
#
# The instance is terminated outside Terraform and removed from state, so
# prevent_destroy never has to be lifted. Terraform then plans only a create.
set -euo pipefail

vm=${1:?usage: rotate-vm.sh lab|lab-micro}
account=${CLOUDFLARE_ACCOUNT_ID:?}
cf_token=${CLOUDFLARE_API_TOKEN:?}

case $vm in
  lab) short=lab ;;
  lab-micro) short=micro ;;
  *) echo "::error::unknown VM: $vm" >&2; exit 1 ;;
esac
instance="oci_core_instance.$short"
cf_api="https://api.cloudflare.com/client/v4/accounts/$account/cfd_tunnel"

die() {
  echo "::error::$*"
  exit 1
}

# In memory, for the files that hold secrets.
tmp=$(mktemp -d -p /dev/shm)
trap 'rm -rf -- "${tmp:?}"' EXIT
umask 077

# The ID of one managed resource in state, or nothing if it is not there.
# A failure to read state is an error.
state_id() {
  terraform -chdir=terraform state pull |
    jq -r --arg type "$1" --arg name "$2" \
      '[.resources[] | select(.mode == "managed" and .type == $type and .name == $name)]
       | if length == 1 then .[0].instances[0].attributes.id else empty end'
}

# Fail unless the plan deletes nothing. Changes are listed by address only.
check_no_deletes() {
  terraform -chdir=terraform show -json "$1" > "$tmp/plan.json"
  jq -r '.resource_changes[] | select(.change.actions != ["no-op"]) | "\(.change.actions | join(",")) \(.address)"' \
    "$tmp/plan.json"
  jq -e '[.resource_changes[] | select(.change.actions | index("delete"))] | length == 0' \
    "$tmp/plan.json" > /dev/null || die "the plan deletes something; fix main first"
}

tunnel_id=$(state_id cloudflare_zero_trust_tunnel_cloudflared "$short")
[[ -n $tunnel_id ]] || die "no tunnel $short in state; has Terraform been applied?"
instance_id=$(state_id oci_core_instance "$short")

# 1. Preflight: refuse to touch anything if main would already delete something
#    or the plan does not work.
terraform -chdir=terraform plan -input=false -out="$tmp/preflight" > /dev/null
check_no_deletes "$tmp/preflight"
echo "Preflight plan has no deletions."

# 2. A new tunnel secret. The old token stops opening connections at once.
openssl rand -base64 32 > "$tmp/secret"
jq -n --arg name "$vm" --rawfile secret "$tmp/secret" \
  '{name: $name, tunnel_secret: ($secret | rtrimstr("\n"))}' > "$tmp/body.json"
curl --silent --show-error --fail-with-body --request PATCH \
  --header "Authorization: Bearer $cf_token" \
  --header "Content-Type: application/json" \
  --data-binary "@$tmp/body.json" \
  --output "$tmp/response" \
  "$cf_api/$tunnel_id" || die "could not rotate the token of $vm"
jq -e '.success' "$tmp/response" > /dev/null || die "Cloudflare refused to rotate the token of $vm"
echo "Rotated the token of tunnel $tunnel_id."

# 3. Terminate the VM and its boot volume, unless it is already gone.
if [[ -n $instance_id ]]; then
  state=TERMINATED
  # stderr apart: the CLI can warn there when it succeeds.
  if out=$(oci compute instance get --instance-id "$instance_id" \
    --query 'data."lifecycle-state"' --raw-output 2> "$tmp/err"); then
    state=$out
  elif ! grep -q NotAuthorizedOrNotFound "$tmp/err"; then
    cat "$tmp/err" >&2
    die "could not read $instance_id"
  fi
  if [[ $state != TERMINATED ]]; then
    echo "Terminating $instance_id."
    oci compute instance terminate --instance-id "$instance_id" \
      --preserve-boot-volume false --force --wait-for-state SUCCEEDED > /dev/null ||
      die "could not terminate $instance_id"
    state=$(oci compute instance get --instance-id "$instance_id" \
      --query 'data."lifecycle-state"' --raw-output 2> /dev/null || echo TERMINATED)
    [[ $state == TERMINATED ]] || die "$instance_id is $state, not TERMINATED"
  fi
fi

# 4. Disconnect every replica, so that a leaked token cannot keep serving
#    traffic. The new VM is not up yet, so only old connections are dropped.
curl --silent --show-error --fail-with-body --request DELETE \
  --header "Authorization: Bearer $cf_token" \
  --output "$tmp/response" \
  "$cf_api/$tunnel_id/connections" || die "could not disconnect the replicas of $vm"
jq -e '.success' "$tmp/response" > /dev/null || die "Cloudflare refused to disconnect the replicas of $vm"
echo "Disconnected the replicas of tunnel $tunnel_id."

# 5. Forget the old VM, so that the plan creates a new one.
if [[ -n $instance_id ]]; then
  terraform -chdir=terraform state rm "$instance" > /dev/null
  echo "Removed $instance from state."
fi

# 6. Plan again, and refuse anything that deletes or replaces a resource.
terraform -chdir=terraform plan -input=false -out="$tmp/tfplan" > /dev/null
check_no_deletes "$tmp/tfplan"
jq -e --arg addr "$instance" \
  '[.resource_changes[] | select(.address == $addr and .change.actions == ["create"])] | length == 1' \
  "$tmp/plan.json" > /dev/null || die "the plan must create $instance"

# 7. Create it.
terraform -chdir=terraform apply -input=false "$tmp/tfplan"
