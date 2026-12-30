#!/bin/sh
# Write each program's pseudolocale catalog from its template.
#
# A pseudolocale translates nothing and changes everything: every message comes
# back accented and 40% longer, inside brackets. Run a debug build in it and
# three defects show themselves.
#
#   A string still in English is a string that never went through `t`.
#   A sentence with no brackets around it is one the catalog never saw.
#   A label with its end cut off is a layout built to the width of English.
#
#     ./po/pseudo.sh && POTEXT_LANG=en-x-pseudo cargo run -- container.slpc
#
# The tag is a BCP-47 private-use subtag because `potext` drops the `@modifier`
# from a locale name, so gettext's `en@pseudo` would arrive as plain `en`. The
# catalogs are compiled into debug builds alone.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

pseudo() {
cd "$2"
pot="po/$1.pot"
out=po/en-x-pseudo.po

# The filter leaves `{placeholders}` alone, because they are looked up by name
# at run time. The charset is forced to UTF-8 before it, because `msgfilter`
# drops every non-ASCII byte the filter writes into a catalog declared ASCII.
msgen "$pot" |
    sed 's/charset=[A-Za-z0-9_-]*/charset=UTF-8/' |
    msgfilter --keep-header --output-file="$out" awk '
{
    line = $0
    out = ""
    while (match(line, /\{[^}]*\}/)) {
        out = out accent(substr(line, 1, RSTART - 1)) substr(line, RSTART, RLENGTH)
        line = substr(line, RSTART + RLENGTH)
    }
    out = out accent(line)
    # Four tenths again in dots: the padding a translation is likely to need,
    # made of a character no message contains, so a clipped label is obvious.
    pad = ""
    for (i = 0; i < int(length($0) * 0.4) + 1; i++) pad = pad "·"
    # `printf` and not `print`: the newline `print` adds becomes part of the
    # message, and `msgfmt` refuses a msgstr that ends in one where the msgid
    # does not.
    printf "%s", "[" out " " pad "]"
}
function accent(s,   n, i, c, r) {
    n = ""
    for (i = 1; i <= length(s); i++) {
        c = substr(s, i, 1)
        r = c
        if (c == "a") r = "ä"; else if (c == "A") r = "Å"
        else if (c == "e") r = "é"; else if (c == "E") r = "É"
        else if (c == "i") r = "í"; else if (c == "I") r = "Î"
        else if (c == "o") r = "ö"; else if (c == "O") r = "Ö"
        else if (c == "u") r = "ü"; else if (c == "U") r = "Ü"
        else if (c == "n") r = "ñ"; else if (c == "s") r = "š"
        n = n r
    }
    return n
}'

sed -i 's/^"Language: \\n"/"Language: en-x-pseudo\\n"/' "$out"
sed -i 's/^"Language-Team: LANGUAGE <LL@li.org>\\n"/"Language-Team: none\\n"/' "$out"
sed -i 's/^"Plural-Forms: nplurals=INTEGER; plural=EXPRESSION;\\n"/"Plural-Forms: nplurals=2; plural=(n != 1);\\n"/' "$out"

msgfmt --check --output-file=/dev/null "$out"
printf '%s %s: ' "$1" "$out"
msgfmt --statistics --output-file=/dev/null "$out" 2>&1
}

(pseudo slipcase-desktop "$here/..")
(pseudo slipcase-open "$here/../slipcase-open")
