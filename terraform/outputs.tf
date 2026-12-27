output "instance_id" {
  value = oci_core_instance.lab.id
}

# Which data center each VM is in.
output "availability_domains" {
  value = { for name, vm in local.instances : name => vm.availability_domain }
}
