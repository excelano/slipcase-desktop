#!/bin/sh
# Remove what install.sh put in place, and rebuild the caches that indexed it.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
prefix="${HOME}/.local"
policy=""
keep_programs=""

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) prefix="${2:?--prefix needs a directory}"; shift 2 ;;
        --policy) policy="${2:?--policy needs a directory}"; shift 2 ;;
        --keep-programs) keep_programs=yes; shift ;;
        -h|--help)
            echo "usage: uninstall.sh [--prefix DIR] [--policy DIR] [--keep-programs]"; exit 0 ;;
        *) echo "uninstall.sh: unknown argument $1" >&2; exit 2 ;;
    esac
done

# The media type and the icon a container is drawn with are `slipcase-common`'s
# and are left alone: removing them here would take the file type away from
# every other Slipcase product on the machine.
rm -f \
    "${prefix}/share/applications/slipcase-desktop.desktop" \
    "${prefix}/share/applications/slipcase-container.desktop" \
    "${prefix}/share/icons/hicolor/scalable/apps/slipcase-desktop.svg"

[ -n "$keep_programs" ] || rm -f "${prefix}/bin/slipcase-desktop" "${prefix}/bin/slipcase-open"

# Only where it was asked for and nobody has edited it. It is an
# administrator's file, and an uninstall is no reason to lose what they wrote.
if [ -n "$policy" ] && [ -e "${policy}/slipcase/open.toml" ]; then
    if cmp -s "${here}/open.toml" "${policy}/slipcase/open.toml"; then
        rm -f "${policy}/slipcase/open.toml"
        rmdir "${policy}/slipcase" 2>/dev/null || true
        echo "removed ${policy}/slipcase/open.toml, which was untouched"
    else
        echo "left ${policy}/slipcase/open.toml alone; it has been edited"
    fi
fi

[ -x "$(command -v update-desktop-database || true)" ] &&
    update-desktop-database "${prefix}/share/applications" || true
[ -x "$(command -v gtk-update-icon-cache || true)" ] &&
    gtk-update-icon-cache -q -t -f "${prefix}/share/icons/hicolor" || true

echo "removed the Slipcase desktop integration from ${prefix}"
