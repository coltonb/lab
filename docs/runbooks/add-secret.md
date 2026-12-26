# Add or rotate a secret

When an app needs a value that must not be readable in the repo, such as a token.
When done, the VM has decrypted it and the app uses it.

## Before you start

- [GitHub Pages is set up](setup.md) and the page has been published.
- The app reads the secret: its service has
  `env_file: [{path: /etc/lab/env/<app>.env, format: raw, required: false}]`,
  and it exits when the value is missing.

## Steps

1. Issue the new value. Some services, such as Discord, drop the old one at once,
   so the app is down until the VM deploys.
2. Open `https://coltonb.github.io/lab/encrypt/`.
3. Enter the value, select **Encrypt**, then **Copy**.
4. Give the text to an agent and say which app and variable it is for, or commit
   it yourself: decode it from base64 into
   `deploy/hosts/<box>/secrets/<app>/<VARIABLE>.age`.
5. Merge the pull request. Only merge values you encrypted: anyone can encrypt to
   a public key.

## Verify

The app works.

Encrypting the same value gives different text each time, so you can't compare
files to check a value.

## If it fails

Encrypt a new value and merge it. Don't revert a rotation: that brings back the
old, likely revoked value.
