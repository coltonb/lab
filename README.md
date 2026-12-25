# lab

Small personal projects (a Discord bot, one-off websites) on an Oracle Cloud
Always Free VM, exposed through Cloudflare and managed entirely from this repo.

Changes go through pull requests. Merging to `main` waits for approval, then
GitHub Actions applies them.

## Layout

| Path | Contents |
| --- | --- |
| `terraform/` | Oracle VM and network, Cloudflare tunnel, DNS and WAF rule |
| `.github/workflows/` | Checks on pull requests, apply from `main` |
| `docs/` | [Setup and operation](docs/2026-12-24-setup.md) |
