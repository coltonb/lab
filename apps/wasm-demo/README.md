# wasm-demo

A Mandelbrot explorer in Rust, compiled to WebAssembly, at
<https://coltonb.github.io/lab/wasm/>. It is a member of the repo's Cargo
workspace, so its lock file is at the root.

`wasm-bindgen` generates the JavaScript that loads it. The library's version in
`Cargo.toml` and the CLI's in `aqua.yaml` must match, so update them together.
It shares a site with the page that
[encrypts secrets](../github-pages/README.md), so review any dependency as
closely as one of that page's.

## Run locally

```sh
just apps/wasm-demo/build   # writes apps/wasm-demo/dist/
python3 -m http.server -d apps/wasm-demo/dist
```

## Release

Merging a change to `main` publishes it with the rest of the GitHub Pages site.
