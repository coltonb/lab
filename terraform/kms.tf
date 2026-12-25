# The vault for the age key that the VMs decrypt secrets with, and the right for
# them to read it with their own identity. The key itself is made by the "age
# key" workflow, never by Terraform, which would keep it in state. A default
# vault with software-protected keys is free.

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

  # Encrypts the secret. Without it the age key cannot be read again.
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

  # How a VM finds the vault: it reads this from its own tags.
  node_tags = {
    lab-vault = oci_kms_vault.lab.id
  }
}

resource "oci_identity_policy" "nodes" {
  compartment_id = var.compartment_ocid
  name           = "lab-nodes"
  description    = "Let the lab VMs read their age key."
  statements = [
    "Allow dynamic-group ${oci_identity_dynamic_group.nodes.name} to read secret-bundles in ${local.compartment_scope} where target.secret.name = 'lab-age-key'",
  ]
}
