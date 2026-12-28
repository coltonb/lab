# Pin from the publish run

## Context

Images built here are [pinned by digest](2026-12-27-pin-our-images.md), which
took a second pull request for every release, copied by hand. There was nothing
in it to review, and until it merged the page and the sandbox server could
disagree.

## Decision

After a publish on `main`, a job of its own writes the `tag@digest` to the
compose file and pushes it to `main`. It pushes with a deploy key, which may
bypass the ruleset's pull request and status check rules. The key is a secret of
the `release` environment, which only `main` may use.

A pin only moves to a later commit, so builds may finish in any order.

## Alternatives

- Have the workflow open the pin pull request. No key that bypasses the rules,
  but every release still needs a person.
- Have the VMs follow a protected tag. A tag rule limits who moves it, not from
  which branch, and the digest is only known after the merge, so the workflow
  would have to tag a commit that isn't on `main`.
- Have the VMs run only images with build provenance from `main`. It adds trust
  code on the VMs.
- A merge queue. It orders merges, not the builds after them, and GitHub only
  offers it to organizations.

## Consequences

- One merge releases, and git still says what runs.
- Whoever has the deploy key can push anything to `main`, and so has root on both
  VMs.
- The bypass is for every deploy key of the repository, so it may have no other
  that can write.
- The pin commit is checked after it lands, not before.
- A branch can still push images, which nothing runs.
