# What every VM has: a tunnel, its hostnames and an SSH route. Each VM itself is
# in its own file.

locals {
  # Per VM, the subdomains its tunnel serves and the local service behind each.
  nodes = {
    lab       = { sites = { lab = "http://localhost:8080" } }
    lab-micro = { sites = { lab-micro = "http://localhost:8080" } }
  }

  instances = {
    lab       = oci_core_instance.lab
    lab-micro = oci_core_instance.micro
  }

  # Every subdomain, and the VM that serves it.
  sites = merge([
    for node, config in local.nodes : { for name in keys(config.sites) : name => node }
  ]...)
}

resource "cloudflare_zero_trust_tunnel_cloudflared" "node" {
  for_each = local.nodes

  account_id = var.cloudflare_account_id
  name       = each.key
  config_src = "cloudflare"
}

resource "cloudflare_zero_trust_tunnel_cloudflared_config" "node" {
  for_each = local.nodes

  account_id = var.cloudflare_account_id
  tunnel_id  = cloudflare_zero_trust_tunnel_cloudflared.node[each.key].id

  config = {
    ingress = concat(
      [for name, service in each.value.sites : { hostname = "${name}.${var.domain}", service = service }],
      [for host in [local.ssh_hosts[each.key]] : { hostname = host, service = "ssh://localhost:22" } if local.ssh_enabled],
      [for route in local.observe_routes : merge({ hostname = local.observe_host }, route) if each.key == "lab" && local.observe_enabled],
      [{ service = "http_status:404" }]
    )
  }

  depends_on = [
    cloudflare_zero_trust_access_application.ssh,
    cloudflare_zero_trust_access_application.observe,
  ]
}

resource "cloudflare_dns_record" "site" {
  for_each = local.sites

  zone_id = var.cloudflare_zone_id
  name    = "${each.key}.${var.domain}"
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.node[each.value].id}.cfargotunnel.com"
  proxied = true
  ttl     = 1
}

resource "cloudflare_dns_record" "ssh" {
  for_each = local.ssh_enabled ? local.ssh_hosts : {}

  zone_id = var.cloudflare_zone_id
  name    = each.value
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.node[each.key].id}.cfargotunnel.com"
  proxied = true
  ttl     = 1

  depends_on = [cloudflare_zero_trust_access_application.ssh]
}

resource "cloudflare_dns_record" "observe" {
  count = local.observe_enabled ? 1 : 0

  zone_id = var.cloudflare_zone_id
  name    = local.observe_host
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.node["lab"].id}.cfargotunnel.com"
  proxied = true
  ttl     = 1

  depends_on = [cloudflare_zero_trust_access_application.observe]
}
