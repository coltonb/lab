# `just` lists the recipes. Install the tools first: see aqua.yaml.

[private]
default:
    @just --list

# Lint and test everything, as CI and the git hook do.
check: lint test

# Lint the files and directories given, or everything if none are given. Each
# file is linted on its own terms, by its type. Nothing here tests or builds.
[positional-arguments]
lint *files:
    #!/usr/bin/env bash
    set -euo pipefail
    paths=("$@")
    if (($# == 0)); then paths=(.); fi

    files=()
    for path in "${paths[@]}"; do
      if [[ -d $path ]]; then
        mapfile -d '' -t found < <(git ls-files -z --cached --others --exclude-standard -- "$path")
        files+=("${found[@]}")
      elif [[ -e $path ]]; then
        files+=("$path")
      else
        echo "ERROR: no such file: $path" >&2
        exit 1
      fi
    done

    justfiles=() shell=() python=() terraform=() compose=() script=() lefthook='' present=()
    for file in "${files[@]}"; do
      file=${file#./}
      [[ -f $file ]] || continue
      present+=("$file")
      case $file in
        justfile | */justfile) justfiles+=("$file") ;;
        *.sh) shell+=("$file") ;;
        *.py) python+=("$file") ;;
        *.tf | *.tfvars) terraform+=("$file") ;;
        *compose.yaml) compose+=("$file") ;;
        *.ts | *.tsx | *.js | *.jsx | *.mjs | *.cjs) script+=("$file") ;;
        lefthook.yml) lefthook=1 ;;
      esac
    done

    failed=0
    run() {
      echo "+ $*"
      "$@" || failed=1
    }

    # One call for the tools that take many files, one per file for the others.
    for file in "${justfiles[@]}"; do run just --fmt --check --justfile "$file"; done
    if ((${#shell[@]})); then run shellcheck "${shell[@]}"; fi
    if ((${#python[@]})); then
      run ruff check "${python[@]}"
      run ruff format --check "${python[@]}"
      run ty check "${python[@]}"
    fi
    if ((${#terraform[@]})); then run terraform fmt -check "${terraform[@]}"; fi
    if ((${#script[@]})); then run oxlint --deny-warnings "${script[@]}"; fi
    # Env files exist only on the boxes, so don't read them.
    for file in "${compose[@]}"; do run docker compose -f "$file" config --quiet --no-env-resolution; done
    if [[ $lefthook ]]; then run lefthook validate; fi
    if ((${#present[@]})); then
      # oxfmt picks out the types it knows, and .oxfmtrc.json what it skips.
      echo "+ oxfmt --check"
      oxfmt --check --no-error-on-unmatched-pattern "${present[@]}" || failed=1
      echo "+ check-secrets.sh"
      bash .github/scripts/check-secrets.sh "${present[@]}" || failed=1
    fi
    exit "$failed"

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
