# Pages run the whole shared world

## Context

[Pages ran the chunks around their view](2026-12-27-pages-run-the-shared-sandbox.md).
Their copies went wrong at the edges, where things flowed in from chunks they
didn't have or piled up on their way out, so chunks were asked for again for as
long as the flow lasted. Leaving the ones out of sight wrong let the errors
spread into view, and cost more requests than it saved.

## Decision

Each page gets the whole world once, then every pour with its tick, and runs all
of it. A digest of some chunks in each message, taking turns, shows if a copy has
come out different, and then the page gets the world again.

## Alternatives

- A wider margin around the view: it delays the errors, and doesn't stop them.
- Rollback: not needed while input may be delayed.

## Consequences

- No edges, so a copy is exact, and little is sent once a page has joined.
- Joining downloads the world.
- Every page simulates all that is happening, in sight or not. A device that
  can't keep up leaves the shared world.
- The page and the server must simulate alike. A change to the simulation raises
  the protocol's version, and online play is wrong until the server's new image
  is pinned.
