# Resources that were renamed, so that applying moves them in state instead of
# making new ones. Delete once applied.

moved {
  from = cloudflare_zero_trust_tunnel_cloudflared.lab
  to   = cloudflare_zero_trust_tunnel_cloudflared.node["lab"]
}

moved {
  from = cloudflare_zero_trust_tunnel_cloudflared.micro
  to   = cloudflare_zero_trust_tunnel_cloudflared.node["lab-micro"]
}

moved {
  from = cloudflare_zero_trust_tunnel_cloudflared_config.lab
  to   = cloudflare_zero_trust_tunnel_cloudflared_config.node["lab"]
}

moved {
  from = cloudflare_zero_trust_tunnel_cloudflared_config.micro
  to   = cloudflare_zero_trust_tunnel_cloudflared_config.node["lab-micro"]
}

moved {
  from = cloudflare_dns_record.micro
  to   = cloudflare_dns_record.site["lab-micro"]
}

moved {
  from = cloudflare_dns_record.ssh_lab[0]
  to   = cloudflare_dns_record.ssh["lab"]
}

moved {
  from = cloudflare_dns_record.ssh_micro[0]
  to   = cloudflare_dns_record.ssh["lab-micro"]
}
