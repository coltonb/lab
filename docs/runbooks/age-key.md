# Create or rotate the age key

All VMs share one key to decrypt secrets. The private half is in OCI Vault, and
the public half is `deploy/age.recipient`.

## Before you start

Terraform is applied. Nothing is encrypted to the key yet ([#27](https://github.com/coltonb/lab/issues/27)).

## Steps

1. Run Actions > **age key** > **Run workflow** and approve it. Choose `create`
   the first time, `rotate` for a new key, or `show` to print the current one.
2. Commit the public key it prints as `deploy/age.recipient`.
3. After a rotation, include every secret encrypted again in the same pull
   request.

## Verify

`show` prints what is in `deploy/age.recipient`. A VM fetches the key when it
needs it, and its [status](check-vms.md) then has `"key": "ok"`.

## If it fails

`rotate` refuses until `deploy/age.recipient` matches the current key: run
`show` and commit it first. If a key may have leaked, rotating is not enough:
reissue every secret it opened, because old ciphertext stays in git history.
