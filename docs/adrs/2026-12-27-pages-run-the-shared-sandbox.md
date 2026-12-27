# Pages run the shared sandbox themselves

Superseded by [pages run the whole shared world](2026-12-27-pages-run-the-whole-shared-world.md).

## Context

The server of the shared sandbox sent every changed chunk about 20 times a
second. Online play was choppy, and on a slow or distant connection the messages
queued, so a player fell further and further behind. Delay on pouring is
acceptable; a world that doesn't move smoothly isn't.

## Decision

Each page simulates the chunks around its view, a little behind the server. The
server sends the pours with their ticks, and a digest of each changed chunk. A
page whose copy differs asks for that chunk again. Random numbers come from the
tick and the cell.

## Alternatives

- Send chunks faster, or compressed: the world still moves only as fast as
  messages arrive.
- Lockstep of the whole world: every phone would simulate all of it, and
  download it to join.
- Rollback: not needed while input may be delayed.

## Consequences

- The world moves as often as the page draws, and uses far less bandwidth.
- The page and the server must simulate alike. A change to the simulation raises
  the protocol's version, and online play is wrong until the server's new image
  is pinned.
- Edges of a page's copy drift, and are put right about twice a second.
- A page does more work, and keeps a grid the size of the shared world.
