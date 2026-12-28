# Set up from scratch

For a new tenancy or repository. When done, both VMs are running and serving
their test pages.

## Before you start

An Oracle Cloud tenancy, a Cloudflare zone and admin rights on this repository.
Use a tenancy administrator: Terraform and the age key workflow manage compute,
vaults, keys, secrets, dynamic groups and policies.

## Steps

1. In the OCI console, note your **home region**, **tenancy OCID** and **Object
   Storage namespace**.
2. Create a **private** bucket for Terraform state, with **versioning** on.
3. Under your user, add an **API key**. Save the private key and fingerprint.
4. Make an SSH key pair. Terraform requires the public key.
5. In Cloudflare, create an API token with **Account > Cloudflare Tunnel >
   Edit**, and **Zone > DNS**, **Zone WAF** and **Bot Management > Edit** limited
   to your domain. The WAF ruleset replaces the zone's custom rules, so move any
   you have into `terraform/cloudflare.tf` first.
6. In GitHub, create the environment `production` (Settings > Environments):
   uncheck **Allow administrators to bypass**, and limit deployments to `main`.
7. Add these as **environment** secrets, not repository secrets:

   | Secret                  | Value                                 |
   | ----------------------- | ------------------------------------- |
   | `OCI_REGION`            | e.g. `us-ashburn-1`                   |
   | `OCI_TENANCY_OCID`      | tenancy OCID                          |
   | `OCI_COMPARTMENT_OCID`  | compartment OCID (tenancy OCID works) |
   | `OCI_USER_OCID`         | user OCID                             |
   | `OCI_FINGERPRINT`       | API key fingerprint                   |
   | `OCI_PRIVATE_KEY`       | API private key, whole file           |
   | `OCI_NAMESPACE`         | Object Storage namespace              |
   | `TF_STATE_BUCKET`       | bucket name                           |
   | `SSH_PUBLIC_KEY`        | the public key                        |
   | `CLOUDFLARE_API_TOKEN`  | the token                             |
   | `CLOUDFLARE_ACCOUNT_ID` | account ID                            |
   | `CLOUDFLARE_ZONE_ID`    | zone ID of your domain                |
   | `DOMAIN`                | e.g. `example.com`                    |
   | `ALERT_EMAIL`           | optional, enables a budget alert      |

8. Add two rulesets for `main`, so that releases can push to it but not rewrite
   it. Then [add the release key](release-key.md).
   - One requires a pull request (0 approvals) and the `required` status check
     from GitHub Actions, with **Deploy keys** in its bypass list.
   - One restricts deletions and blocks force pushes, with no bypass.
9. Run Actions > **terraform** > **Run workflow**. The new VMs
   install everything themselves from cloud-init.
10. [Create the age key](age-key.md).
11. For the page that [encrypts secrets](add-secret.md): under Settings > Pages,
    set **Source** to **GitHub Actions** and **Custom domain** to
    `lab-pages.<your domain>`. Once GitHub has issued the certificate, which can
    take an hour, check **Enforce HTTPS**. Under Settings > Environments >
    `github-pages`, add yourself as a required reviewer and limit deployments to
    `main`. Then run Actions > **github pages** > **Run workflow**. In a fork,
    change the CNAME target in `terraform/cloudflare.tf` to
    `<owner>.github.io` first, and the domain in `apps/sand/web/` and
    `deploy/hosts/lab/compose.yaml`. The custom domain is not tried yet.
12. For each VM, [add its tunnel's token](rotate-tunnel-token.md). A VM has no
    tunnel until then. In a fork, delete the committed `deploy/hosts/*/secrets/`
    first: they are encrypted to another key.

## Verify

`https://lab.<your domain>` and `https://lab-micro.<your domain>` load, and
[their status](check-vms.md) is `ok`.

## If it fails

- "Out of host capacity": run it again later. In a new tenancy, you can also
  change the default of `availability_domain_index` in `terraform/variables.tf`
  before the first VM exists.
- 403 on `cloudflare_bot_management`: the token lacks **Bot Management**.

Keep the state bucket private: the state holds secrets.
