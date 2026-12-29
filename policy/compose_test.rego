package compose_test

import data.compose

good := {
	"image": concat("", ["nginx:1@sha256:", sprintf("%064d", [0])]),
	"cap_drop": ["ALL"],
	"security_opt": ["no-new-privileges:true"],
	"read_only": true,
	"mem_limit": "64m",
	"logging": {"options": {"max-size": "10m", "max-file": "3"}},
	"ports": ["127.0.0.1:8080:80"],
}

test_good_service if {
	count(compose.deny) == 0 with input as {"services": {"a": good}}
}

test_each_missing_setting if {
	every key in ["image", "cap_drop", "security_opt", "read_only", "mem_limit"] {
		count(compose.deny) == 1 with input as {"services": {"a": object.remove(good, [key])}}
	}
	count(compose.deny) == 2 with input as {"services": {"a": object.remove(good, ["logging"])}}
}

test_each_bad_setting if {
	every bad in [
		{"image": "nginx:latest"},
		{"ports": ["8080:80"]},
		{"network_mode": "host"},
		{"privileged": true},
		{"build": "."},
	] {
		count(compose.deny) == 1 with input as {"services": {"a": object.union(good, bad)}}
	}
}

test_journald_needs_no_limits if {
	service := object.union(object.remove(good, ["logging"]), {"logging": {"driver": "journald"}})
	count(compose.deny) == 0 with input as {"services": {"a": service}}
}
