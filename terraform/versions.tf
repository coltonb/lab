terraform {
  required_version = ">= 1.12"

  required_providers {
    oci = {
      source  = "oracle/oci"
      version = "~> 10.0"
    }
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 5.0"
    }
  }

  # Bucket, namespace and region are passed in at init so they stay out of the repo.
  backend "oci" {
    key                 = "lab/terraform.tfstate"
    auth                = "APIKey"
    config_file_profile = "DEFAULT"
  }
}

provider "oci" {
  region              = var.region
  config_file_profile = "DEFAULT"
}

# Reads CLOUDFLARE_API_TOKEN from the environment.
provider "cloudflare" {}
