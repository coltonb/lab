output "instance_id" {
  value = oci_core_instance.lab.id
}

# Which data center each VM is in.
output "availability_domains" {
  value = {
    lab       = oci_core_instance.lab.availability_domain
    lab-micro = oci_core_instance.micro.availability_domain
  }
}
