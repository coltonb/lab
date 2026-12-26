# `just` lists the recipes. Install the tools first: see aqua.yaml.

[private]
default:
    @just --list

# Check the areas these files belong to, or everything if none are given.
[positional-arguments]
check *files:
    #!/usr/bin/env bash
    set -euo pipefail
    if (($# == 0)); then
      mapfile -d '' -t files < <(git ls-files -z --cached --others --exclude-standard)
      set -- "${files[@]}"
    fi

    adonis='' compose='' pages='' just='' lefthook='' runner='' secrets='' terraform=''
    scripts=()
    for file in "$@"; do
      file=${file#./}
      # The tests run the poller, so changes to it count too.
      case $file in
        *.py | ruff.toml | ty.toml | deploy/agent/lab-deploy.sh | deploy/migrations/*) runner=1 ;;
      esac
      case $file in
        *.env | */secrets/* | .github/scripts/check-secrets.sh) secrets=1 ;;
      esac
      case $file in
        apps/adonis/*.md | apps/github-pages/*.md) ;;
        apps/github-pages/* | deploy/age.recipient) pages=1 ;;
        apps/adonis/*) adonis=1 ;;
        deploy/*compose.yaml) compose=1 ;;
        justfile) just=1 ;;
        lefthook.yml) lefthook=1 ;;
        terraform/*) terraform=1 ;;
        # Deleted files are listed too.
        *.sh) if [[ -f $file ]]; then scripts+=("$file"); fi ;;
      esac
    done

    run() {
      echo "+ $*"
      "$@"
    }

    if [[ $just ]]; then
      run just --fmt --check
    fi
    if [[ $lefthook ]]; then
      run lefthook validate
    fi
    if ((${#scripts[@]})); then
      run shellcheck "${scripts[@]}"
    fi
    if [[ $secrets ]]; then
      run bash .github/scripts/check-secrets.sh
    fi
    if [[ $runner ]]; then
      run ruff check
      run ruff format --check
      run ty check
      run uv run --quiet --script deploy/tests/test_runner.py
    fi
    if [[ $compose ]]; then
      for file in deploy/tunnel/compose.yaml deploy/hosts/*/compose.yaml; do
        # Env files exist only on the boxes, so don't read them.
        run docker compose -f "$file" config --quiet --no-env-resolution
      done
    fi
    if [[ $terraform ]]; then
      run terraform -chdir=terraform fmt -check -recursive
      run terraform -chdir=terraform init -backend=false -input=false -lockfile=readonly
      run terraform -chdir=terraform validate
    fi
    if [[ $pages ]]; then
      if [[ ! apps/github-pages/node_modules/.package-lock.json -nt apps/github-pages/package-lock.json ]]; then
        run npm --prefix apps/github-pages ci --ignore-scripts
      fi
      run npm --prefix apps/github-pages run check
      run npm --prefix apps/github-pages test
      run npm --prefix apps/github-pages run build
    fi
    if [[ $adonis ]]; then
      if [[ ! apps/adonis/node_modules/.package-lock.json -nt apps/adonis/package-lock.json ]]; then
        run npm --prefix apps/adonis ci
      fi
      run npm --prefix apps/adonis run build -- --noEmit
    fi

# Check what is staged for commit.
check-staged:
    @git diff --cached --name-only --no-renames -z | xargs -0 -r just check

# Check everything that differs from the last commit, including new files.
check-changed:
    @{ git diff HEAD --name-only --no-renames -z; git ls-files -z --others --exclude-standard; } | xargs -0 -r just check
