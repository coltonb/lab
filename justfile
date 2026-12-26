# `just` lists the recipes. Install the tools first: see aqua.yaml.

[private]
default:
    @just --list

# The repo's files, new ones included, for tools that don't find their own.
files := "git ls-files -z --cached --others --exclude-standard --"

# Runs a tool from pyproject.toml.
uv := "uv run --quiet --locked --all-packages"

# Installs what pnpm-lock.yaml lists, for the tools below.
deps := "pnpm install --frozen-lockfile --reporter=silent"

# Succeeds if there is Rust code. cargo fmt and clippy fail on an empty workspace.
has_rust := 'test -n "$(git ls-files --cached --others --exclude-standard -- "*.rs")"'

# Lint and test everything, as CI and the git hook do.
check: lint test

# Apply every formatter.
fmt:
    {{ deps }}
    {{ uv }} ruff format
    pnpm exec oxfmt
    terraform fmt -recursive
    if {{ has_rust }}; then cargo fmt --all; fi
    {{ files }} '*justfile' | xargs -0 -I{} just --fmt --justfile {}

# Lint and check the formatting of everything. Changes nothing.
lint:
    {{ deps }}
    {{ uv }} ruff check
    {{ uv }} ruff format --check
    pnpm exec oxlint --deny-warnings
    pnpm exec oxfmt --check
    terraform fmt -check -recursive
    # Reads the manifests and installs the toolchain, even with no Rust code.
    cargo metadata --no-deps --format-version 1 >/dev/null
    if {{ has_rust }}; then cargo fmt --all --check; fi
    if {{ has_rust }}; then cargo clippy --locked --workspace --all-targets -- -D warnings; fi
    {{ files }} '*.sh' | xargs -0 shellcheck
    {{ files }} '*justfile' | xargs -0 -I{} just --fmt --check --justfile {}
    # Env files exist only on the boxes, so don't read them.
    {{ files }} '*compose.yaml' | xargs -0 -I{} docker compose -f {} config --quiet --no-env-resolution
    lefthook validate
    bash .github/scripts/check-secrets.sh

# Run every module's tests, builds and whole-project checks. A module is a
# directory with its own justfile, which needs a `test` recipe. `just <dir>/test`
# is built into just and runs one; finding them all is our rule.
test:
    #!/usr/bin/env bash
    set -euo pipefail
    mapfile -t modules < <(git ls-files --cached --others --exclude-standard -- '*/justfile')
    for module in "${modules[@]%/justfile}"; do
      echo "+ just $module/test"
      just "$module/test"
    done
