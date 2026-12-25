# Hard caps at the Always Free allowance, so a bad change can't create paid
# compute or volumes. Later statements override earlier ones, so each "zero"
# comes before the "set" lines that open it again.

locals {
  # Block storage is capped per availability domain, so split the 200 GB
  # between the domains the VMs are in.
  vm_ads = distinct([
    oci_core_instance.lab.availability_domain,
    oci_core_instance.micro.availability_domain,
  ])
}

resource "oci_limits_quota" "always_free" {
  compartment_id = var.tenancy_ocid
  name           = "always-free"
  description    = "Cap compute and block storage at the Always Free allowance."

  statements = concat(
    [
      "zero compute quotas in tenancy",
      "set compute quota vm-standard-e2-1-micro-count to 2 in tenancy",

      # A1 has a per-domain and a regional quota. Both must be opened.
      "zero compute-core quotas in tenancy",
      "set compute-core quota standard-a1-core-count to 2 in tenancy",
      "set compute-core quota standard-a1-core-regional-count to 2 in tenancy",
      "set compute-core quota standard-e2-micro-core-count to 2 in tenancy",

      "zero compute-memory quotas in tenancy",
      "set compute-memory quota standard-a1-memory-count to 12 in tenancy",
      "set compute-memory quota standard-a1-memory-regional-count to 12 in tenancy",

      "zero block-storage quota total-storage-gb in tenancy",
    ],
    [for ad in local.vm_ads :
      "set block-storage quota total-storage-gb to ${floor(200 / length(local.vm_ads))} in tenancy where request.ad = '${ad}'"
    ],
  )
}
