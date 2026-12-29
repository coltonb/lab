# Roll back a deploy

When a change under `deploy/` broke something.

## Before you start

The pull request that caused it.

## Steps

1. Revert it: **Revert** on the merged pull request, then merge the new one.

For an app built here, reverting its source builds and pins a new image. To go
back sooner, first revert the `fix(deploy): pin` commit in a pull request. Then
revert the source too, and don't re-run the bad release, which would pin it
again.

## Verify

The VMs pick it up within about 5 minutes, even if the bad change took a tunnel
down, because they pull straight from GitHub. An old image has to download again,
as the VMs [remove unused ones](../../deploy/README.md#old-images), so a large one
takes longer and needs its registry to be up. Then
[check on them](check-vms.md).

## If it fails

A revert does not undo what a
[migration](../../deploy/README.md#migrations) did. Add another migration to put
it back.

A change to `deploy/agent/` can stop the poller, so it never sees the revert.
After merging the revert, [rotate each VM](rotate-vm.md): a new one installs from
`main`. As breakglass, [SSH](ssh.md) into it instead and run:

```sh
sudo git -C /opt/lab/repo fetch --depth=1 https://github.com/coltonb/lab.git main
sudo git -C /opt/lab/repo checkout --force --detach FETCH_HEAD
sudo bash /opt/lab/repo/deploy/agent/install.sh "$(cat /etc/lab/host)"
```
