# sand

A falling-sand toy with heat, at <https://lab-pages.coltonb.net/sand/>. The
simulation in [`src/world.rs`](src/world.rs) is plain Rust: each tick it spreads
heat, then lets each cell react and move. It is drawn from Rust too.

It shares a site with the page that [encrypts secrets](../github-pages/README.md),
so review any dependency as closely as one of that page's.

## Run locally

```sh
just apps/sand/build   # writes apps/sand/dist/
python3 -m http.server -d apps/sand/dist
```

## Release

Merging a change to `main` publishes it with the rest of the GitHub Pages site.
