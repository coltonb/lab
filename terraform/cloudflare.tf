locals {
  ssh_enabled = var.ssh_access_email != ""
  hostnames   = merge(var.sites, local.ssh_enabled ? { ssh = "ssh://localhost:22" } : {})
}

# Protects ssh.<domain> with Cloudflare Access. Only the configured email is allowed.
resource "cloudflare_zero_trust_access_application" "ssh" {
  count = local.ssh_enabled ? 1 : 0

  account_id       = var.cloudflare_account_id
  name             = "lab ssh"
  type             = "self_hosted"
  domain           = "ssh.${var.domain}"
  session_duration = "24h"

  policies = [{
    name       = "owner only"
    decision   = "allow"
    precedence = 1
    include    = [{ email = { email = var.ssh_access_email } }]
  }]
}

resource "cloudflare_ruleset" "waf" {
  zone_id = var.cloudflare_zone_id
  name    = "lab custom rules"
  kind    = "zone"
  phase   = "http_request_firewall_custom"

  rules = [{
    description = "Block probes for secrets"
    expression  = "(http.request.uri.path contains \"/.env\") or (http.request.uri.path contains \"/.git\")"
    action      = "block"
    enabled     = true
  }]
}
