#!/bin/bash
# Checks that every place that holds the version of PDFjet holds the same one,
# and that CHANGELOG.md gives it a date: the producer strings of the four
# ports, Example_37's Data Matrix text in its four versions, and the tests of
# the producer string. Prints the version, as v9.1.1 (its tag), or the places
# that differ and fails; and the Rust port's crate, npm package and lock
# files, in rust/. The producer is "PDFjet 9.2.3" since 9.2.3, without the
# v of before ("PDFjet v9.2.1"), which --at an older tag still reads (the
# owner, 7 December 2026). The package scripts run it, as the version was read from one file
# of each and nothing saw a port left behind (review of 17 October 2026).
#
#   util/check-version.sh                the version, checked
#   util/check-version.sh --draft        the same, with no date asked of CHANGELOG
#   util/check-version.sh --at v9.1.7    the files of that commit, not of this tree
#
# An even version, such as 9.2.0, is the customer builds between releases:
# its CHANGELOG heading is "## v9.2.0 — customer builds, not released", and
# the install lines of README.md and the guides are not checked.

cd "$(dirname "$0")/.." || exit 1

DRAFT=""
AT=""
while [ $# -gt 0 ]; do
    case $1 in
        --draft) DRAFT=1; shift ;;
        --at) AT=$2; shift 2 ;;
        *) echo "Unknown option $1" >&2; exit 1 ;;
    esac
done

# The text of a file, of the commit asked for or of this tree.
content() {
    if [ -n "$AT" ]; then
        git show "$AT:$1"
    else
        cat "$1"
    fi
}

PRODUCER=$(content com/pdfjet/PDF.java | sed -n 's/.*producer = "\(PDFjet v\{0,1\}[0-9.]*\)".*/\1/p')
NUMBER=${PRODUCER##* }
VERSION=v${NUMBER#v}
if [ -z "$PRODUCER" ]; then
    echo "Could not read the version from com/pdfjet/PDF.java" >&2
    exit 1
fi
NUMBER=${VERSION#v}
failed=0

# Each file must hold the text.
expect() {
    if ! content "$1" | grep -qF -- "$2"; then
        echo "$1 does not hold $2" >&2
        failed=1
    fi
}

# The version of Maven's com.pdfjet:pdfjet-fonts-world, the release its fonts
# last changed in, from maven/pdfjet-fonts-world.version (since 12 December
# 2026); a commit without that file published it at every release.
WORLD=$(content maven/pdfjet-fonts-world.version 2> /dev/null | grep -v '^#' | cut -d' ' -f1)
if [ -n "$WORLD" ]; then
    expect com/pdfjet/BundledFonts.java "WORLD_VERSION = \"$WORLD\";"
else
    WORLD=$NUMBER
fi

# The version of Maven's com.pdfjet:pdfjet, from maven/pdfjet.version when a
# release is not published there (9.2.9, 15 December 2026); else the release.
MAVEN=$(content maven/pdfjet.version 2> /dev/null | grep -v '^#' | cut -d' ' -f1)
[ -n "$MAVEN" ] || MAVEN=$NUMBER

# The version of the packages of NuGet, from nuget/pdfjet.version when a
# release is not published there (9.3.3, 31 December 2026); else the release.
NUGET=$(content nuget/pdfjet.version 2> /dev/null | grep -v '^#' | cut -d' ' -f1)
[ -n "$NUGET" ] || NUGET=$NUMBER

# Each version in the install lines of a file is the one of its package:
# WORLD for com.pdfjet:pdfjet-fonts-world (a <version> belongs to the
# <artifactId> before it), MAVEN for com.pdfjet:pdfjet, NUGET for
# --version and Version="...", else NUMBER. The second argument, 1, asks for at
# least one install line.
checkInstallLines() {
    local found
    found=$(content "$1" | awk '{
        line = $0
        re = "<artifactId>[a-z-]+</artifactId>|<version>[0-9.]+</version>|com\\.pdfjet:[a-z-]+:[0-9.]+"
        re = re "|--version [0-9.]+|Version=\"[0-9.]+\"|from: \"[0-9.]+\"|/v9@v[0-9.]+"
        while (match(line, re)) {
            m = substr(line, RSTART, RLENGTH)
            line = substr(line, RSTART + RLENGTH)
            if (m ~ /^<artifactId>/) {
                gsub(/<\/?artifactId>/, "", m); artifact = m; continue
            }
            package = ""
            if (m ~ /^<version>/) package = artifact
            if (m ~ /^com\.pdfjet:/) { split(m, part, ":"); package = part[2] }
            nuget = m ~ /^(--version |Version=)/
            match(m, /[0-9]+(\.[0-9]+)+/)
            kind = package == "pdfjet-fonts-world" ? "world" : (package == "pdfjet" ? "maven" : "main")
            if (nuget) kind = "nuget"
            print NR, kind, substr(m, RSTART, RLENGTH)
        }
    }')
    if [ -z "$found" ] && [ "${2:-}" = 1 ]; then
        echo "$1 has no install lines with a version: the check found nothing to check" >&2
        failed=1
    fi
    while read -r n kind v; do
        [ -z "$n" ] && continue
        want=$NUMBER
        [ "$kind" = world ] && want=$WORLD
        [ "$kind" = maven ] && want=$MAVEN
        [ "$kind" = nuget ] && want=$NUGET
        if [ "$v" != "$want" ]; then
            echo "$1 line $n names $v, not $want" >&2
            failed=1
        fi
    done <<< "$found"
}

for file in com/pdfjet/PDF.java net/pdfjet/PDF.cs src/pdf.go Sources/PDFjet/PDF.swift; do
    expect "$file" "\"$PRODUCER\""
done
for file in examples/Example_37.java examples/Example_37/Example_37.cs \
        src/examples/example37/main.go Sources/Example_37/main.swift; do
    expect "$file" "PDFjet $NUMBER"
done
for file in tests/java/com/pdfjet/ReviewWriterTest.java tests/dotnet/ReviewWriterTest.cs \
        src/review_writer_test.go tests/swift/ReviewWriterTests.swift; do
    expect "$file" "$PRODUCER"
done
# The Rust port, in rust/ since 31 December 2026: a commit before has none
if content rust/Cargo.toml > /dev/null 2>&1; then
    expect rust/src/pdf.rs "\"$PRODUCER\""
    expect rust/npm/package.json "\"version\": \"$NUMBER\""
    # The version of a Cargo.toml is a line of its own; in a Cargo.lock it is
    # the line after the crate's name
    if ! content rust/Cargo.toml | grep -qxF "version = \"$NUMBER\""; then
        echo "rust/Cargo.toml does not give the version $NUMBER" >&2
        failed=1
    fi
    for file in rust/Cargo.lock rust/fuzz/Cargo.lock; do
        if ! content "$file" | grep -A1 '^name = "pdfjet"$' | grep -qxF "version = \"$NUMBER\""; then
            echo "$file does not give pdfjet the version $NUMBER" >&2
            failed=1
        fi
    done
fi

# An even number is the customer builds between two releases (TODO.md, "The
# numbers"): its CHANGELOG heading says so, and README.md's install lines
# keep naming the last release, which is what the public installs
if [ -z "$DRAFT" ] && [ $(( ${NUMBER##*.} % 2 )) -eq 0 ]; then
    # or, for a pre-release such as 9.2.6, its date and "pre-release"
    if ! content CHANGELOG.md | grep -qxE "## $VERSION — (customer builds, not released|[0-9]{4}-[0-9]{2}-[0-9]{2}, pre-release)"; then
        echo "CHANGELOG.md has no \"## $VERSION — customer builds, not released\" or \"— YYYY-MM-DD, pre-release\"" >&2
        failed=1
    fi
elif [ -z "$DRAFT" ]; then
    if ! content CHANGELOG.md | grep -qE "^## $VERSION — [0-9]{4}-[0-9]{2}-[0-9]{2}\$"; then
        echo "CHANGELOG.md has no \"## $VERSION — YYYY-MM-DD\": give the release its date" >&2
        failed=1
    fi
    # The install lines of README.md and of the four guides for AI coding
    # assistants, Maven, Gradle, NuGet, SwiftPM and go get, name the version
    # being released: on 3 November 2026 the main package's said 9.1.5 and
    # the fonts' 9.1.7, and 9.2.1's guides went out naming 9.1.9. The one
    # exception is Maven's com.pdfjet:pdfjet-fonts-world, which names the
    # version of its fonts, WORLD below, published only when they change.
    for file in README.md llms-java.txt llms-dotnet.txt llms-go.txt llms-swift.txt; do
        checkInstallLines "$file" 1
    done
fi

# The font classes of pdfjet-fonts-world say how to add it, at WORLD
if [ -z "$DRAFT" ] && [ -n "$(content maven/pdfjet-fonts-world.version 2> /dev/null)" ]; then
    if [ -n "$AT" ]; then
        fontFiles=$(git ls-tree --name-only "$AT" com/pdfjet/fonts/ | grep '\.java$')
    else
        fontFiles=$(ls com/pdfjet/fonts/*.java)
    fi
    for file in $fontFiles; do
        checkInstallLines "$file"
    done
fi

if [ $failed -ne 0 ]; then
    exit 1
fi
echo "$VERSION"
