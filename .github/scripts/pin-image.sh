#!/usr/bin/env bash
# Open, or update, the pull request that pins an image in the compose files.
#
# Usage: pin-image.sh <image>:<commit>@<digest>
set -euo pipefail

ref=$1
[[ $ref =~ ^(ghcr\.io/[a-z0-9-]+/([a-z0-9-]+)):([0-9a-f]{40})@sha256:[0-9a-f]{64}$ ]] ||
  { echo "ERROR: not an image reference: $ref" >&2; exit 1; }
image=${BASH_REMATCH[1]} name=${BASH_REMATCH[2]} commit=${BASH_REMATCH[3]}
branch=pin/$name
title="chore(deploy): pin $name ${commit:0:7}"

mapfile -t files < <(grep -l "image: $image:" deploy/hosts/*/compose.yaml)
if ((${#files[@]} == 0)); then
  echo "No compose file pins $image yet, so there is nothing to open."
  exit 0
fi
sed -i "s|image: $image:.*|image: $ref|" "${files[@]}"
if git diff --quiet; then
  echo "Already pinned."
  exit 0
fi

git switch --quiet --force-create "$branch"
git -c user.name='github-actions[bot]' \
  -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
  commit --quiet --all --message="$title"
git push --quiet --force origin "$branch"

body="Built from $commit. Merging deploys it: the VMs pull \`main\` and apply it as root."
pulls=repos/$GITHUB_REPOSITORY/pulls
number=$(gh api "$pulls?state=open&head=$GITHUB_REPOSITORY_OWNER:$branch" --jq '.[0].number // empty')
if [[ -n $number ]]; then
  gh api --method PATCH "$pulls/$number" -f title="$title" -f body="$body" --silent
elif ! gh api "$pulls" -f title="$title" -f head="$branch" -f base=main -f body="$body" --silent; then
  echo "::error::Pushed $branch but could not open its pull request. Turn on Settings >" \
    "Actions > General > Allow GitHub Actions to create and approve pull requests."
  exit 1
fi
# A pull request that Actions opens does not start CI by itself.
gh workflow run ci.yml --ref "$branch"
