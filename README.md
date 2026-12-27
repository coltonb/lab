# lab

A personal lab for trying out technologies, cloud services and ideas.

## How changes land

- Work on a branch and open a pull request. Merging to `main` is the only
  approval: nothing asks again.
- For changes under `terraform/`, GitHub Actions then plans and applies at once.
- For changes under `deploy/`, the VMs pull `main` every 3 minutes and apply it
  as root. Merging there is the same as running code on the VMs.
- For apps with a server, merging publishes an image that the VMs then run.

## Layout

| Path                 | Contents                                                                                   |
| -------------------- | ------------------------------------------------------------------------------------------ |
| `terraform/`         | `arm.tf` and `micro.tf` (one per VM, with its tunnel), plus shared network, WAF and budget |
| `apps/`              | Source for our own apps, one self-contained directory each                                 |
| `packages/`          | Code that the apps share                                                                   |
| `tools/`             | Tools that the apps' builds and tests use                                                  |
| `deploy/`            | [What runs on each VM](deploy/README.md), pulled from `main`                               |
| `.github/workflows/` | Checks on pull requests, apply from `main`                                                 |
| `docs/`              | Documentation, starting with [setup](docs/runbooks/setup.md)                               |
