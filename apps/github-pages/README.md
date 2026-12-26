# github-pages

This repo's GitHub Pages site. It has no server.

| Path        | App                                                                          |
| ----------- | ---------------------------------------------------------------------------- |
| `/`         | A list of the apps                                                           |
| `/encrypt/` | Encrypts a secret to `deploy/age.recipient`, so it can be committed by phone |
| `/wasm/`    | The [WASM demo](../wasm-demo/README.md)                                      |
| `/sand/`    | A [falling-sand toy](../sand/README.md)                                      |

To encrypt one, see [add a secret](../../docs/runbooks/add-secret.md).

The apps share one origin. What ends up in the encryption page can read what is typed into it, so keep the
dependencies few, and review changes to them.

## Run locally

```sh
pnpm install --ignore-scripts
pnpm test             # needs age on PATH
pnpm run build        # writes dist/
```
