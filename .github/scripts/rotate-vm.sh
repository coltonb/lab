#!/usr/bin/env bash
# Replace one VM with a new one: rotate-vm.sh lab|lab-micro
#
# Needs a signed-in oci and terraform initialised in terraform/. Logs are public,
# so this prints only resource IDs and planned actions, never the plan itself.
#
# The instance is terminated outside Terraform and removed from state, so
# prevent_destroy never has to be lifted. Terraform then plans only a create.
# The tunnel token stays: it is rotated through git.
set -euo pipefail

vm=${1:?usage: rotate-vm.sh lab|lab-micro}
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

instance_id=$(state_id oci_core_instance "$short")

# 1. Preflight: refuse to touch anything if main would already delete something
#    or the plan does not work.
terraform -chdir=terraform plan -input=false -out="$tmp/preflight" > /dev/null
check_no_deletes "$tmp/preflight"
echo "Preflight plan has no deletions."

# 2. Terminate the VM and its boot volume, unless it is already gone.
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

# 3. Forget the old VM, so that the plan creates a new one.
if [[ -n $instance_id ]]; then
  terraform -chdir=terraform state rm "$instance" > /dev/null
  echo "Removed $instance from state."
fi

# 4. Plan again, and refuse anything that deletes or replaces a resource.
terraform -chdir=terraform plan -input=false -out="$tmp/tfplan" > /dev/null
check_no_deletes "$tmp/tfplan"
jq -e --arg addr "$instance" \
  '[.resource_changes[] | select(.address == $addr and .change.actions == ["create"])] | length == 1' \
  "$tmp/plan.json" > /dev/null || die "the plan must create $instance"

# 5. Create it.
terraform -chdir=terraform apply -input=false "$tmp/tfplan"
