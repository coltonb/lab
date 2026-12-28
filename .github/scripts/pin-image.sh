#!/usr/bin/env bash
# Pin an image built here in the compose files that run it, and push that to
# main: pin-image.sh <image> <commit> <digest>
#
# Runs in a clone of main that can push, with its whole history. The image is
# named without a tag, e.g. ghcr.io/owner/app, and <commit> is what it was built
# from. A pin only moves to a later commit, so that builds can finish in any
# order. See docs/adrs/2026-12-28-pin-from-the-publish-run.md.
set -euo pipefail

image=${1:?usage: pin-image.sh <image> <commit> <digest>}
commit=${2:?}
digest=${3:?}
attempts=5

die() {
  echo "::error::$*"
  exit 1
}

[[ $image =~ ^ghcr\.io/[a-z0-9-]+/[a-z0-9-]+$ ]] || die "not an image built here: $image"
[[ $commit =~ ^[0-9a-f]{40}$ ]] || die "not a commit: $commit"
[[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || die "not a digest: $digest"

# A pinned line, capturing the commit in its tag.
pin="^ +image: ${image//./\\.}:([0-9a-f]{40})@sha256:[0-9a-f]{64}$"

for ((attempt = 1; attempt <= attempts; attempt++)); do
  git fetch --quiet origin main
  git checkout --quiet --force --detach FETCH_HEAD

  found=0
  for file in deploy/hosts/*/compose.yaml; do
    current=$(sed -nE "s#$pin#\1#p" "$file")
    [[ -n $current ]] || continue
    [[ $current =~ ^[0-9a-f]{40}$ ]] || die "$file pins $image more than once"
    found=1
    if [[ $current == "$commit" ]]; then
      echo "$file already pins $commit."
      continue
    fi
    later=0
    git merge-base --is-ancestor "$current" "$commit" || later=$?
    ((later <= 1)) || die "$file pins $current, which is not on main"
    if ((later == 1)); then
      echo "$file pins $current, which is not older than $commit. Leaving it."
      continue
    fi
    sed -i -E "s#^( +image: ${image//./\\.}):[0-9a-f]{40}@sha256:[0-9a-f]{64}\$#\1:$commit@$digest#" "$file"
    git add -- "$file"
  done

  # A new app has no line yet: its first pin is added by hand.
  if ((found == 0)); then
    echo "No compose file pins $image. To run it, pin $image:$commit@$digest."
    exit 0
  fi
  if git diff --cached --quiet; then
    exit 0
  fi

  git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit --quiet --message "fix(deploy): pin ${image##*/} built from ${commit:0:7}"
  # Refused if main moved since the fetch: start again from the new one.
  if git push --quiet origin HEAD:main; then
    echo "Pinned $image:$commit@$digest."
    exit 0
  fi
  echo "Could not push, attempt $attempt of $attempts."
  sleep "${PIN_RETRY_SECONDS:-$attempt}"
done

die "could not push the pin to main"
