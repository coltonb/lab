#!/usr/bin/env bash
# Put the pinned aqua in a directory: bash deploy/agent/install-aqua.sh <dir>
# The VMs, CI and agent sessions all start here. Linux only.
set -euo pipefail

# Change the version and both checksums together. The checksums are in
# aqua_<version>_checksums.txt on the release.
version=2.66.7
case $(uname -m) in
  x86_64) arch=amd64 sum=3b0b97bf537eb3d538687b9817af1c58bed8d7ccbf61bf97d5ab62884185aef4 ;;
  aarch64) arch=arm64 sum=cdc2dafc131a7166d900597116b93be5602a57772e87708fada24dace6682b61 ;;
  *) echo "ERROR: no aqua checksum for $(uname -m)" >&2 && exit 1 ;;
esac

dir=${1:?usage: install-aqua.sh <dir>}
if [[ -x $dir/aqua && $("$dir/aqua" --version) == "aqua version $version"* ]]; then
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf -- "${tmp:?}"' EXIT
curl --fail --silent --show-error --location --retry 3 --output "$tmp/aqua.tar.gz" \
  "https://github.com/aquaproj/aqua/releases/download/v$version/aqua_linux_$arch.tar.gz"
echo "$sum  $tmp/aqua.tar.gz" | sha256sum --check --quiet
tar -xzf "$tmp/aqua.tar.gz" -C "$tmp" aqua
install -D -m 0755 "$tmp/aqua" "$dir/aqua"
