#!/bin/bash
# The gate. Run it before every commit.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
#
# slipcase-open's suite runs five times, and that is not caution. It watches
# real directories through the platform's notifier, and event timing moves with
# load. A watcher test that passed on its first run has not been tested. The
# five run side by side, which is load, beside the window's suite, which has
# nothing of the kind and runs once.
#
# Every verdict is an exit status. A count read out of a tool's output has
# passed a failing suite here before.
set -euo pipefail

cd "$(dirname "$0")"
runs="${1:-5}"
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT

echo "== fmt =="
cargo fmt --all --check

echo "== clippy =="
cargo clippy --quiet --workspace --all-targets -- -D warnings

# One build of the whole workspace: testing a package by itself resolves other
# features and compiles the dependencies over again.
echo "== build the tests =="
cargo test --quiet --workspace --no-run --message-format=json > "$logs/build.json"
binaries_of() {
    jq -r --arg dir "$1/Cargo.toml" \
        'select(.profile.test == true and .executable != null and .manifest_path == $dir) | .executable' \
        "$logs/build.json"
}
mapfile -t window < <(binaries_of "$PWD")
mapfile -t engine < <(binaries_of "$PWD/slipcase-open")
if (( ${#window[@]} == 0 || ${#engine[@]} == 0 )); then
    echo "check.sh: no test binaries found for one of the packages" >&2
    exit 1
fi

suite() {
    local dir="$1" status=0
    shift
    cd "$dir"
    for binary in "$@"; do "$binary" --quiet || status=1; done
    return "$status"
}

echo "== tests: the window once, slipcase-open $runs times =="
declare -A running
suite "$PWD" "${window[@]}" > "$logs/window" 2>&1 &
running[window]=$!
for ((i = 1; i <= runs; i++)); do
    suite "$PWD/slipcase-open" "${engine[@]}" > "$logs/slipcase-open-$i" 2>&1 &
    running[slipcase-open-$i]=$!
done
failed=0
for name in "${!running[@]}"; do
    if wait "${running[$name]}"; then
        echo "ok    $name"
    else
        failed=1
        cat "$logs/$name"
        echo "FAIL  $name"
    fi
done

echo "== doc tests =="
cargo test --quiet --workspace --doc > "$logs/doc" 2>&1 || { cat "$logs/doc"; failed=1; }
exit "$failed"
