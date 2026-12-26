#!/usr/bin/env bash
# Check committed secrets: bash check-secrets.sh [file...]
# Without arguments, checks every file.
# Prints file names only, never their contents, because logs are public. This
# runs after a push, so anything it catches is already public: revoke it.
set -euo pipefail

failed=0
bad() {
  echo "ERROR: $1: $2" >&2
  failed=1
}

# A binary age file whose recipients are all post-quantum.
post_quantum() {
  LC_ALL=C awk '
    NR == 1 { if ($0 != "age-encryption.org/v1") exit 1; next }
    /^--- / { ok = (n > 0); exit }
    /^-> /  { if ($2 != "mlkem768x25519") exit 1; n++ }
    END     { exit !ok }' "$1"
}

if (($# == 0)); then
  mapfile -d '' -t files < <(git ls-files -z --cached --others --exclude-standard)
  set -- "${files[@]}"
fi

for file in "$@"; do
  case $file in
    *.env) bad "$file" "env files are not committed" ;;
    */secrets/*)
      if [[ ! $file =~ ^deploy/hosts/[a-z0-9][a-z0-9-]*/secrets/[a-z0-9][a-z0-9-]*/[A-Z_][A-Z0-9_]*\.age$ ]]; then
        bad "$file" "not deploy/hosts/<box>/secrets/<app>/<NAME>.age"
      elif [[ ! -f $file || -L $file ]] || ! post_quantum "$file"; then
        bad "$file" "not a binary age file with only post-quantum recipients"
      fi
      ;;
  esac
  if [[ -f $file && ! -L $file ]] && LC_ALL=C grep -qE 'AGE-SECRET-KEY-(PQ-)?1[A-Z0-9]{20}' "$file"; then
    bad "$file" "holds an age private key"
  fi
done

exit "$failed"
