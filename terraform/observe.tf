# The private hostname where lab's logs are read, by the owner and by agents.
# Off until ssh_access_email, the owner's address, is set.
locals {
  observe_enabled = var.ssh_access_email != ""
  observe_host    = "lab-view.${var.domain}"

  # What the tunnel passes on, by path, so that nothing can be written or
  # deleted from outside: VictoriaLogs and VictoriaMetrics serve those on the
  # same ports.
  observe_routes = [
    # VictoriaLogs' index page, which links to its web view, and its query API.
    { path = "^/(select/.*)?$", service = "http://localhost:9428" },
    # VictoriaMetrics' web view, and what it and agents query.
    {
      path    = "^/(prometheus/)?(vmui(/.*)?|api/v1/(query|query_range|series|labels|label/[^/]+/values))$"
      service = "http://localhost:8428"
    },
  ]
}

# The route and DNS record in nodes.tf depend on this, so that the hostname is
# never routed unprotected.
resource "cloudflare_zero_trust_access_application" "observe" {
  count = local.observe_enabled ? 1 : 0

  account_id       = var.cloudflare_account_id
  name             = local.observe_host
  type             = "self_hosted"
  domain           = local.observe_host
  session_duration = "24h"

  # Lets an agent send its service token as one header, which is all that a cloud
  # environment's network secrets can add. The API takes no other name.
  read_service_tokens_from_header = "Authorization"
  # An agent without a valid token gets an error, not a sign-in page.
  service_auth_401_redirect = true

  policies = [
    {
      name       = "owner"
      decision   = "allow"
      precedence = 1
      include    = [{ email = { email = var.ssh_access_email } }]
    },
    # Any of the account's service tokens, so that the token is made in the
    # dashboard and its secret is never in Terraform state or CI logs.
    {
      name       = "agents"
      decision   = "non_identity"
      precedence = 2
      include    = [{ any_valid_service_token = {} }]
    },
  ]

  # When turned off, remove the route before the protection.
  lifecycle {
    create_before_destroy = true
  }
}
