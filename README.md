# lab

Small personal projects (a Discord bot, one-off websites) on an Oracle Cloud
Always Free VM, exposed through Cloudflare and managed entirely from this repo.

Changes go through pull requests. Merging to `main` waits for approval, then
GitHub Actions applies them. Changes under `deploy/` are different: the VMs
pull them from `main` without that approval.

## Layout

| Path | Contents |
| --- | --- |
| `terraform/` | `arm.tf` and `micro.tf` (one per VM, with its tunnel), plus shared network, WAF and budget |
| `apps/` | Source for our own apps, one self-contained directory each ([adonis](apps/adonis/README.md)) |
| `deploy/` | [What runs on each VM](deploy/README.md), pulled from `main` |
| `.github/workflows/` | Checks on pull requests, apply from `main` |
| `docs/` | [Runbooks](docs/runbooks/) such as [setup](docs/runbooks/setup.md), and [decision records](docs/adrs/) |
