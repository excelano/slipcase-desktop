#!/bin/sh
# Install the desktop integration DESIGN.md §8 describes: the two desktop
# entries and the application icon. Optionally the two programs alongside them,
# and the machine policy file.
#
# The media type and the icon a container is drawn with are not here. They are
# `slipcase-common`'s, declared once for every Slipcase product because two
# packages cannot ship one path; install that first, or the entries below have no
# type to be associated with.
#
# For a person installing by hand and for testing the association without
# building a package. The Excelano apt repository ships the same files from
# `packaging/debian`, and the two must agree about where things go.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
prefix="${HOME}/.local"
policy=""
programs=""
found_programs=""

# SPEC 4's, and the one place this script spells it: the guard below and the
# advice it prints have to agree, and a rename that reaches one and not the
# other leaves a check passing while the instructions beside it are wrong.
media_type='application/vnd.excelano.slipcase+zip'

usage() {
    cat <<'USAGE'
usage: install.sh [--prefix DIR] [--policy DIR] [--programs DIR] [--no-programs]

  --prefix DIR    where to install (default: ~/.local; use /usr/local for all users)
  --policy DIR    where the machine policy goes (default: none; /etc for a real one)
  --programs DIR  where the built slipcase-desktop and slipcase-open are
  --no-programs   install the desktop integration only

With neither --programs nor --no-programs, they are looked for where cargo
builds, release before debug, and installed if both are found.

The policy file is not installed unless asked for. It is the highest layer on
this platform, and a copy of it under ~/.local would be a control an
administrator did not put there and cannot see.
USAGE
}

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) prefix="${2:?--prefix needs a directory}"; shift 2 ;;
        --policy) policy="${2:?--policy needs a directory}"; shift 2 ;;
        --programs) programs="${2:?--programs needs a directory}"; shift 2 ;;
        --no-programs) programs="none"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "install.sh: unknown argument $1" >&2; usage >&2; exit 2 ;;
    esac
done

has_both() {
    [ -x "$1/slipcase-desktop" ] && [ -x "$1/slipcase-open" ]
}

# The programs, where they were not named and not refused.
#
# Cargo is asked where its target directory is rather than guessed at, because
# `[build] target-dir` in a Cargo configuration file moves it and no environment
# variable then says so. Guessing found nothing on the machine this was written
# on, which is how the guessing came out.
if [ -z "$programs" ]; then
    target_dir=""
    if command -v cargo >/dev/null 2>&1; then
        target_dir=$(cd "${here}/../.." && cargo metadata --format-version 1 --no-deps 2>/dev/null |
            sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
    fi
    [ -n "$target_dir" ] || target_dir="${here}/../../target"

    for candidate in "${target_dir}/release" "${target_dir}/debug"
    do
        if has_both "$candidate"; then found_programs="$candidate"; break; fi
    done
elif [ "$programs" != "none" ]; then
    has_both "$programs" || {
        echo "install.sh: $programs does not hold both slipcase-desktop and slipcase-open" >&2
        exit 1
    }
    found_programs="$programs"
fi

mkdir -p \
    "${prefix}/share/applications" \
    "${prefix}/share/icons/hicolor/scalable/apps"

install -m 0644 "${here}/slipcase-desktop.desktop" \
    "${prefix}/share/applications/slipcase-desktop.desktop"
install -m 0644 "${here}/slipcase-container.desktop" \
    "${prefix}/share/applications/slipcase-container.desktop"
# The entry above under its superseded name, from a prefix written to before.
rm -f "${prefix}/share/applications/slipcase-open.desktop"
install -m 0644 "${here}/icons/slipcase-desktop.svg" \
    "${prefix}/share/icons/hicolor/scalable/apps/slipcase-desktop.svg"

if [ -n "$policy" ]; then
    if [ -e "${policy}/slipcase/open.toml" ]; then
        echo "left ${policy}/slipcase/open.toml alone; it is already there"
    else
        mkdir -p "${policy}/slipcase"
        install -m 0644 "${here}/open.toml" "${policy}/slipcase/open.toml"
        echo "installed ${policy}/slipcase/open.toml"
    fi
fi

if [ -n "$found_programs" ]; then
    mkdir -p "${prefix}/bin"
    # Side by side: each starts the other from its own directory.
    install -m 0755 "${found_programs}/slipcase-desktop" "${found_programs}/slipcase-open" \
        "${prefix}/bin/"
    echo "installed slipcase-desktop and slipcase-open into ${prefix}/bin from ${found_programs}"
else
    echo "no programs installed; slipcase-desktop and slipcase-open must be on PATH for the entries to work"
fi

# Each is absent on a minimal system and each failure is survivable: the files
# are in place either way and the next login or the next package installation
# rebuilds these caches.
[ -x "$(command -v update-desktop-database || true)" ] &&
    update-desktop-database "${prefix}/share/applications" || true
[ -x "$(command -v gtk-update-icon-cache || true)" ] &&
    gtk-update-icon-cache -q -t -f "${prefix}/share/icons/hicolor" || true

echo "installed the Slipcase desktop entries and application icon under ${prefix}"

# Said rather than assumed. An entry naming a type nothing has declared is an
# entry no file manager will offer, and the symptom looks like an association
# fight rather than a missing package. Asked of `share/mime/types`, which is
# what `update-mime-database` writes, rather than of the filenames in
# `packages/`: every product names its declaration differently.
#
# Two questions, not one: whether this machine knows the type at all, and
# whether what it knows is the registered name or the provisional one it
# supersedes. A slipcase-common old enough to declare only the provisional name
# leaves a container typing as one string while the entry below claims another,
# and the alias runs from the old name to the new one, so nothing in the older
# database points the way this needs. Asked rather than stated as a version,
# because the version that fixed it is another repository's to change.
types="${prefix}/share/mime/types /usr/local/share/mime/types /usr/share/mime/types"
if ! grep -qsx "$media_type" $types
then
    echo
    if grep -qsx 'application/x.slipcase+zip' $types; then
        echo "This machine declares the Slipcase media type under the name the"
        echo "registration superseded. Upgrade slipcase-common, or run its"
        echo "install.sh, or nothing will associate a .slpc with this application."
    else
        echo "The Slipcase media type is not declared on this machine."
        echo "Install slipcase-common, or run its install.sh, or nothing will"
        echo "associate a .slpc with this application."
    fi
fi

echo
echo "check it with:"
echo "  xdg-mime query filetype SOME.slpc     # ${media_type}"
echo "  xdg-mime query default ${media_type}"
