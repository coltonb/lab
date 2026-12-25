# Agent instructions

## Pull requests

PR titles and commit messages follow Conventional Commits, with a lowercase
subject, e.g. `fix(adonis): handle empty replies`.

## Tools

[aqua](https://aquaproj.github.io) installs the command-line tools, pinned in
`aqua.yaml`. On Linux:

```sh
bash deploy/agent/install-aqua.sh ~/.local/bin
export PATH="$HOME/.local/bin:$(~/.local/bin/aqua root-dir)/bin:$PATH"
aqua install
```

On macOS, install aqua with `brew install aqua` instead.

A sandbox that only allows GitHub requests for this repo cannot look up build
attestations, and `aqua install` fails with a 403. There, and only there, set
this. CI checks the attestations, and these still require the committed
checksums:

```sh
export AQUA_DISABLE_GITHUB_ARTIFACT_ATTESTATION=true
export AQUA_ENFORCE_CHECKSUM=true AQUA_ENFORCE_REQUIRE_CHECKSUM=true
```

Tools the VMs need go in `deploy/agent/aqua.yaml`, which `aqua.yaml` imports.
After changing a version, update both checksum files and commit them:

```sh
aqua update-checksum -prune
AQUA_CONFIG="$PWD/deploy/agent/aqua.yaml" aqua update-checksum -prune
```

Dependabot does not update these, so versions are changed by hand.
