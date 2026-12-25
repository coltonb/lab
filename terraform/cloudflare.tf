# Zone-wide rules. Each VM's tunnel and DNS are in its own file.

# Challenges automated clients across the whole zone, including the SSH
# hostnames. Check SSH through cloudflared after applying.
resource "cloudflare_bot_management" "fight_mode" {
  zone_id    = var.cloudflare_zone_id
  fight_mode = true
  enable_js  = true # Cloudflare rejects Fight Mode unless this is on.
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
