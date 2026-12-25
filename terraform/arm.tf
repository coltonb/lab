# Always Free Arm VM (2 OCPU, 12 GB), with its tunnel and DNS records.

data "oci_core_images" "ubuntu" {
  compartment_id           = var.compartment_ocid
  operating_system         = "Canonical Ubuntu"
  operating_system_version = "24.04"
  shape                    = "VM.Standard.A1.Flex"
  sort_by                  = "TIMECREATED"
  sort_order               = "DESC"
}

resource "oci_core_instance" "lab" {
  compartment_id      = var.compartment_ocid
  availability_domain = data.oci_identity_availability_domains.all.availability_domains[var.availability_domain_index].name
  display_name        = "lab"
  shape               = "VM.Standard.A1.Flex"
  freeform_tags       = local.node_tags

  # The Always Free ceiling. Do not raise.
  shape_config {
    ocpus         = 2
    memory_in_gbs = 12
  }

  source_details {
    source_type             = "image"
    source_id               = data.oci_core_images.ubuntu.images[0].id
    boot_volume_size_in_gbs = 50
  }

  create_vnic_details {
    subnet_id        = oci_core_subnet.public.id
    assign_public_ip = true # needed for outbound traffic
  }

  metadata = {
    ssh_authorized_keys = var.ssh_public_key
    user_data = base64encode(templatefile("${path.module}/cloud-init.yaml", {
      host         = "lab"
      tunnel_token = data.cloudflare_zero_trust_tunnel_cloudflared_token.lab.token
    }))
  }

  lifecycle {
    prevent_destroy = true
    # A newer Ubuntu image or an edited cloud-init must not replace the VM.
    ignore_changes = [source_details[0].source_id, metadata]
  }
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

  config = {
    ingress = concat(
      [for name, service in var.sites : { hostname = "${name}.${var.domain}", service = service }],
      [for host in [local.ssh_lab_host] : { hostname = host, service = "ssh://localhost:22" } if local.ssh_enabled],
      [{ service = "http_status:404" }]
    )
  }

  depends_on = [cloudflare_zero_trust_access_application.ssh]
}

resource "cloudflare_dns_record" "site" {
  for_each = var.sites

  zone_id = var.cloudflare_zone_id
  name    = "${each.key}.${var.domain}"
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.lab.id}.cfargotunnel.com"
  proxied = true
  ttl     = 1
}

resource "cloudflare_dns_record" "ssh_lab" {
  count = local.ssh_enabled ? 1 : 0

  zone_id = var.cloudflare_zone_id
  name    = local.ssh_lab_host
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.lab.id}.cfargotunnel.com"
  proxied = true
  ttl     = 1

  depends_on = [cloudflare_zero_trust_access_application.ssh]
}
