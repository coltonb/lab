# sand

A falling-sand toy with heat, at
<https://lab-pages.coltonb.net/sand/>. Rust simulates and draws, and the page around
it is TypeScript:

- [`core/src/world.rs`](core/src/world.rs) simulates a grid. Each tick it
  spreads heat, then lets cells react and move, but only in chunks where
  something is happening. It also works the machines: walls, lifts, hoppers and
  belts, each made of blocks on one grid over the whole world. A drag
  lays a line of them, or takes down a rectangle. A belt runs the way it was
  dragged, and turns round a belt it is dragged over. They only go where there is
  nothing that stands still, apart from pipework. What is loose where one is
  built stays, and the machine isn't there for it until it has gone. Erasing
  leaves them be. A new
  lift gets a hopper on top, facing the side of its block that the finger left
  the screen on. A brush that moves pours along the line it took since the last
  tick. Lava stays hot for good, bakes a rim of the stone beside it into obsidian, which nothing melts, no heat crosses and which may hold a diamond, and sets to stone where water touches it. Iron and copper ore and their deposits, metal and glass melt when hot enough, flow thickly, and freeze back into what they were once cool or wet, a cell for a cell with the ore it held, as [`world/melt.rs`](core/src/world/melt.rs) says. Coal with air beside it burns up into smoke. A heater and a cooler hold their temperatures, a drain swallows what
  moves next to it, and a spout pours water or sand from below itself for as long
  as there is room. Powder that goes off throws the loose cells around it.
- [`core/src/world/motion.rs`](core/src/world/motion.rs) moves loose cells.
  One at rest falls, piles and flows a cell at a time. It and every gas is
  headed left or right, at random at first, then the way it last went, and takes
  that side when it can. A liquid or gas with nowhere else to go keeps going
  along, and turns round when stopped, so open water never comes to rest. One
  with a velocity
  speeds up under gravity, flies, and splashes, scatters or bounces where it
  comes down, each material in its own way, as its row in
  [`world/materials.rs`](core/src/world/materials.rs) says. A
  lift takes grains up, and tosses what reaches its top a little way, to the
  side it is headed. A hopper is a lift that throws it aslant instead, to the
  left or the right. To a liquid neither is there. A belt carries the whole pile on it, but of
  a liquid only the bottom, and throws it off the end. Velocities are whole
  numbers, so every copy of a world gets the same.
- [`core/src/world/body.rs`](core/src/world/body.rs) keeps rigid bodies, which
  only glass is so far, and moves them with [Rapier](https://rapier.rs). Glass
  drawn or melted sets for a moment, then falls, turns and tips over. A hard
  landing or a blast cracks it into smaller bodies and shards. To the rest of
  the world a body is ordinary cells. A fast body ploughs through grains, and a
  slow one rests on them. A piece crushes to shards under enough glass and
  grains. Belts don't carry bodies and lifts don't hold them.
- [`core/src/world/pipe.rs`](core/src/world/pipe.rs) works the pipes. An intake
  moves the liquid in or beside it to an empty place in or beside an outlet that
  pipe joins it to, at any distance and height. Nothing holds anything on the way,
  so an intake only takes what there is room for. A bare end of pipe is closed. An
  intake or an outlet built on a pipe takes its place. Pipework is a layer behind
  everything else: it is in nothing's way, and can be built behind walls and
  machines. It shows through water and other thin things. All three have a menu of
  their own, with a deconstruction that takes only them, and while that menu's
  tool is in use each run of joined pipework is drawn over the world in a colour
  of its own ([`src/overlay.rs`](src/overlay.rs)).
- [`core/src/world/drill.rs`](core/src/world/drill.rs) works the drills, which
  are built like other machines, and send a drill string straight down. What the
  end cuts comes up into the pan on top, for lifts to take away, and they wait
  while the pan is full. An ore deposit gives as many cells as it was made with.
  The second mark is wider, faster and deeper than the first.
- [`core/src/world/inspect.rs`](core/src/world/inspect.rs) answers the inspect
  tool: a tap takes all that touches it of one material, or a whole drill. The
  search stops a way past the view, and says so.
- [`core/src/map.rs`](core/src/map.rs) makes the world from a random seed, as
  large for one player as for all, and then runs it for a while before anyone
  plays, so that liquids have come to rest and the rock by the lava has baked.
  It is run, not worked out, so that the game's own rules say how it looks. Then
  it is put to sleep, as some water and steam never stop. The page shows how far
  it has got, and [keeps its world](web/src/store.ts) in the browser.
- [`src/screen.rs`](src/screen.rs) sends the view to the GPU, where
  [`src/draw.glsl`](src/draw.glsl) colours it, with the sky, its clouds and
  the light that open air, fire and lava cast. The sky goes by how high a row of
  the world is, not by what is over it, so that digging and falling grains cast
  no shadows. Each machine is a tile of a
  block's cells in [`src/art.rs`](src/art.rs), and the same shader draws the
  build menu's icons from the little worlds in [`src/icon.rs`](src/icon.rs).
- [`web/`](web/src/main.ts) holds the menus, takes the touches and keeps time.
  The interface looks built from cells, like the world:
  [`theme.css`](web/theme.css) names the colours and sizes,
  [`ui.css`](web/ui.css) draws the panels, buttons and sliders with them, and
  [`style.css`](web/style.css) places them.

## Shared world

**Play online** connects to `wss://lab.coltonb.net/sand`, which
[nginx on `lab`](../../deploy/hosts/lab/nginx/default.conf) passes to the server.
[`server/`](server/src/main.rs) simulates one world, which stands still while no one
is connected, to spare the CPU.
The page gets all of it when it joins, then runs the same simulation a little
behind the server, so it moves as smoothly as the solo world
([`src/remote.rs`](src/remote.rs)). Over WebSockets, as in
[`core/src/protocol.rs`](core/src/protocol.rs), the server says how far it has
got and what was poured on which tick, with a digest of a few chunks, and of how
the rigid bodies move, each time. A page whose copy has another digest gets the
world again. Random numbers come from the tick and the cell, so that a copy gets
the same ones, and Rapier is built to come to the same on every machine, which
[a test](core/tests/determinism.rs) holds it to. The menu can show, over
the world, how long a tick takes the device. One
that can't keep up with the server leaves the shared world.

Each of the others shows as a dot where the middle of their view is, with their
nickname, or at the edge of the screen towards them. It is faint, so as not to
hide the world. The page asks for a nickname before joining, and the menu
changes it. The browser remembers it, with a number made up once that gives the
dot its colour. Names are kept short, and to letters, digits and a little
punctuation, by the same code in the page and the server, and are only ever
shown as text. Nothing checks who anyone is: two can share a name, or copy a
colour. The server takes the middle from what each page already says it sees,
and tells the others at a limited rate. It forgets a player when they leave, and
hides one who has been quiet for a while.

A page that loses its connection, or was hidden for more than a few seconds,
connects again and gets the world afresh. It goes back to its own world only if
the server stays out of reach.

A change to how the world is simulated has to raise the protocol's `VERSION` too,
or old and new will keep correcting each other.

Anyone can join, so it limits players, message sizes and pouring, and counts a
large rectangle as more than one pour. It logs joins, refusals, errors and ticks
that run over.

It also serves [metrics](server/src/metrics.rs) at `/metrics`, on a port of their
own that nginx doesn't pass on, so only what shares a network with the server can
read them. Refusals that nginx makes are not among them.

The page is published when a change merges, but the server only once its image is
built and pinned, a few minutes later. So the server says which version of the protocol it speaks, and the page
warns when it isn't its own. The saved world has
[a format of its own](core/src/save.rs).

| Variable      | Value                                                       |
| ------------- | ----------------------------------------------------------- |
| `SAND_ORIGIN` | the only website whose pages may connect; unset allows any  |
| `SAND_WORLD`  | a file to keep the world in; unset starts afresh every time |

The world is saved there now and then, so a restart loses at most the time since. A
file that isn't a saved world is renamed to `<name>.unreadable-<time>` and kept,
and one that can't be read stops the server. On
`lab` it is on a volume: it outlives restarts and reboots, but not the VM. To
start a new world, change the number in the file's name in
[the compose file](../../deploy/hosts/lab/compose.yaml).

A merge to `main` publishes an arm64 image to `ghcr.io/coltonb/sand-server`, and
the same workflow then pins it in
[the compose file](../../deploy/hosts/lab/compose.yaml) on `main`, which
deploys it.

## Performance

A tick has 16.7 ms, and the server has one ARM CPU. Every cell of an awake chunk
is looked at, so the cheap way past one that nothing can happen to matters as
much as the work on the rest. Heat is only spread in chunks that aren't at
exactly the room's temperature in and around them. While ticks take longer than
`BUSY` in [the server](server/src/main.rs), by its own clock, it refuses pouring.
Heat close to the room's temperature is rounded off to it, as a chunk left a
fraction of a degree off would never be skipped again.

`moon run sand-perf:test` runs [busy scenes](core/tests/scenes/mod.rs) and fails
if they take more [work](core/tests/perf.rs) than their limits: chunks awake,
cells that might have acted, chunks that heat was spread in, rigid bodies moving,
and ticks until asleep. Those are the same on every machine. They miss each cell getting slower,
so it also prints how long a tick takes, here and on `main`, without failing on
it.

## Run locally

```sh
pnpm install
moon run sand:build    # writes apps/sand/dist/
python3 -m http.server -d apps/sand/dist
```

`moon run sand:ui` drives the page in a browser, with the server, and leaves
screenshots in `apps/sand/screenshots/`. `just check` doesn't run it; CI does.
Tests play in [one fixed world](core/examples/world.rs), as settling one in a
browser is slow, except the one about making a world.

## Release

Merging a change to `main` publishes it with the rest of the GitHub Pages site.
