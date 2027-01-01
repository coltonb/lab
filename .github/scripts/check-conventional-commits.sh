#!/usr/bin/env bash
# Checks a pull request title with the commit-msg hook's linter and rules: see
# commitlint.config.mjs.
#
# Usage: check-conventional-commits.sh <pr-title>
set -euo pipefail

title="$1"

# What git and GitHub generate for a revert, or for a revert of a revert.
revert='^(Revert|Reapply) "(.+)"( \(#[0-9]+\))?$'

# Judge a generated revert by the subject being reverted.
subject=$title
while [[ $subject =~ $revert ]]; do
  subject=${BASH_REMATCH[2]}
done

if ! LINT_PR_TITLE=1 pnpm exec commitlint <<<"$subject"; then
  echo "::error::PR title does not follow Conventional Commits: $title"
  exit 1
fi
echo "The PR title follows Conventional Commits."
