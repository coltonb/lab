#!/usr/bin/env bash
# Get an agent's cloud session ready for `just check`: bash .github/scripts/agent-setup.sh
# A cloud environment's setup script runs this. Linux, safe to re-run.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
bin=$HOME/.local/bin

# A sandbox limited to this repo on GitHub gets a 403 checking build
# attestations. CI checks them, and the committed checksums are still required.
export AQUA_DISABLE_GITHUB_ARTIFACT_ATTESTATION=true

# moon needs the history to tell what a change affects, and tests everything
# without it. Old files are fetched as it goes.
if [[ $(git rev-parse --is-shallow-repository) == true ]]; then
  git fetch --quiet --unshallow --filter=blob:none
fi

bash deploy/agent/install-aqua.sh "$bin"
export PATH="$bin:$PATH"
bash deploy/agent/retry.sh aqua install

# Link the tools ahead of any the machine came with, so that a session needs no
# PATH of its own. rustup gets its own links from rustup-init.
root=$(aqua root-dir)
for tool in "$root"/bin/*; do
  [[ ${tool##*/} == rustup* ]] || ln -sfn "$tool" "$bin/${tool##*/}"
done

"$root/bin/rustup-init" -y --no-modify-path --default-toolchain none
export PATH="$PATH:$HOME/.cargo/bin"

# Fetch what the checks need, so that the first one does not.
rustup toolchain install
cargo fetch --locked
pnpm install --frozen-lockfile --reporter=silent
uv sync --quiet --locked --all-packages
terraform -chdir=terraform init -backend=false -input=false -lockfile=readonly
lefthook install
