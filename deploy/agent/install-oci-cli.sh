#!/usr/bin/env bash
# Install the OCI command line into a venv: bash install-oci-cli.sh <venv>
# It is a Python package, so uv installs it, and everything it needs, from a
# list with a hash for each. The VMs and the age key workflow both use this.
# Needs uv, on PATH or in UV.
set -euo pipefail

venv=${1:?usage: install-oci-cli.sh <venv>}
src=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
uv=${UV:-uv}
python=${LAB_PYTHON:-/usr/bin/python3}
export UV_NO_CONFIG=1 UV_PYTHON_DOWNLOADS=never

# Missing, or left broken by an Ubuntu upgrade of Python.
"$venv/bin/python" -c '' 2>/dev/null ||
  "$uv" venv --quiet --clear --python "$python" "$venv"
timeout 5m "$uv" pip sync --quiet --python "$venv/bin/python" \
  --require-hashes --only-binary :all: "$src/oci-cli/requirements.txt"
