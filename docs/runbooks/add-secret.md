# Add or rotate a secret

When an app needs a value that must not be readable in the repo, such as a token.
When done, the VM has decrypted it and the app uses it.

**Not tried yet.** No rotation has been verified on a VM.

## Before you start

- [GitHub Pages is set up](setup.md) and the encrypt page has been published.
- The app reads the secret: its service has
  `env_file: [{path: /etc/lab/env/<app>.env, format: raw, required: false}]`,
  and it exits when the value is missing.

## Steps

1. Issue the new value. Some services, such as Discord, drop the old one at once,
   so the app is down until the VM deploys.
2. Open `https://coltonb.github.io/lab/`.
3. Choose the VM, enter the app, variable and value, and select **Encrypt**, then
   **Copy**.
4. Give the text to Claude, or commit it yourself: the first line is the file's
   path, and the rest is its contents in base64, to be decoded.
5. Merge the pull request. Only merge values you encrypted: anyone can encrypt to
   a public key.

## Verify

The app works.

## If it fails

Encrypt a new value and merge it. Don't revert a rotation: that brings back the
old, likely revoked value.
