# lab

A personal lab for trying out technologies, cloud services and ideas.

## Layout

| Path                 | Contents                                                                                    |
| -------------------- | ------------------------------------------------------------------------------------------- |
| `terraform/`         | `arm.tf` and `micro.tf` (one per VM), their tunnels and DNS, shared network, WAF and budget |
| `apps/`              | Source for our own apps, one self-contained directory each                                  |
| `packages/`          | Code that the apps share                                                                    |
| `tools/`             | Tools that the apps' builds and tests use                                                   |
| `deploy/`            | [What runs on each VM](deploy/README.md), pulled from `main`                                |
| `.github/workflows/` | Checks on pull requests, apply from `main`                                                  |
| `docs/`              | Documentation, starting with [setup](docs/runbooks/setup.md)                                |
