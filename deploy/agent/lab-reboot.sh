#!/usr/bin/env bash
# Reboot this box if an update needs it. Installed as /usr/local/sbin/lab-reboot
# and run by lab-reboot.timer on Tuesdays. Waits for a poller run in progress,
# so that a reboot does not cut a deploy short.
set -euo pipefail

# Overridable for testing.
lock=${LAB_LOCK:-/run/lock/lab-deploy.lock}
flag=${LAB_REBOOT_REQUIRED:-/var/run/reboot-required}

exec 9>"$lock"
flock -w 900 9 || { echo "ERROR: a deploy is still running; not rebooting." >&2; exit 1; }

if [[ ! -e $flag ]]; then
  echo "No reboot needed."
  exit 0
fi

echo "Rebooting for an update."
systemctl reboot
