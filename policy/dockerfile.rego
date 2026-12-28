# Every image that a build starts from or copies from is pinned by digest.
package dockerfile

commands contains command if {
	walk(input, [_, command])
	command.Cmd
}

stages contains lower(command.Value[2]) if {
	some command in commands
	command.Cmd == "from"
	lower(command.Value[1]) == "as"
}

images contains command.Value[0] if {
	some command in commands
	command.Cmd == "from"
}

images contains trim_prefix(flag, "--from=") if {
	some command in commands
	command.Cmd == "copy"
	some flag in command.Flags
	startswith(flag, "--from=")
}

deny contains msg if {
	some image in images
	image != "scratch"
	not lower(image) in stages
	not regex.match(`@sha256:[0-9a-f]{64}$`, image)
	msg := sprintf("pin %s as tag@sha256:digest", [image])
}
