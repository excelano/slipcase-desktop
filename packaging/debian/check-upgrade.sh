#!/bin/sh
# Check that the packages in ./dist install over the ones people have, and that
# an administrator's policy survives it.
#
# People have a `slipcase-open` package that owns `/etc/slipcase/open.toml` and
# an executable `slipcase-desktop` now owns. Every step runs dpkg on a root of
# its own under a scratch directory, so nothing here touches this machine.
# `--force-depends` because that root holds nothing else.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
dist="${here}/../../dist"
published=""

usage() {
    cat <<'USAGE'
usage: check-upgrade.sh [--dist DIR] [--published DIR]

  --dist DIR       the packages to check (default: ./dist)
  --published DIR  slipcase-open 0.3.1-1 and slipcase-desktop 0.3.2, already
                   downloaded (default: fetched from their GitHub releases,
                   because the apt repository drops old versions)
USAGE
}

while [ $# -gt 0 ]; do
    case "$1" in
        --dist) dist="${2:?--dist needs a directory}"; shift 2 ;;
        --published) published="${2:?--published needs a directory}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "check-upgrade.sh: unknown argument $1" >&2; usage >&2; exit 2 ;;
    esac
done

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
arch=$(dpkg --print-architecture)
version=$("${here}/../version.sh")

if [ -z "$published" ]; then
    published="${scratch}/published"
    mkdir "$published"
    releases=https://github.com/excelano
    (cd "$published" && curl -fsSL --remote-name-all \
        "${releases}/slipcase-open/releases/download/v0.3.1/slipcase-open_0.3.1-1_${arch}.deb" \
        "${releases}/slipcase-desktop/releases/download/v0.3.2/slipcase-desktop_0.3.2_${arch}.deb")
fi

old_open="${published}/slipcase-open_0.3.1-1_${arch}.deb"
old_desktop="${published}/slipcase-desktop_0.3.2_${arch}.deb"
new_open="${dist}/slipcase-open_${version}_${arch}.deb"
new_desktop="${dist}/slipcase-desktop_${version}_${arch}.deb"
for package in "$old_open" "$old_desktop" "$new_open" "$new_desktop"; do
    [ -f "$package" ] || { echo "check-upgrade.sh: no $package" >&2; exit 1; }
done

fail() {
    echo "FAIL  $case_name: $1" >&2
    exit 1
}

# dpkg on the root of the case being run, answering a conffile question the way
# somebody pressing Enter does. An administrator who edited `open.toml` is asked
# once, because the file differs from the one `slipcase-open` 0.3.1-1 shipped.
on_root() {
    PATH="$PATH:/usr/sbin:/sbin" unshare -r dpkg --root="$root" --force-depends \
        --force-confdef "$@" >>"${root}/log" 2>&1 </dev/null ||
        { cat "${root}/log" >&2; fail "dpkg $*"; }
}

start() {
    case_name="$1"
    root="${scratch}/$(echo "$1" | tr ' ' '-')"
    mkdir -p "${root}/var/lib/dpkg/info" "${root}/var/lib/dpkg/updates" "${root}/etc"
    : >"${root}/var/lib/dpkg/status"
}

edit_policy() {
    printf 'deny = ["exe"]\n' >>"${root}/etc/slipcase/open.toml"
}

owner() {
    dpkg --root="$root" -S "$1" 2>/dev/null | cut -d: -f1
}

# Both programs, both desktop entries and the policy are there and belong to
# `slipcase-desktop` alone.
check_whole() {
    for path in /usr/bin/slipcase-desktop /usr/bin/slipcase-open \
        /usr/share/applications/slipcase-desktop.desktop \
        /usr/share/applications/slipcase-container.desktop \
        /etc/slipcase/open.toml
    do
        [ -e "${root}${path}" ] || fail "no $path"
        [ "$(owner "$path")" = slipcase-desktop ] || fail "$path belongs to '$(owner "$path")'"
    done
    [ ! -e "${root}/usr/share/applications/slipcase-open.desktop" ] ||
        fail "the superseded desktop entry is still there"
    audit=$(dpkg --root="$root" --audit)
    [ -z "$audit" ] || fail "dpkg --audit says: $audit"
}

check_edit() {
    grep -q '^deny = \["exe"\]$' "${root}/etc/slipcase/open.toml" ||
        fail "the administrator's edit is gone"
}

start "from slipcase-open"
on_root -i "$old_open"
edit_policy
on_root -i "$new_open" "$new_desktop"
check_whole
check_edit
echo "ok    $case_name"

start "from slipcase-desktop"
on_root -i "$old_desktop"
on_root -i "$new_desktop"
check_whole
echo "ok    $case_name"

start "from both"
on_root -i "$old_open" "$old_desktop"
edit_policy
on_root -i "$new_open" "$new_desktop"
check_whole
check_edit
echo "ok    $case_name"

# What `apt autoremove` or a tidy administrator does next. A purge as well as a
# removal, because a purge is what deletes a package's own configuration.
for verb in remove purge; do
    start "$verb the transitional package"
    on_root -i "$old_open"
    edit_policy
    on_root -i "$new_open" "$new_desktop"
    on_root "--$verb" slipcase-open
    check_whole
    check_edit
    echo "ok    $case_name"
done
