# wasm-demo

An endless Mandelbrot zoom, run by Rust and drawn on the GPU, compiled to WebAssembly, at
<https://lab-pages.coltonb.net/wasm/>. It is a member of the repo's Cargo
workspace, so its lock file is at the root.

[`tools/wasm-bindgen`](../../tools/wasm-bindgen/src/main.rs) generates the
JavaScript that loads it. It shares a site with the page that
[encrypts secrets](../github-pages/README.md), so review any dependency as
closely as one of that page's.

## Run locally

```sh
just apps/wasm-demo/build   # writes apps/wasm-demo/dist/
python3 -m http.server -d apps/wasm-demo/dist
```

## Release

Merging a change to `main` publishes it with the rest of the GitHub Pages site.
