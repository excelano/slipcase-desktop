#!/bin/sh
# The version, in whichever spelling the caller needs.
#
# `Cargo.toml` holds the number and nothing else should. The build scripts read
# it here rather than each carrying a copy of the same `sed`.
#
#   ./packaging/version.sh              0.1.0     Cargo's own, and Debian's
#   ./packaging/version.sh --appx       0.1.0.0   four parts, the Store requires
#                                                 the fourth to be 0
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root=$(CDPATH= cd -- "${here}/.." && pwd)

usage() {
    cat <<'USAGE'
usage: version.sh [--appx]

  (no argument)  the version as Cargo.toml holds it        0.1.0
  --appx         four parts, fourth always 0               0.1.0.0
USAGE
}

version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "${root}/Cargo.toml" | head -1)
[ -n "$version" ] || {
    echo "version.sh: no version in ${root}/Cargo.toml" >&2
    exit 1
}

# Refused rather than mangled. A pre-release like `0.1.0-rc1` is a perfectly
# good Cargo version and there is no honest four-part number to make of it, so
# the numeric spelling says so instead of silently shipping `0.1.0.0` for
# something that is not 0.1.0.
numeric() {
    case "$1" in
        *[!0-9.]* | *..* | .* | *.)
            echo "version.sh: ${1} is not three numeric parts, so there is no ${2} spelling of it" >&2
            exit 1
            ;;
    esac
    [ "$(echo "$1" | tr -cd . | wc -c)" -eq 2 ] || {
        echo "version.sh: ${1} is not three parts, so there is no ${2} spelling of it" >&2
        exit 1
    }
}

case "${1:-}" in
    "")        printf '%s\n' "$version" ;;
    --appx)
        numeric "$version" "AppxManifest"
        printf '%s.0\n' "$version"
        ;;
    -h|--help) usage ;;
    *)
        echo "version.sh: unknown argument $1" >&2
        usage >&2
        exit 2
        ;;
esac
