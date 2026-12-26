# Roll back a deploy

When a change under `deploy/` broke something.

## Before you start

The pull request that caused it.

## Steps

1. Revert it: **Revert** on the merged pull request, then merge the new one.

## Verify

The VMs pick it up within about 20 minutes, even if the bad change took a tunnel
down, because they pull straight from GitHub.

## If it fails

A change to `deploy/agent/` can stop the poller, so it never sees the revert.
There is no fix through git yet ([#29](https://github.com/coltonb/lab/issues/29), [#32](https://github.com/coltonb/lab/issues/32)). After reverting,
[SSH](ssh.md) into each VM and run:

```sh
sudo git -C /opt/lab/repo fetch --depth=1 https://github.com/coltonb/lab.git main
sudo git -C /opt/lab/repo checkout --force --detach FETCH_HEAD
sudo bash /opt/lab/repo/deploy/agent/install.sh "$(cat /etc/lab/host)"
```
