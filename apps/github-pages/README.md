# github-pages

This repo's GitHub Pages site. It has no server.

| Path        | App                                                                          |
| ----------- | ---------------------------------------------------------------------------- |
| `/`         | A list of the apps                                                           |
| `/encrypt/` | Encrypts a secret to `deploy/age.recipient`, so it can be committed by phone |
| `/adonis/`  | The wiki of [adonis's game](../adonis/README.md#game)                        |
| `/sand/`    | A [falling-sand toy](../sand/README.md)                                      |

To encrypt one, see [add a secret](../../docs/runbooks/add-secret.md).

## Run locally

```sh
pnpm install --ignore-scripts
pnpm test             # needs age on PATH
pnpm run build        # writes dist/
```
