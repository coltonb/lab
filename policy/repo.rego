# Rules that need more than one file. The input is every workflow, Dockerfile and
# package.json, combined, and data.files lists the repo's files.
package repo

# A UI is an app with a page.
deny contains msg if {
	some file in data.files
	regex.match(`^apps/[^/]+/.*\.html$`, file)
	app := concat("/", array.slice(split(file, "/"), 0, 2))
	test := concat("/", [app, "test/ui.ts"])
	not test in data.files
	msg := sprintf("%s has a page, so it needs a browser test in %s", [app, test])
}

# So that whoever opens a folder learns what it is for. Hidden ones are left out:
# GitHub would show .github/README.md in place of the repo's own.
deny contains msg if {
	some file in data.files
	parts := split(file, "/")
	count(parts) > 1
	folder := parts[0]
	not startswith(folder, ".")
	not concat("/", [folder, "README.md"]) in data.files
	msg := sprintf("%s/ needs a README.md that says what it is for", [folder])
}

# The paths that a push to main must touch to run a workflow. The YAML parser
# reads the key `on` as true.
filters[document.path] := document.contents["true"].push.paths if {
	some document in input
	startswith(document.path, ".github/workflows/")
}

covered(paths, file) if {
	some path in paths
	glob.match(path, ["/"], file)
}

# Whether a change to a file, or to anything in a directory, runs the workflow.
runs_on_change(paths, source) if {
	some file in data.files
	within(file, source)
	covered(paths, file)
}

within(file, source) if file == source

within(file, source) if startswith(file, concat("", [source, "/"]))

deny contains msg if {
	some workflow, paths in filters
	some path in paths
	not matches_a_file(path)
	msg := sprintf("%s: the path %s matches no file", [workflow, path])
}

matches_a_file(path) if {
	some file in data.files
	covered([path], file)
}

# What each path-filtered workflow is made of, so has to be in its paths.
needs contains [workflow, workflow] if some workflow, _ in filters

needs contains [workflow, file] if {
	some workflow, _ in filters
	some document in input
	document.path == workflow
	walk(document.contents.jobs, [path, used])
	path[count(path) - 1] == "uses"
	startswith(used, "./")
	file := local_file(trim_prefix(used, "./"))
}

local_file(used) := used if endswith(used, ".yml")

local_file(used) := concat("/", [used, "action.yml"]) if not endswith(used, ".yml")

# The Dockerfile that a publishing workflow builds.
builds contains [workflow, job["with"].dockerfile] if {
	some workflow, _ in filters
	some document in input
	document.path == workflow
	some job in document.contents.jobs
}

needs contains [workflow, file] if {
	some [workflow, dockerfile] in builds
	some file in [dockerfile, ".dockerignore"]
}

needs contains [workflow, source] if {
	some [workflow, dockerfile] in builds
	some document in input
	document.path == dockerfile
	walk(document.contents, [_, command])
	command.Cmd == "copy"
	not from_stage(command)
	some value in array.slice(command.Value, 0, count(command.Value) - 1)
	source := trim_suffix(value, "/")
}

from_stage(command) if {
	some flag in command.Flags
	startswith(flag, "--from=")
}

# The shared packages that an app in the paths is built with.
needs contains [workflow, directory(shared)] if {
	some workflow, paths in filters
	some app in input
	endswith(app.path, "/package.json")
	covered(paths, app.path)
	some name, version in app.contents.dependencies
	startswith(version, "workspace:")
	some shared in input
	shared.contents.name == name
}

directory(document) := trim_suffix(document.path, "/package.json")

deny contains msg if {
	some [workflow, source] in needs
	not runs_on_change(filters[workflow], source)
	msg := sprintf("%s: add %s to the paths, or a change to it isn't published", [workflow, source])
}

# These run with main's ref even when a pull request sets them off, so they could
# reach the secrets of an environment that is limited to main.
deny contains msg if {
	some document in input
	startswith(document.path, ".github/workflows/")
	some trigger in ["pull_request_target", "workflow_run"]
	has_trigger(document.contents["true"], trigger)
	msg := sprintf("%s: don't use %s, which runs as main", [document.path, trigger])
}

has_trigger(on, trigger) if on == trigger

has_trigger(on, trigger) if trigger in on

has_trigger(on, trigger) if object.get(on, trigger, "absent") != "absent"

# `required` is the only check that the ruleset asks for, so a job it leaves out
# could fail and still merge.
deny contains msg if {
	some document in input
	document.path == ".github/workflows/ci.yml"
	jobs := document.contents.jobs
	some job, _ in jobs
	job != "required"
	not job in {needed | some needed in jobs.required.needs}
	msg := sprintf("%s: add %s to the needs of required", [document.path, job])
}

# Dockerfiles name the versions of tools that another file pins, so keep them
# the same. A pin that isn't found matches no Dockerfile, rather than every one.
default pnpm_version := "(no pin found)"

default rust_version := "(no pin found)"

pnpm_version := version if {
	some document in input
	document.path == "aqua.yaml"
	some tool in document.contents.packages
	startswith(tool.name, "pnpm/pnpm@v")
	version := trim_prefix(tool.name, "pnpm/pnpm@v")
}

rust_version := document.contents.toolchain.channel if {
	some document in input
	document.path == "rust-toolchain.toml"
}

instructions contains [document.path, command] if {
	some document in input
	endswith(document.path, "Dockerfile")
	walk(document.contents, [_, command])
	command.Cmd
}

deny contains msg if {
	some [path, command] in instructions
	command.Cmd == "run"
	some value in command.Value

	# Also a global install that names no version, or a tag such as latest.
	some [_, version] in regex.find_all_string_submatch_n(`(?:\bpnpm@|(?:--global|-g) +pnpm\b@?)([^\s;&|]*)`, value, -1)
	version != pnpm_version
	msg := sprintf("%s: use pnpm@%s, as aqua.yaml does", [path, pnpm_version])
}

deny contains msg if {
	some [path, command] in instructions
	command.Cmd == "from"
	image := command.Value[0]
	regex.match(`(^|/)rust(:|@|$)`, image)
	not startswith(trim_prefix(image, "docker.io/library/"), sprintf("rust:%s-", [rust_version]))
	msg := sprintf("%s: use rust %s, as rust-toolchain.toml does", [path, rust_version])
}

# The jobs that pull requests wait for. Their time limit keeps CI quick.
checks := {".github/workflows/check.yml", ".github/workflows/ci.yml"}

deny contains msg if {
	some document in input
	document.path in checks
	some name, job in document.contents.jobs
	job["runs-on"]
	object.get(job, "timeout-minutes", 360) > 3
	msg := sprintf("%s: give %s a timeout-minutes of 3 or less", [document.path, name])
}
