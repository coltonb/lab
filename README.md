# lab

A personal lab for trying out technologies, cloud services and ideas.

The apps with a web page are listed at <https://lab-pages.coltonb.net/>.

## Layout

| Path                 | Contents                                                                           |
| -------------------- | ---------------------------------------------------------------------------------- |
| `terraform/`         | The two VMs, their tunnels and DNS, network, WAF, secrets vault, quotas and budget |
| `apps/`              | Source for our own apps, one self-contained directory each                         |
| `packages/`          | Code that the apps share                                                           |
| `tools/`             | Tools that the apps' builds and tests use                                          |
| `deploy/`            | [What runs on each VM](deploy/README.md), pulled from `main`                       |
| `policy/`            | Rules of our own for the repo, checked by `just check`                             |
| `.github/workflows/` | Checks, Terraform apply, image and Pages publishing, VM rotation, nightly UI tests |
| `docs/`              | Documentation, starting with [setup](docs/runbooks/setup.md)                       |
