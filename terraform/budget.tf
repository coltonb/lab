resource "oci_budget_budget" "lab" {
  count          = var.alert_email == "" ? 0 : 1
  compartment_id = var.tenancy_ocid
  display_name   = "lab"
  amount         = 1
  reset_period   = "MONTHLY"
  target_type    = "COMPARTMENT"
  targets        = [var.tenancy_ocid]
}

resource "oci_budget_alert_rule" "lab" {
  count          = var.alert_email == "" ? 0 : 1
  budget_id      = oci_budget_budget.lab[0].id
  display_name   = "any-spend"
  type           = "ACTUAL"
  threshold      = 1
  threshold_type = "ABSOLUTE"
  recipients     = var.alert_email
}
