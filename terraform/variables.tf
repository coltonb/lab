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
  description = "IPv4 CIDR allowed to SSH in, e.g. 203.0.113.4/32. Empty means no inbound ports."
  type        = string
  default     = ""

  validation {
    condition = var.admin_ssh_cidr == "" || (
      can(cidrnetmask(var.admin_ssh_cidr)) &&
      try(tonumber(split("/", var.admin_ssh_cidr)[1]), -1) >= 16
    )
    error_message = "Use a valid IPv4 CIDR no broader than /16; prefer your current public IP as /32."
  }
}

variable "availability_domain_index" {
  description = "Change this (0, 1, 2) if you hit 'out of host capacity' in a multi-AD region."
  type        = number
  default     = 0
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
