# Add or replace the release key

The deploy key that lets a publish run on `main` pin its image there. Whoever has
it can push anything to `main`. Replacing it hasn't been tried.

## Before you start

Admin rights on this repository, and somewhere to make an SSH key pair with no
passphrase, such as `ssh-keygen -t ed25519`.

## Steps

1. Settings > Environments: create `release`, set **Deployment branches and
   tags** to **Selected branches and tags**, and add the branch `main` only.
2. Add the private key to it as the environment secret `DEPLOY_KEY`, never as a
   repository secret.
3. Settings > Deploy keys: add the public key with **Allow write access**.
4. Delete any other deploy key that can write: the ruleset lets them all bypass.

## Verify

Actions > **adonis** > **Run workflow**. Its `pin` job passes.

## If it fails

The `pin` job fails, and the running image stays. Delete the deploy key to stop
all pins.
