# Setup and operation

## One-time setup (OCI console)

1. Note your **home region**, **tenancy OCID** and **Object Storage namespace**.
2. Create a **private** bucket for Terraform state and turn on **versioning**.
3. Under your user, add an **API key**. Save the private key and fingerprint.
   The user needs to manage what `terraform/` creates, including vaults, keys,
   dynamic groups and policies, and to create and read secrets for the age key
   workflow. A tenancy administrator can.
4. Make an SSH key pair: `ssh-keygen -t ed25519`.

## GitHub setup

Settings > Environments > New environment `production`:

- Add yourself as a **required reviewer**, with **Prevent self-review** off.
- Uncheck **Allow administrators to bypass**.
- Limit deployment branches to `main`.
- Add these as **environment** secrets (not repository secrets):

| Secret | Value |
| --- | --- |
| `OCI_REGION` | e.g. `us-ashburn-1` |
| `OCI_TENANCY_OCID` | tenancy OCID |
| `OCI_COMPARTMENT_OCID` | compartment OCID (tenancy OCID works) |
| `OCI_USER_OCID` | user OCID |
| `OCI_FINGERPRINT` | API key fingerprint |
| `OCI_PRIVATE_KEY` | API private key, whole file |
| `OCI_NAMESPACE` | Object Storage namespace |
| `TF_STATE_BUCKET` | bucket name |
| `SSH_PUBLIC_KEY` | contents of the `.pub` file |
| `ADMIN_SSH_CIDR` | optional, your IP as `x.x.x.x/32` |
| `SSH_ACCESS_EMAIL` | optional, enables [SSH](#ssh) for this email |
| `ALERT_EMAIL` | optional, enables a budget alert |
| `CLOUDFLARE_API_TOKEN` | see below |
| `CLOUDFLARE_ACCOUNT_ID` | account ID |
| `CLOUDFLARE_ZONE_ID` | zone ID of your domain |
| `DOMAIN` | e.g. `example.com` |

The Cloudflare token needs **Account > Cloudflare Tunnel > Edit**, plus
**Zone > DNS > Edit**, **Zone > Zone WAF > Edit** and **Zone > Bot Management > Edit**,
limited to your domain. Without Bot Management the apply fails with a 403 on
`cloudflare_bot_management`. For SSH it also needs **Account > Access: Apps and
Policies > Edit**.

The WAF ruleset replaces the zone's custom rules. If you already have some,
move them into `terraform/cloudflare.tf` first.

Also add a ruleset for `main` that requires a pull request (0 approvals) and
blocks force pushes. Require one status check, `required` from GitHub Actions.
To gate merges on another check, add its job to `.github/workflows/ci.yml` and
list it in that job's `needs`.

## SSH

SSH is breakglass, for when something can't be fixed through git.

Setting `SSH_ACCESS_EMAIL` serves SSH at `ssh-lab.<your domain>` (Arm VM) and
`ssh-micro-lab.<your domain>` (micro VM). Cloudflare Access lets in only that
email, with a 24-hour session.

**Before merging** the change that adds SSH, or before adding the secret later:

1. In the Cloudflare dashboard, open **Zero Trust**, pick a team name and the
   Free plan (it asks for payment details).
2. Under **Zero Trust > Integrations > Identity providers**, add
   **One-time PIN** if it isn't listed.
3. Add the Access permission above to the Cloudflare token.
4. Add the `SSH_ACCESS_EMAIL` secret.

Then [install `cloudflared`](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/downloads/)
on your computer and add to `~/.ssh/config`, with your domain:

```
Host ssh-lab.example.com ssh-micro-lab.example.com
  User ubuntu
  ProxyCommand cloudflared access ssh --hostname %h
```

`ssh ssh-lab.example.com` opens a browser to log in. Your SSH key is still
required.

If a tunnel is down, set `ADMIN_SSH_CIDR` to your IP as `x.x.x.x/32` and run
the workflow again. That opens port 22 to your IP on both VMs, so you can
`ssh ubuntu@<public IP>` (the IP is in the OCI console). Remove the secret and
run it again when done.

## How it runs

`ci.yml` checks every pull request, without credentials.
Merging to `main` waits for your approval, then plans and applies that saved
plan. Approval comes before the plan exists, so review the Terraform diff before
approving. Logs are public because the repo is.

Actions are pinned by commit SHA, tools such as Terraform by `aqua.yaml` (see
[aqua.yaml](../../aqua.yaml)), and providers by
`terraform/.terraform.lock.hcl`. Dependabot proposes weekly updates for actions
and providers; update tool versions by hand.

## Quotas

`terraform/quota.tf` caps the whole tenancy at what Always Free covers: A1 at
2 OCPUs and 12 GB, two E2.1.Micro instances, no other compute, and 200 GB of
block storage in the availability domains the VMs use (split evenly if they
differ, none elsewhere). Quotas don't cover every billable service, and the CI
key can change them, so they guard against mistakes, not a stolen key.

## Notes

- "Out of host capacity": re-run later, or set the `AD_INDEX` variable (not
  secret) on the `production` environment to `1` or `2` and run again.
- A free AMD micro VM (`terraform/micro.tf`, 1 GB, x86) serves
  `https://lab-micro.<your domain>` through its own tunnel.
- A test page is served at `https://lab.<your domain>`. Add hostnames with the
  `sites` variable.
- The tunnel token is stored in Terraform state and instance metadata. Keep the
  state bucket private, and only run containers you trust.
- App deploys: see [deploy/README.md](../../deploy/README.md).
