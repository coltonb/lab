# Pin our images

Superseded by [pin from the publish run](2026-12-28-pin-from-the-publish-run.md).

## Context

We ran images built here as `latest`. Any workflow can ask for `packages: write`,
including one on a branch that was never merged, so a branch could replace
`latest` and the VM would run it, with the app's secrets. We know of no setting
that limits a package's writers to `main`.

## Decision

Pin images built here as `tag@digest`, like every other image. Copy it by hand
from the publish run on `main`.

## Alternatives

- Sign build provenance and have the VM run only images built from `main`. It
  keeps one merge a release, but adds trust code on the VM, and we haven't
  checked that the VM can verify without a GitHub token.
- Have the publish workflow open the pin pull request. It saves copying, but
  still needs a second merge, and a job that can push and open pull requests.

## Consequences

- Only a merge changes what runs.
- A release takes two merges, and the digest is copied from a phone.
- A branch can still push images, which nothing runs unless someone pins one.
