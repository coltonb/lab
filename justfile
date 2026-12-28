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

# Lint and test everything, as CI and the git hook do.
check: lint test

# Rules of our own, in policy/: conftest runs them.
policy := "conftest test --policy policy"

# Apply every formatter.
fmt:
    {{ deps }}
    {{ uv }} ruff format
    pnpm exec oxfmt
    terraform fmt -recursive
    cargo fmt --all
    conftest fmt policy
    {{ files }} '*justfile' | xargs -0 -I{} just --fmt --justfile {}

# Lint and check the formatting of everything. Changes nothing.
lint:
    {{ deps }}
    {{ uv }} ruff check
    {{ uv }} ruff format --check
    pnpm exec oxlint --type-aware --deny-warnings
    pnpm exec oxfmt --check
    terraform fmt -check -recursive
    cargo fmt --all --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    {{ files }} '*.sh' | xargs -0 shellcheck
    {{ files }} '*justfile' | xargs -0 -I{} just --fmt --check --justfile {}
    # Env files exist only on the boxes, so don't read them.
    {{ files }} '*compose.yaml' | xargs -0 -I{} docker compose -f {} config --quiet --no-env-resolution
    lefthook validate
    # Workflows and Dependabot. Naming shellcheck fails the run if it is missing.
    {{ uv }} arbitre --strict-exit --shellcheck shellcheck
    # Links between docs, and to headings and files.
    {{ files }} '*.md' | xargs -0 pnpm exec remark --quiet --frail --no-stdout --use remark-validate-links
    ls-lint
    conftest fmt --check policy
    conftest verify --policy policy
    {{ files }} '*compose.yaml' | xargs -0 {{ policy }} --namespace compose
    {{ files }} '*Dockerfile' | xargs -0 {{ policy }} --namespace dockerfile
    just repo-policy
    bash .github/scripts/check-secrets.sh

# The rules in policy/repo.rego, which read several files at once.
[private]
repo-policy:
    #!/usr/bin/env bash
    set -euo pipefail
    list=$(mktemp --suffix=.json)
    trap 'rm -f -- "$list"' EXIT
    {{ files }} . | jq -Rs '{files: split("\u0000")[:-1]}' > "$list"
    {{ files }} '.github/workflows/*.yml' '*package.json' '*Dockerfile' |
      xargs -0 {{ policy }} --namespace repo --data "$list" --combine

# Each app's `just <module>/ui-build` comes first. The arguments are `playwright
# test`'s.
# Run the browser tests.
ui-run *args:
    {{ deps }}
    # The browser that goes with the pinned Playwright. Quick once it is there.
    pnpm --filter ui-test exec playwright install --only-shell chromium
    pnpm --filter ui-test exec playwright test {{ args }}

# List the modules: the directories with their own justfile.
@modules:
    git ls-files --cached --others --exclude-standard -- '*/justfile' | sed 's|/justfile$||'

# The modules whose tests the changes since `base` can affect, or all of them
# without one. moon reads each module's moon.yml. Only a module that moon knows
# and rules out is left out.
affected base="":
    #!/usr/bin/env bash
    set -euo pipefail
    modules=$(just modules)
    base={{ quote(base) }}
    if [ -z "$base" ]; then
      echo "$modules"
      exit
    fi
    {{ deps }}
    # Without renames, a moved file counts where it was too.
    changed=$({
      git diff --name-only --no-renames -z --merge-base "$base"
      git ls-files -z --others --exclude-standard
    } | jq -Rs '{files: split("\u0000")[:-1]}')
    known=$(pnpm exec moon query projects)
    hit=$(pnpm exec moon query affected <<<"$changed")
    skipped=$(jq -r --argjson hit "$hit" \
      '.projects[] | select(.id + ":test" | in($hit.tasks // {}) | not) | .source' <<<"$known")
    grep -vxF -f <(echo "$skipped") <<<"$modules" || true

# Run every module's tests, builds and whole-project checks. A module needs a
# `test` recipe. `just <dir>/test` is built into just and runs one; finding them
# all is our rule.
test:
    #!/usr/bin/env bash
    set -euo pipefail
    mapfile -t modules < <(just modules)
    for module in "${modules[@]}"; do
      echo "+ just $module/test"
      just "$module/test"
    done
