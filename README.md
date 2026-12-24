# lab

Small projects on an Oracle Cloud Always Free VM. Terraform in `terraform/` is
applied with OCI Resource Manager. No secrets go in this repo.

## One-time setup

1. **SSH key:** run `ssh-keygen -t ed25519`.
2. **Cloudflare token:** custom token with Account > Cloudflare Tunnel > Edit,
   Zone > DNS > Edit and Zone > Zone WAF > Edit, limited to your domain.
3. **GitHub token:** fine-grained, only this repo, Contents read-only.
4. In the OCI console (in your home region), open **Resource Manager >
   Configuration source providers** and add GitHub with that token.
5. **Stacks > Create stack > Source code control system:** repo `lab`, branch
   `main`, working directory `terraform`, Terraform 1.5.
6. Fill in the variables: SSH public key, Cloudflare token, account ID, zone ID
   and domain. Leave the rest at their defaults.

The WAF ruleset replaces your domain's custom rules. Move any you already have
into `terraform/cloudflare.tf` first.

## Changing things

Open a pull request, merge it, then run **Plan** on the stack. Read it, then
run **Apply**.

A test page is served at `https://lab.<your domain>`. Add hostnames with the
`sites` variable.

## Notes

- "Out of host capacity": try again later, or change `availability_domain_index`.
- The Cloudflare and tunnel tokens are in the stack's state, and the tunnel token
  is in instance metadata. Only run containers you trust.
- Not yet set up: app deploys.
