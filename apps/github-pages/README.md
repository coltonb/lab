# github-pages

This repo's whole GitHub Pages site: one page that encrypts a secret to
`deploy/age.recipient` in your browser, so that it can be committed from a
phone. It has no server. To use it, see
[add a secret](../../docs/runbooks/add-secret.md).

What ends up in the page can read what is typed into it, so keep the
dependencies few, and review changes to them.

## Run locally

```sh
npm ci --ignore-scripts
npm test              # needs age on PATH
npm run build         # writes dist/
```
