# `just` lists the recipes. Install the tools first: see aqua.yaml.

[private]
default:
    @just --list

# Lint the paths given, then test the modules they are in, or all of both.
[positional-arguments]
check *paths:
    #!/usr/bin/env bash
    set -euo pipefail
    failed=0
    just lint "$@" || failed=1
    if (($# == 0)); then
      just test || failed=1
      exit "$failed"
    fi
    mapfile -t found < <(git ls-files --cached --others --exclude-standard -- '*/justfile')
    modules=()
    for module in "${found[@]%/justfile}"; do
      for path in "$@"; do
        path=${path#./} path=${path%/}
        [[ $path != *.md ]] || continue
        # The path is in the module, or the module is in the path.
        if [[ $path == . || $path/ == "$module"/* || $module/ == "$path"/* ]]; then
          modules+=("$module")
          break
        fi
      done
    done
    if ((${#modules[@]})); then just test "${modules[@]}" || failed=1; fi
    exit "$failed"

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
      elif ! git cat-file -e "HEAD:${path#./}" 2>/dev/null; then
        # Deleted files are passed by the recipes below; typos are not files.
        echo "ERROR: no such file: $path" >&2
        exit 1
      fi
    done

    justfiles=() shell=() python=() terraform=() compose=() lefthook='' present=()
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
    # Env files exist only on the boxes, so don't read them.
    for file in "${compose[@]}"; do run docker compose -f "$file" config --quiet --no-env-resolution; done
    if [[ $lefthook ]]; then run lefthook validate; fi
    if ((${#present[@]})); then
      echo "+ check-secrets.sh"
      bash .github/scripts/check-secrets.sh "${present[@]}" || failed=1
    fi
    exit "$failed"

# Run the tests, builds and whole-project checks of the modules given, or of all
# of them. A module is a directory with its own justfile, which needs a `test`
# recipe. `just <dir>/test` is built into just; finding them all is our rule.
[positional-arguments]
test *modules:
    #!/usr/bin/env bash
    set -euo pipefail
    if (($# == 0)); then
      mapfile -t found < <(git ls-files --cached --others --exclude-standard -- '*/justfile')
      set -- "${found[@]%/justfile}"
    fi
    for module; do
      echo "+ just ${module%/}/test"
      just "${module%/}/test"
    done

# Check what is staged for commit.
check-staged:
    @git diff --cached --name-only --no-renames -z | xargs -0 -r just check

# Check everything that differs from the last commit, including new files.
check-changed:
    @{ git diff HEAD --name-only --no-renames -z; git ls-files -z --others --exclude-standard; } | xargs -0 -r just check
