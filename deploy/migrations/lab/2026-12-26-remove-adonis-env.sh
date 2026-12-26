#!/usr/bin/env bash
# Remove the adonis env file that was placed by hand, once the bot runs on the
# one assembled from git. See docs/runbooks/add-secret.md.
set -euo pipefail

# Overridable for testing.
old=${LAB_OLD_ADONIS_ENV:-/etc/lab/adonis.env}
new=${LAB_ENV_DIR:-/etc/lab/env}/adonis.env
state=${LAB_STATE_DIR:-/var/lib/lab-deploy}

waiting() {
  echo "Waiting: $*"
  exit 75
}

[[ -e $old ]] || exit 0

tree=$(git rev-parse --verify HEAD:deploy/hosts/lab)
read -r applied _ < "$state/apps" 2>/dev/null || waiting "the apps are not applied"
[[ $applied == "$tree" ]] || waiting "the apps are not applied"
[[ -s $new ]] || waiting "there is no $new"
health=$(docker inspect --type container --format '{{.State.Health.Status}}' lab-apps-adonis-1) ||
  waiting "there is no adonis container"
[[ $health == healthy ]] || waiting "adonis is $health"

rm -f -- "$old"
echo "Removed $old."
