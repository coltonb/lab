locals {
  ssh_enabled = var.ssh_access_email != ""
  hostnames   = merge(var.sites, local.ssh_enabled ? { ssh = "ssh://localhost:22" } : {})
}

# Puts a login in front of ssh.<domain>. Only the one email is let through.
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

resource "cloudflare_zero_trust_tunnel_cloudflared" "lab" {
  account_id = var.cloudflare_account_id
  name       = "lab"
  config_src = "cloudflare"
}

data "cloudflare_zero_trust_tunnel_cloudflared_token" "lab" {
  account_id = var.cloudflare_account_id
  tunnel_id  = cloudflare_zero_trust_tunnel_cloudflared.lab.id
}

resource "cloudflare_zero_trust_tunnel_cloudflared_config" "lab" {
  account_id = var.cloudflare_account_id
  tunnel_id  = cloudflare_zero_trust_tunnel_cloudflared.lab.id

  # The login must exist before SSH is routable.
  depends_on = [cloudflare_zero_trust_access_application.ssh]

  config = {
    ingress = concat(
      [for name, service in local.hostnames : { hostname = "${name}.${var.domain}", service = service }],
      [{ service = "http_status:404" }]
    )
  }
}

resource "cloudflare_dns_record" "site" {
  for_each   = local.hostnames
  depends_on = [cloudflare_zero_trust_access_application.ssh]

  zone_id = var.cloudflare_zone_id
  name    = "${each.key}.${var.domain}"
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.lab.id}.cfargotunnel.com"
  proxied = true
  ttl     = 1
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
