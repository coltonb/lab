#!/usr/bin/env bash
# Checks that a pull request title follows Conventional Commits:
# https://www.conventionalcommits.org
# The title must also be all lowercase.
# Squash merges use the title as the commit message on main.
#
# Usage: check-conventional-commits.sh <pr-title>
set -euo pipefail

title="$1"

types='build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test'
# The description must not start or end with whitespace.
pattern="^(${types})(\([a-z0-9._/-]+\))?!?: [^[:space:]](.*[^[:space:]])?$"
# What git and GitHub generate for a revert, or for a revert of a revert.
revert='^(Revert|Reapply) "(.+)"( \(#[0-9]+\))?$'

# Judge a generated revert by the subject being reverted.
subject=$title
while [[ $subject =~ $revert ]]; do
  subject=${BASH_REMATCH[2]}
done

if [[ ! $subject =~ $pattern || $subject =~ [[:upper:]] ]]; then
  echo "::error::PR title does not follow Conventional Commits: $title"
  echo "Use <type>(optional scope): <description>, in lowercase, with a type of: ${types//|/, }."
  exit 1
fi
echo "The PR title follows Conventional Commits."
