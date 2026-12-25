# Always Free AMD micro VM (1 GB RAM, x86). Separate from the Arm VM, with its
# own tunnel so that traffic is never split between the two.

# The shape is only offered in some availability domains, so find one.
data "oci_core_shapes" "by_ad" {
  for_each = toset(data.oci_identity_availability_domains.all.availability_domains[*].name)

  compartment_id      = var.compartment_ocid
  availability_domain = each.key
}

locals {
  micro_shape = "VM.Standard.E2.1.Micro"
  micro_ads   = [for ad, found in data.oci_core_shapes.by_ad : ad if contains(found.shapes[*].name, local.micro_shape)]
}

data "oci_core_images" "ubuntu_micro" {
  compartment_id           = var.compartment_ocid
  operating_system         = "Canonical Ubuntu"
  operating_system_version = "24.04"
  shape                    = local.micro_shape
  sort_by                  = "TIMECREATED"
  sort_order               = "DESC"
}

resource "cloudflare_zero_trust_tunnel_cloudflared" "micro" {
  account_id = var.cloudflare_account_id
  name       = "lab-micro"
  config_src = "cloudflare"
}

data "cloudflare_zero_trust_tunnel_cloudflared_token" "micro" {
  account_id = var.cloudflare_account_id
  tunnel_id  = cloudflare_zero_trust_tunnel_cloudflared.micro.id
}

resource "cloudflare_zero_trust_tunnel_cloudflared_config" "micro" {
  account_id = var.cloudflare_account_id
  tunnel_id  = cloudflare_zero_trust_tunnel_cloudflared.micro.id

  config = {
    ingress = concat(
      [{ hostname = "lab-micro.${var.domain}", service = "http://localhost:8080" }],
      [for host in [local.ssh_micro_host] : { hostname = host, service = "ssh://localhost:22" } if local.ssh_enabled],
      [{ service = "http_status:404" }]
    )
  }

  depends_on = [cloudflare_zero_trust_access_application.ssh]
}

resource "cloudflare_dns_record" "micro" {
  zone_id = var.cloudflare_zone_id
  name    = "lab-micro.${var.domain}"
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.micro.id}.cfargotunnel.com"
  proxied = true
  ttl     = 1
}

resource "cloudflare_dns_record" "ssh_micro" {
  count = local.ssh_enabled ? 1 : 0

  zone_id = var.cloudflare_zone_id
  name    = local.ssh_micro_host
  type    = "CNAME"
  content = "${cloudflare_zero_trust_tunnel_cloudflared.micro.id}.cfargotunnel.com"
  proxied = true
  ttl     = 1

  depends_on = [cloudflare_zero_trust_access_application.ssh]
}

resource "oci_core_instance" "micro" {
  compartment_id      = var.compartment_ocid
  availability_domain = local.micro_ads[0]
  display_name        = "lab-micro"
  shape               = local.micro_shape
  freeform_tags       = local.node_tags

  source_details {
    source_type             = "image"
    source_id               = data.oci_core_images.ubuntu_micro.images[0].id
    boot_volume_size_in_gbs = 50
  }

  create_vnic_details {
    subnet_id        = oci_core_subnet.public.id
    assign_public_ip = true # needed for outbound traffic
  }

  metadata = {
    ssh_authorized_keys = var.ssh_public_key
    # Same startup as the Arm VM, plus swap because 1 GB is tight.
    user_data = base64encode(join("\n", [
      templatefile("${path.module}/cloud-init.yaml", {
        host         = "lab-micro"
        tunnel_token = data.cloudflare_zero_trust_tunnel_cloudflared_token.micro.token
      }),
      "swap:",
      "  filename: /swapfile",
      "  size: 2G",
      "",
    ]))
  }

  lifecycle {
    prevent_destroy = true
    # A newer Ubuntu image or an edited cloud-init must not replace the VM.
    ignore_changes = [source_details[0].source_id, metadata]
  }
}
