# SSH through each VM's tunnel, behind Cloudflare Access. Off until
# ssh_access_email is set. Routes and DNS records are in nodes.tf, and depend on
# these applications so a hostname is never routed unprotected.
locals {
  ssh_enabled = var.ssh_access_email != ""
  ssh_hosts   = { for node in keys(local.nodes) : node => "ssh-${node}.${var.domain}" }
}

resource "cloudflare_zero_trust_access_application" "ssh" {
  for_each = toset(local.ssh_enabled ? values(local.ssh_hosts) : [])

  account_id       = var.cloudflare_account_id
  name             = each.key
  type             = "self_hosted"
  domain           = each.key
  session_duration = "24h"

  policies = [{
    name       = "owner only"
    decision   = "allow"
    precedence = 1
    include    = [{ email = { email = var.ssh_access_email } }]
  }]

  # When SSH is turned off, remove the routes before the protection.
  lifecycle {
    create_before_destroy = true
  }
}
