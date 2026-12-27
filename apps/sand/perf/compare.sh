#!/usr/bin/env bash
# How long a tick of the busy scenes takes, here and on main, on this machine.
# Times are too noisy on shared runners to fail on, so this only reports.
set -euo pipefail
cd "$(dirname "$0")/../../.."

pace() {
  cargo run --release --quiet --locked --package sand-core --example pace "$@"
}

echo "this branch:"
pace

# main's world with this branch's scenes, in a copy of main under target/.
main=target/perf-main
depth=()
# Only where the clone is shallow already, as this would make a whole one so.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  depth=(--depth=1)
fi
compare() {
  git fetch --quiet "${depth[@]}" origin main &&
    rm -rf "$main" &&
    mkdir -p "$main" &&
    # -m dates the files now, so that cargo builds them again.
    git archive FETCH_HEAD Cargo.toml Cargo.lock apps/sand | tar -x -m -C "$main" &&
    mkdir -p "$main/apps/sand/core/examples" "$main/apps/sand/core/tests" &&
    cp apps/sand/core/examples/pace.rs "$main/apps/sand/core/examples/" &&
    cp -r apps/sand/core/tests/scenes "$main/apps/sand/core/tests/" &&
    echo "main:" &&
    pace --manifest-path "$main/Cargo.toml" --target-dir "$main-build"
}
compare || echo "could not compare with main"
