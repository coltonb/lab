# lab

A personal lab for trying out technologies, cloud services and ideas.

The apps with a web page are listed at <https://lab-pages.coltonb.net/>.

## Layout

| Path                 | Contents                                                     |
| -------------------- | ------------------------------------------------------------ |
| `terraform/`         | The cloud infrastructure that everything runs on             |
| `apps/`              | Source for our own apps, one self-contained directory each   |
| `packages/`          | Code that the apps share                                     |
| `tools/`             | Tools that the apps' builds and tests use                    |
| `deploy/`            | [What runs on the VMs](deploy/README.md), pulled from `main` |
| `policy/`            | Rules of our own for the repo, checked by `just check`       |
| `.github/workflows/` | Checks, publishing and operations                            |
| `docs/`              | Documentation, starting with [setup](docs/runbooks/setup.md) |
