# Setup and operation

## One-time setup (OCI console)

1. Note your **home region**, **tenancy OCID** and **Object Storage namespace**.
2. Create a **private** bucket for Terraform state and turn on **versioning**.
3. Under your user, add an **API key**. Save the private key and fingerprint.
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
| `ALERT_EMAIL` | optional, enables a budget alert |
| `SSH_ACCESS_EMAIL` | optional, enables SSH through the tunnel (see below) |
| `CLOUDFLARE_API_TOKEN` | see below |
| `CLOUDFLARE_ACCOUNT_ID` | account ID |
| `CLOUDFLARE_ZONE_ID` | zone ID of your domain |
| `DOMAIN` | e.g. `example.com` |

The Cloudflare token needs **Account > Cloudflare Tunnel > Edit**, plus
**Zone > DNS > Edit** and **Zone > Zone WAF > Edit**, limited to your domain.

The WAF ruleset replaces the zone's custom rules. If you already have some,
move them into `terraform/cloudflare.tf` first.

Also add a ruleset for `main` that requires a pull request (0 approvals) and
blocks force pushes.

## How it runs

Pull requests are checked for formatting and validity, without credentials.
Merging to `main` waits for your approval, then applies. There is no separate
plan preview, so review the Terraform diff before approving.
Logs are public because the repo is.

## SSH through the tunnel

No open port or fixed IP needed.

1. Set up Cloudflare Zero Trust on your account (free plan) and check that the
   one-time PIN login method is enabled.
2. Add **Account > Access: Apps and Policies > Edit** to the API token.
3. Add the `SSH_ACCESS_EMAIL` secret and run the workflow.
4. Install `cloudflared` on your computer and add to `~/.ssh/config`:

   ```
   Host ssh.example.com
     User ubuntu
     ProxyCommand cloudflared access ssh --hostname %h
   ```

5. `ssh ssh.example.com` opens a browser to log in, then uses your SSH key.

## Notes

- "Out of host capacity": re-run later, or change `availability_domain_index`.
- A test page is served at `https://lab.<your domain>`. Add hostnames with the
  `sites` variable.
- The tunnel token is stored in Terraform state and instance metadata. Keep the
  state bucket private, and only run containers you trust.
- Not yet set up: app deploys.
