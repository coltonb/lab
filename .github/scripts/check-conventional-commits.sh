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
# The description must not start or end with whitespace.
pattern="^(${types})(\([a-z0-9._/-]+\))?!?: [^[:space:]](.*[^[:space:]])?$"
# What git and GitHub generate for a revert, or for a revert of a revert.
revert='^(Revert|Reapply) "(.+)"( \(#[0-9]+\))?$'

failed=0

check() {
  local subject=$2
  # Judge a generated revert by the subject being reverted.
  while [[ $subject =~ $revert ]]; do
    subject=${BASH_REMATCH[2]}
  done
  if [[ ! $subject =~ $pattern ]]; then
    echo "::error::$1 does not follow Conventional Commits: $2"
    failed=1
  fi
}

# The PR title becomes the squash-merge commit, so it must pass too.
check "PR title" "$title"

# Subjects of the commits in the PR; merge commits are skipped.
# Read into a variable first so that a failing git log fails the check. The hash
# keeps a commit with an empty subject from disappearing.
commits=$(git log --no-merges --format='%h %s' "$base..$head")
while read -r hash subject; do
  [[ -z $hash ]] || check "Commit $hash" "$subject"
done <<<"$commits"

if [[ $failed -ne 0 ]]; then
  echo "Use <type>(optional scope): <description>, with a type of: ${types//|/, }."
  exit 1
fi
echo "All commit subjects and the PR title follow Conventional Commits."
