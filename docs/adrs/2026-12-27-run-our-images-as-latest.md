# Run our images as latest

Superseded by [pin our images](2026-12-27-pin-our-images.md).

## Context

A release took two merges: the source, then a pull request copying the image's
`tag@digest` into the compose file. The second added no review, as a diff of two
hashes shows nothing to check. The owner works from a phone.

## Decision

Images built in this repo are published as `latest`, and the VMs pull them at
every poll. Third-party images stay pinned by digest.

## Alternatives

- Have the publish workflow open the pin pull request. It still needs a person to
  merge it.
- Merge that pull request automatically. It keeps the running version in git, but
  needs a bot that can push, open pull requests and merge them.

## Consequences

- Merging an app's source deploys it, with no second step.
- Git no longer says which image runs. The status file gives its source commit.
- Rolling back means reverting the source and building again, so it takes a build
  longer and needs the build to work.
- Whoever can push the `latest` tag can run code in that container, with its
  secrets, without a merge. That includes a workflow on any branch of this repo
  that asks for `packages: write`.
- An image that fails its healthcheck replaces one that worked. The run fails,
  and nothing rolls it back by itself.
