# lab

A personal lab for trying out technologies, cloud services and ideas.

## How changes land

- Work on a branch and open a pull request. Merging to `main` waits for your
  approval, then GitHub Actions runs Terraform. Review the plan before you
  approve.
- Changes under `deploy/` skip that approval. The VMs pull `main` every 3
  minutes and apply it as root. Merging there is the same as running code on the
  VMs, so review those changes as carefully as a deploy.

## Layout

| Path                 | Contents                                                                                   |
| -------------------- | ------------------------------------------------------------------------------------------ |
| `terraform/`         | `arm.tf` and `micro.tf` (one per VM, with its tunnel), plus shared network, WAF and budget |
| `apps/`              | Source for our own apps, one self-contained directory each                                 |
| `tools/`             | Build tools that are part of the Cargo workspace                                           |
| `deploy/`            | [What runs on each VM](deploy/README.md), pulled from `main`                               |
| `.github/workflows/` | Checks on pull requests, apply from `main`                                                 |
| `docs/`              | Documentation, starting with [setup](docs/runbooks/setup.md)                               |
