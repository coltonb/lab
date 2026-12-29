# Check on the VMs

After a merge under `deploy/`, or when something looks wrong. When done, you know
what each VM last applied and whether it worked.

## Before you start

A browser. Nothing to sign in to.

## Steps

1. Open `https://lab.<your domain>/status/status.json` and
   `https://lab-micro.<your domain>/status/status.json`.
2. Read the fields with the table in
   [deploy/README.md](../../deploy/README.md#status).

## Verify

`result` is `ok`, `time` is under 10 minutes old, and `commit` is the latest on
`main`.

## If it fails

- No page, or an old `time`: the VM has stopped polling or its site is down.
- `failed`: `parts`, `pending` and `unhealthy` say what. For a bad change,
  [roll back](roll-back.md). For more, [read the logs](read-logs.md) of `lab`;
  those of `lab-micro` need [SSH](ssh.md).
