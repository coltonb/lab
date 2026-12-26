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

die() {
  echo "::error::$*"
  exit 1
}

# In memory, for the files that hold secrets.
tmp=$(mktemp -d -p /dev/shm)
trap 'rm -rf -- "${tmp:?}"' EXIT
umask 077

# The ID of one managed resource in state, or nothing if it is not there.
state_id() {
  terraform -chdir=terraform state pull |
    jq -r --arg type "$1" --arg name "$2" \
      '[.resources[] | select(.mode == "managed" and .type == $type and .name == $name)]
       | if length == 1 then .[0].instances[0].attributes.id else empty end'
}

tunnel_id=$(state_id cloudflare_zero_trust_tunnel_cloudflared "$short") ||
  die "no tunnel $short in state; has Terraform been applied?"
[[ -n $tunnel_id ]] || die "no tunnel $short in state; has Terraform been applied?"
instance_id=$(state_id oci_core_instance "$short") || instance_id=''

# 1. A new tunnel secret. The old token stops opening connections at once.
#    Connected replicas stay up until the VM is terminated below.
openssl rand -base64 32 > "$tmp/secret"
jq -n --arg name "$vm" --rawfile secret "$tmp/secret" \
  '{name: $name, tunnel_secret: ($secret | rtrimstr("\n"))}' > "$tmp/body.json"
curl --silent --show-error --fail-with-body --request PATCH \
  --header "Authorization: Bearer $cf_token" \
  --header "Content-Type: application/json" \
  --data-binary "@$tmp/body.json" \
  --output "$tmp/response" \
  "https://api.cloudflare.com/client/v4/accounts/$account/cfd_tunnel/$tunnel_id" ||
  die "could not rotate the token of $vm"
jq -e '.success' "$tmp/response" > /dev/null || die "Cloudflare refused to rotate the token of $vm"
echo "Rotated the token of tunnel $tunnel_id."

# 2. Terminate the VM and its boot volume, unless it is already gone.
if [[ -n $instance_id ]]; then
  state=$(oci compute instance get --instance-id "$instance_id" \
    --query 'data."lifecycle-state"' --raw-output 2> /dev/null || echo UNKNOWN)
  if [[ $state != TERMINATED ]]; then
    echo "Terminating $instance_id."
    oci compute instance terminate --instance-id "$instance_id" \
      --preserve-boot-volume false --force --wait-for-state TERMINATED > /dev/null ||
      die "could not terminate $instance_id"
  fi
  # 3. Forget the old VM, so that the plan creates a new one.
  terraform -chdir=terraform state rm "$instance" > /dev/null
  echo "Removed $instance from state."
else
  echo "No $instance in state: nothing to terminate."
fi

# 4. Plan, and refuse anything that deletes or replaces a resource.
terraform -chdir=terraform plan -input=false -out=tfplan > /dev/null
terraform -chdir=terraform show -json tfplan > "$tmp/plan.json"
jq -r '.resource_changes[] | select(.change.actions != ["no-op"]) | "\(.change.actions | join(",")) \(.address)"' \
  "$tmp/plan.json"
jq -e --arg addr "$instance" '
  ([.resource_changes[] | select(.change.actions | index("delete"))] | length == 0) and
  ([.resource_changes[] | select(.address == $addr and .change.actions == ["create"])] | length == 1)
' "$tmp/plan.json" > /dev/null ||
  die "the plan must only create $instance and delete nothing"

# 5. Create it.
terraform -chdir=terraform apply -input=false tfplan
