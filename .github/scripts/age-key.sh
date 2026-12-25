#!/usr/bin/env bash
# Manage the age key that the boxes decrypt with, in OCI Vault.
# Usage: age-key.sh show|create|rotate
#
# Needs a signed-in oci, age-keygen and COMPARTMENT_OCID. Logs are public, so
# this prints only the public key.
set -euo pipefail

action=${1:?usage: age-key.sh show|create|rotate}
compartment=${COMPARTMENT_OCID:?}
name=lab-age-key
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

die() {
  echo "::error::$*"
  exit 1
}

# In memory, for the files that hold the private key.
tmp=$(mktemp -d -p /dev/shm)
trap 'rm -rf -- "${tmp:?}"' EXIT
umask 077

# The IDs that match a query, joined by commas. Deleted things don't count.
ids() {
  local field=$1 filter=$2
  shift 2
  oci "$@" --compartment-id "$compartment" --all --raw-output \
    --query "join(',', data[?$filter].\"$field\" || \`[]\`)"
}

# Set vault, and secret to the key's secret or nothing.
find_secret() {
  local endpoint key_filter="\"display-name\"=='lab' && \"lifecycle-state\"=='ACTIVE'"
  vault=$(ids id "$key_filter" kms management vault list)
  [[ -n $vault && $vault != *,* ]] || die "expected one active vault named lab; has Terraform been applied?"
  secret=$(ids id "\"lifecycle-state\"=='ACTIVE'" vault secret list --vault-id "$vault" --name "$name")
  [[ $secret != *,* ]] || die "more than one secret named $name"
  [[ $action != create ]] || {
    endpoint=$(ids management-endpoint "$key_filter" kms management vault list)
    master=$(ids id "\"display-name\"=='lab-age' && \"lifecycle-state\"=='ENABLED'" \
      kms management key list --endpoint "$endpoint")
    [[ -n $master && $master != *,* ]] || die "expected one enabled key named lab-age"
  }
}

# Set recipient to the public half of a key file, or fail.
public_of() {
  recipient=$(age-keygen -y "$1") || die "could not read the key"
  [[ $recipient == age1pq1* ]] || die "that is not a post-quantum age key"
}

public_of_current() {
  oci secrets secret-bundle get --secret-id "$secret" --stage CURRENT \
    --query 'data."secret-bundle-content".content' --raw-output | base64 -d > "$tmp/current" ||
    die "could not read the current key"
  public_of "$tmp/current"
}

# Make a key, and set content to it in base64.
generate() {
  age-keygen -pq -o "$tmp/identity"
  content=$(base64 -w0 < "$tmp/identity")
}

publish() {
  {
    echo "Commit this line as \`deploy/age.recipient\`:"
    echo
    echo '```'
    echo "$recipient"
    echo '```'
  } | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
}

case $action in
  show)
    find_secret
    [[ -n $secret ]] || die "there is no key yet; run create"
    public_of_current
    publish
    ;;
  create)
    find_secret
    [[ -z $secret ]] || die "the key already exists; use show or rotate"
    generate
    printf '{"compartmentId": "%s", "vaultId": "%s", "keyId": "%s", "secretName": "%s", "secretContentContent": "%s"}\n' \
      "$compartment" "$vault" "$master" "$name" "$content" > "$tmp/request.json"
    oci vault secret create-base64 --from-json "file://$tmp/request.json" \
      --wait-for-state ACTIVE > /dev/null
    public_of "$tmp/identity"
    publish
    ;;
  rotate)
    find_secret
    [[ -n $secret ]] || die "there is no key yet; run create"
    # Boxes can fall back one version only, so never get two ahead of main.
    public_of_current
    [[ -s $repo/deploy/age.recipient && $recipient == "$(cat "$repo/deploy/age.recipient")" ]] ||
      die "deploy/age.recipient is not the current key; run show and commit it first"
    generate
    printf '{"secretId": "%s", "secretContentContent": "%s"}\n' "$secret" "$content" > "$tmp/request.json"
    oci vault secret update-base64 --force --from-json "file://$tmp/request.json" \
      --wait-for-state ACTIVE > /dev/null
    public_of "$tmp/identity"
    publish
    echo "Every secret must now be encrypted again, in the same pull request."
    ;;
  *) die "unknown action: $action" ;;
esac
