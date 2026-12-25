#!/usr/bin/env bash
# Make a new age key for the boxes, wrapped by the KMS key. Run it in OCI Cloud
# Shell, which is already signed in, from a clone of this repo:
#   bash deploy/new-key.sh <KMS key OCID> <vault cryptographic endpoint>
# It writes two files to commit. Both are safe to publish, and the private key
# is never shown.
set -euo pipefail

key_id=${1:?usage: new-key.sh <key OCID> <cryptographic endpoint>}
endpoint=${2:?usage: new-key.sh <key OCID> <cryptographic endpoint>}
deploy=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

tools=$(mktemp -d)
# In memory, for the files that hold the private key.
secret=$(mktemp -d -p /dev/shm)
trap 'rm -rf -- "${tools:?}" "${secret:?}"' EXIT

bash "$deploy/agent/install-aqua.sh" "$tools"
AQUA_ROOT_DIR=$tools/root AQUA_CONFIG=$deploy/agent/aqua.yaml "$tools/aqua" install
AQUA_ROOT_DIR=$tools/root AQUA_CONFIG=$deploy/agent/aqua.yaml "$tools/aqua" cp -o "$tools" age-keygen

umask 077
"$tools/age-keygen" -pq -o "$secret/identity"
recipient=$("$tools/age-keygen" -y "$secret/identity")
printf '{"keyId": "%s", "plaintext": "%s"}\n' "$key_id" "$(base64 -w0 < "$secret/identity")" > "$secret/request.json"
wrapped=$(oci kms crypto encrypt --endpoint "$endpoint" \
  --from-json "file://$secret/request.json" --query data.ciphertext --raw-output)
[[ -n $wrapped ]]

printf '%s\n' "$recipient" > "$deploy/age.recipient"
printf '%s\n' "$wrapped" > "$deploy/age.key.kms"
echo "Wrote deploy/age.recipient and deploy/age.key.kms. Commit both."
