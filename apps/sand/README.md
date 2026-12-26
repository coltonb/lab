# sand

A falling-sand toy with heat, in an endless world, at
<https://lab-pages.coltonb.net/sand/>. It is all Rust but for the input and the
frame loop:

- [`src/world.rs`](src/world.rs) simulates a grid. Each tick it spreads heat,
  then lets cells react and move, but only in chunks where something is
  happening.
- [`src/map.rs`](src/map.rs) keeps that grid around the view, generates terrain,
  and remembers the chunks you change until the page is closed.
- [`src/screen.rs`](src/screen.rs) sends the view to the GPU, where
  [`src/draw.glsl`](src/draw.glsl) colours it.

It shares a site with the page that [encrypts secrets](../github-pages/README.md),
so review any dependency as closely as one of that page's.

## Run locally

```sh
just apps/sand/build   # writes apps/sand/dist/
python3 -m http.server -d apps/sand/dist
```

## Release

Merging a change to `main` publishes it with the rest of the GitHub Pages site.
