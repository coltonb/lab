variable "region" {
  description = "Your tenancy's home region. Always Free compute only works there."
  type        = string
}

variable "tenancy_ocid" {
  type = string
}

variable "compartment_ocid" {
  description = "Compartment for lab resources. The tenancy OCID also works."
  type        = string
}

variable "ssh_public_key" {
  type = string
}

variable "admin_ssh_cidr" {
  description = "CIDR allowed to SSH in, e.g. 203.0.113.4/32. Empty means no inbound ports."
  type        = string
  default     = ""

  validation {
    condition     = var.admin_ssh_cidr == "" || (can(cidrhost(var.admin_ssh_cidr, 0)) && !endswith(var.admin_ssh_cidr, "/0"))
    error_message = "Use a specific CIDR, not one open to the whole internet."
  }
}

variable "ssh_access_email" {
  description = "Email allowed to SSH in through Cloudflare Access. Empty disables SSH hostnames."
  type        = string
  default     = ""
}

variable "availability_domain_index" {
  # Pinned: the storage quota only allows the domains the VMs are in, so a
  # replaced VM has to go back to its own.
  description = "Which availability domain the Arm VM is in, counting from 0."
  type        = number
  default     = 2
}

variable "alert_email" {
  description = "Email for a budget alert. Empty skips the budget."
  type        = string
  default     = ""
}

variable "cloudflare_account_id" {
  type = string
}

variable "cloudflare_zone_id" {
  type = string
}

variable "domain" {
  type = string
}

variable "sites" {
  description = "Subdomain to local service on the VM."
  type        = map(string)
  default = {
    lab = "http://localhost:8080"
  }
}
