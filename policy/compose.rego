# Rules for every service in deploy/. Merging runs these files on the VMs.
package compose

# Only the tunnel may use the host's network: cloudflared reaches nginx on
# localhost.
host_network_image := "cloudflare/cloudflared:"

# Images run by digest, so that only a merge changes what runs.
# See docs/adrs/2026-12-28-pin-from-the-publish-run.md.
deny contains msg if {
	some name, service in input.services
	not regex.match(`@sha256:[0-9a-f]{64}$`, object.get(service, "image", ""))
	msg := sprintf("%s: pin the image as tag@sha256:digest", [name])
}

deny contains msg if {
	some name, service in input.services
	not "ALL" in object.get(service, "cap_drop", [])
	msg := sprintf("%s: set cap_drop: [ALL]", [name])
}

deny contains msg if {
	some name, service in input.services
	not "no-new-privileges:true" in object.get(service, "security_opt", [])
	msg := sprintf("%s: set security_opt: [no-new-privileges:true]", [name])
}

deny contains msg if {
	some name, service in input.services
	object.get(service, "read_only", false) != true
	msg := sprintf("%s: set read_only: true, with tmpfs or a volume for what it writes", [name])
}

deny contains msg if {
	some name, service in input.services
	object.get(service, "mem_limit", "") == ""
	msg := sprintf("%s: set mem_limit", [name])
}

# journald limits its own size, and takes neither option.
deny contains msg if {
	some name, service in input.services
	object.get(service, ["logging", "driver"], "") != "journald"
	some option in ["max-size", "max-file"]
	object.get(service, ["logging", "options", option], "") == ""
	msg := sprintf("%s: log to journald or set logging.options.%s, so that logs can't fill the disk", [name, option])
}

deny contains msg if {
	some name, service in input.services
	some port in object.get(service, "ports", [])
	not local_port(port)
	msg := sprintf("%s: publish ports on 127.0.0.1 only, not %v", [name, port])
}

local_port(port) if startswith(port, "127.0.0.1:")

local_port(port) if port.host_ip == "127.0.0.1"

deny contains msg if {
	some name, service in input.services
	service.network_mode == "host"
	not startswith(service.image, host_network_image)
	msg := sprintf("%s: only cloudflared may use the host's network", [name])
}

# What would undo the rules above, or bring in services that they don't see.
deny contains msg if {
	some name, service in input.services
	some key in ["privileged", "pid", "devices", "extends", "build"]
	object.get(service, key, null) != null
	msg := sprintf("%s: don't set %s", [name, key])
}

deny contains "don't use include: its services aren't checked" if input.include
