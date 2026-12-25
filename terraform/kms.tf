# The KMS key that wraps the age key in deploy/age.key.kms, and the right for
# the VMs to unwrap it with their own identity. Software-protected keys in a
# default vault are free.

resource "oci_kms_vault" "lab" {
  compartment_id = var.compartment_ocid
  display_name   = "lab"
  vault_type     = "DEFAULT"

  lifecycle {
    prevent_destroy = true
  }
}

resource "oci_kms_key" "age" {
  compartment_id      = var.compartment_ocid
  display_name        = "lab-age"
  management_endpoint = oci_kms_vault.lab.management_endpoint
  protection_mode     = "SOFTWARE"

  key_shape {
    algorithm = "AES"
    length    = 32
  }

  # Without this key the committed age key cannot be read again.
  lifecycle {
    prevent_destroy = true
  }
}

# Matches by instance, so a replaced VM is let in and the old one dropped.
resource "oci_identity_dynamic_group" "nodes" {
  compartment_id = var.tenancy_ocid
  name           = "lab-nodes"
  description    = "The lab VMs."
  matching_rule  = "Any {instance.id = '${oci_core_instance.lab.id}', instance.id = '${oci_core_instance.micro.id}'}"
}

locals {
  compartment_scope = var.compartment_ocid == var.tenancy_ocid ? "tenancy" : "compartment id ${var.compartment_ocid}"

  # How a VM finds the key: it reads these from its own tags.
  node_tags = {
    lab-kms-key      = oci_kms_key.age.id
    lab-kms-endpoint = oci_kms_vault.lab.crypto_endpoint
  }
}

resource "oci_identity_policy" "nodes" {
  compartment_id = var.compartment_ocid
  name           = "lab-nodes"
  description    = "Let the lab VMs unwrap their age key."
  statements = [
    "Allow dynamic-group ${oci_identity_dynamic_group.nodes.name} to use keys in ${local.compartment_scope} where target.key.id = '${oci_kms_key.age.id}'",
  ]
}
