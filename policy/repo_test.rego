package repo_test

import data.repo

files := [
	".dockerignore",
	".github/workflows/a.yml",
	".github/workflows/publish.yml",
	"apps/README.md",
	"apps/a/Dockerfile",
	"apps/a/index.html",
	"apps/a/package.json",
	"apps/a/test/ui.ts",
	"apps/a/src/main.ts",
	"lock",
	"packages/README.md",
	"packages/p/package.json",
]

workflow(paths) := {"path": ".github/workflows/a.yml", "contents": {
	"true": {"push": {"paths": paths}},
	"jobs": {"publish": {
		"uses": "./.github/workflows/publish.yml",
		"with": {"dockerfile": "apps/a/Dockerfile"},
	}},
}}

sources := [
	{"path": "apps/a/Dockerfile", "contents": [[
		{"Cmd": "copy", "Flags": [], "Value": ["lock", "apps/a/src", "./"]},
		{"Cmd": "copy", "Flags": ["--from=build"], "Value": ["/out", "./"]},
	]]},
	{"path": "apps/a/package.json", "contents": {"name": "a", "dependencies": {"p": "workspace:*"}}},
	{"path": "packages/p/package.json", "contents": {"name": "p"}},
]

complete := [
	".dockerignore",
	".github/workflows/a.yml",
	".github/workflows/publish.yml",
	"apps/a/**",
	"lock",
	"packages/**",
]

test_complete_paths if {
	count(repo.deny) == 0 with input as array.concat(sources, [workflow(complete)])
		with data.files as files
}

test_each_missing_path if {
	every path in complete {
		paths := [p | some p in complete; p != path]
		count(repo.deny) > 0 with input as array.concat(sources, [workflow(paths)])
			with data.files as files
	}
}

test_stale_path if {
	count(repo.deny) == 1 with input as array.concat(sources, [workflow(array.concat(complete, ["gone/**"]))])
		with data.files as files
}

test_page_without_browser_test if {
	count(repo.deny) == 1 with input as [] with data.files as ["apps/README.md", "apps/b/web/index.html"]
}

test_folder_without_readme if {
	count(repo.deny) == 1 with input as [] with data.files as ["a/b/c", "a/d", "lock"]
	count(repo.deny) == 0 with input as [] with data.files as ["a/README.md", "a/b/c", ".hidden/d"]
}

test_triggers_that_run_as_main if {
	every on in ["workflow_run", ["push", "pull_request_target"], {"pull_request_target": null}] {
		document := {"path": ".github/workflows/b.yml", "contents": {"true": on}}
		count(repo.deny) == 1 with input as [document] with data.files as []
	}
}

ci(needs) := {"path": ".github/workflows/ci.yml", "contents": {"jobs": {
	"test": {},
	"required": {"needs": needs},
}}}

test_every_job_is_waited_for if {
	count(repo.deny) == 0 with input as [ci(["test"])]
		with data.files as files
}

test_job_left_out_of_required if {
	count(repo.deny) == 1 with input as [ci([])]
		with data.files as files
}

check(job) := {"path": ".github/workflows/check.yml", "contents": {"jobs": {"test": job}}}

test_quick_job if {
	count(repo.deny) == 0 with input as [check({"runs-on": "x", "timeout-minutes": 3})]
		with data.files as files
}

test_slow_job if {
	every job in [{"runs-on": "x"}, {"runs-on": "x", "timeout-minutes": 10}] {
		count(repo.deny) == 1 with input as [check(job)]
			with data.files as files
	}
}

pins := [
	{"path": "aqua.yaml", "contents": {"packages": [{"name": "pnpm/pnpm@v1.2.3"}]}},
	{"path": "rust-toolchain.toml", "contents": {"toolchain": {"channel": "1.2.3"}}},
]

dockerfile(image, run) := {"path": "apps/a/Dockerfile", "contents": [[
	{"Cmd": "from", "Flags": [], "Value": [image]},
	{"Cmd": "run", "Flags": [], "Value": [run]},
]]}

test_pinned_versions if {
	document := dockerfile("rust:1.2.3-alpine", "npm install --global pnpm@1.2.3")
	count(repo.deny) == 0 with input as array.concat(pins, [document])
		with data.files as files
}

test_missing_pins if {
	document := dockerfile("rust:1.2.3-alpine", "npm install --global pnpm@1.2.3")
	count(repo.deny) == 2 with input as [document]
		with data.files as files
}

test_other_versions if {
	every document in [
		dockerfile("rust:1.2.4-alpine", "true"),
		dockerfile("docker.io/library/rust:alpine", "true"),
		dockerfile("alpine", "npm install --global pnpm@1.2.4"),
		dockerfile("alpine", "npm install --global pnpm@latest"),
		dockerfile("alpine", "npm install --global pnpm && pnpm install"),
	] {
		count(repo.deny) == 1 with input as array.concat(pins, [document])
			with data.files as files
	}
}
