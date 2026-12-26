# `just` lists the recipes. Install the tools first: see aqua.yaml.

[private]
default:
    @just --list

# A module is a directory with a justfile. It owns the files below it that no
# nested module owns. Its `triggers` recipe prints globs of files outside it
# that also make it run. Each module gets the files it owns or that trigger it,
# and its `check` runs its whole-module checks (tests, builds, type checks) and
# lints the files it can lint one by one. Files no module owns are checked here.

# Check the files given, or everything if none are given.
[positional-arguments]
check *files:
    #!/usr/bin/env bash
    set -euo pipefail

    run() {
      echo "+ $*"
      "$@"
    }

    files=()
    if (($# == 0)); then
      mapfile -d '' -t files < <(git ls-files -z --cached --others --exclude-standard)
    else
      for file in "$@"; do files+=("${file#./}"); done
    fi

    mapfile -t modules < <(git ls-files --cached --others --exclude-standard -- '*justfile' | sed -n 's|/justfile$||p' | sort)
    declare -A is_module=()
    for module in "${modules[@]}"; do is_module[$module]=1; done

    # Prints the nearest module above a file, or nothing if the root owns it.
    module_of() {
      local dir
      dir=$(dirname -- "$1")
      while [[ $dir != . ]]; do
        if [[ -n ${is_module[$dir]:-} ]]; then
          echo "$dir"
          return
        fi
        dir=$(dirname -- "$dir")
      done
    }

    for module in "${modules[@]}"; do
      mapfile -t triggers < <(just --justfile "$module/justfile" --working-directory . triggers)
      args=()
      for file in "${files[@]}"; do
        if [[ $(module_of "$file") == "$module" ]]; then
          args+=("$file")
          continue
        fi
        for pattern in "${triggers[@]}"; do
          # shellcheck disable=SC2254 # the patterns are globs
          case $file in $pattern) args+=("$file"); break ;; esac
        done
      done
      if ((${#args[@]})); then
        run just --justfile "$module/justfile" --working-directory . check "${args[@]}"
      fi
    done

    # Files that no module owns, and checks that apply to any file.
    lefthook='' secrets='' scripts=() pythons=()
    for file in "${files[@]}"; do
      case $file in
        *.env | */secrets/* | .github/scripts/check-secrets.sh) secrets=1 ;;
      esac
      case $file in
        */justfile | justfile) if [[ -f $file ]]; then run just --fmt --check --justfile "$file"; fi ;;
        lefthook.yml) lefthook=1 ;;
      esac
      [[ -z $(module_of "$file") && -f $file ]] || continue
      case $file in
        *.sh) scripts+=("$file") ;;
        *.py) pythons+=("$file") ;;
      esac
    done
    if [[ $lefthook ]]; then
      run lefthook validate
    fi
    if ((${#scripts[@]})); then
      run shellcheck "${scripts[@]}"
    fi
    if ((${#pythons[@]})); then
      run ruff check "${pythons[@]}"
      run ruff format --check "${pythons[@]}"
    fi
    if [[ $secrets ]]; then
      run bash .github/scripts/check-secrets.sh
    fi

# Check what is staged for commit.
check-staged:
    @git diff --cached --name-only --no-renames -z | xargs -0 -r just check

# Check everything that differs from the last commit, including new files.
check-changed:
    @{ git diff HEAD --name-only --no-renames -z; git ls-files -z --others --exclude-standard; } | xargs -0 -r just check
