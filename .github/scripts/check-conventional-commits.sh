#!/usr/bin/env bash
# Checks that a pull request's title and commit subjects follow Conventional
# Commits: https://www.conventionalcommits.org
#
# Usage: check-conventional-commits.sh <base-sha> <head-sha> <pr-title>
set -euo pipefail

base="$1"
head="$2"
title="$3"

types='build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test'
pattern="^(${types})(\([a-z0-9._/-]+\))?!?: .+"

failed=0

check() {
  if [[ ! $2 =~ $pattern ]]; then
    echo "::error::$1 does not follow Conventional Commits: $2"
    failed=1
  fi
}

# The PR title becomes the squash-merge commit, so it must pass too.
check "PR title" "$title"

# Subjects of the commits in the PR; merge commits are skipped.
while IFS= read -r subject; do
  check "Commit" "$subject"
done < <(git log --no-merges --format=%s "$base..$head")

if [[ $failed -ne 0 ]]; then
  echo "Use <type>(optional scope): <description>, with a type of: ${types//|/, }."
  exit 1
fi
echo "All commit subjects and the PR title follow Conventional Commits."
