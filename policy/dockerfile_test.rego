package dockerfile_test

import data.dockerfile

from(image, name) := {"Cmd": "from", "Flags": [], "Value": [image, "AS", name]}

copy(source) := {"Cmd": "copy", "Flags": [concat("", ["--from=", source])], "Value": ["a", "b"]}

pinned := concat("", ["node:1@sha256:", sprintf("%064d", [0])])

test_pinned_scratch_and_earlier_stages if {
	count(dockerfile.deny) == 0 with input as [[
		from(pinned, "build"),
		from("scratch", "last"),
		copy("build"),
	]]
}

test_unpinned if {
	count(dockerfile.deny) == 2 with input as [[from("node:26", "build"), copy("nginx:latest")]]
}
