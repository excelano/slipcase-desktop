#!/bin/sh
# Re-read every translatable string out of both programs' sources, and bring
# each program's catalogs up to date with what it found.
#
# Run it after changing any sentence a person reads, and commit what it
# changes. It is a command rather than a build step because it needs `gettext`,
# which a build on Windows does not have.
#
# `xgettext` has no Rust, so the files are handed to it as C. C joins adjacent
# string literals and Rust does not, and C reads the `r` of a raw string as an
# identifier, so write every message as one ordinary literal. The warnings it
# prints are Rust lifetimes and apostrophes in comments. They would also hide a
# genuine miss, which `pseudo.sh` beside this is how to find.
#
# Author: David M. Anderson
# Built with AI assistance (Claude, Anthropic)
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

update() {
    domain=$1
    cd "$2"
    pot="po/$domain.pot"

    # Sorted so that two machines produce the same file.
    sources=$(find src -name '*.rs' | sort)

    # `--keyword` with no argument drops xgettext's built-in C keywords. In
    # `tc:1c,2` the first argument is the context and the second the message;
    # in `tn:1,2` they are the singular and the plural.
    xgettext \
        --language=C \
        --from-code=UTF-8 \
        --keyword \
        --keyword=t \
        --keyword=tc:1c,2 \
        --keyword=tn:1,2 \
        --add-comments=Translators: \
        --sort-by-file \
        --package-name="$domain" \
        --msgid-bugs-address=https://github.com/excelano/slipcase-desktop/issues \
        --output="$pot" \
        $sources

    # No version, or every catalog would show a diff for every release.
    sed -i "s/^\"Project-Id-Version: $domain VERSION/\"Project-Id-Version: $domain/" "$pot"

    # `msginit` turns the placeholder xgettext writes into `charset=ASCII` where
    # every message is ASCII, and `msgfmt` then refuses the first German word.
    sed -i 's/charset=CHARSET/charset=UTF-8/' "$pot"

    # Where a message's English has changed, `msgmerge` moves the old German to
    # it and marks the entry `#, fuzzy`, which `potext` does not show.
    for catalog in po/*.po; do
        msgmerge --quiet --update --backup=none --previous "$catalog" "$pot"
        # `potext` cannot report a syntax error at run time.
        msgfmt --check --output-file=/dev/null "$catalog"
        printf '%s %s: ' "$domain" "$catalog"
        msgfmt --statistics --output-file=/dev/null "$catalog" 2>&1
    done
}

(update slipcase-desktop "$here/..")
(update slipcase-open "$here/../slipcase-open")
