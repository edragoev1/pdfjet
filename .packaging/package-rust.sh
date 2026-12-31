#!/bin/bash
# Copies the Rust port of a release into the repository pdfjet-rust, beside
# this one or in PDFJET_RUST, and commits and tags it there with the
# release's number, as package-swift.sh does for Swift:
#
#   .packaging/package-rust.sh 9.3.5
#
# Cargo clones the whole history of a repository a program names, and this
# one's is about 1 GB. pdfjet-rust has the crate and the npm package alone.
# The work is done here, in rust/; nobody commits to pdfjet-rust by hand.
#
# The files are those of the tag vX.Y.Z of this repository, not of the
# working tree. pdfjet-rust keeps its own .github, its CI, and what git does
# not have there, such as target. pdfjet.wasm is built here from the tag and
# there from the copy, and must be the same file, byte for byte. Pushing
# pdfjet-rust and its tag is the owner's word: its branch main and the tag
# alone, never another branch of it.
set -e
cd "$(dirname "$0")/.."

VERSION=${1#v}
if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Give the version of the release, such as 9.3.5." >&2
    exit 1
fi
TAG=v$VERSION
git rev-parse -q --verify "refs/tags/$TAG" > /dev/null || { echo "No tag $TAG here." >&2; exit 1; }
git cat-file -e "$TAG:rust/Cargo.toml" 2> /dev/null || { echo "$TAG has no rust/." >&2; exit 1; }
util/check-version.sh --at "$TAG" > /dev/null

DEST=${PDFJET_RUST:-../pdfjet-rust}
if [ ! -e "$DEST/.git" ]; then
    echo "$DEST is not a git repository: clone pdfjet-rust there first." >&2
    exit 1
fi
DEST=$(cd "$DEST" && pwd)
if [ "$(git -C "$DEST" branch --show-current)" != main ]; then
    echo "$DEST is not on its branch main." >&2
    exit 1
fi
if [ -n "$(git -C "$DEST" status --porcelain)" ]; then
    echo "$DEST has changes that are not committed." >&2
    exit 1
fi
if git -C "$DEST" rev-parse -q --verify "refs/tags/$TAG" > /dev/null; then
    echo "$DEST already has the tag $TAG." >&2
    exit 1
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
git archive -o "$STAGE/rust.tar" "$TAG" rust
tar -xf "$STAGE/rust.tar" -C "$STAGE"
# The go.mod is this repository's, for its Go module
rm "$STAGE/rust/go.mod"

# Out with the files git has there, so that a file the release no longer has
# goes too, and in with the release's
git -C "$DEST" ls-files -z | grep -zv '^\.github/' | (cd "$DEST" && xargs -0 rm -f)
cp -R "$STAGE/rust"/. "$DEST"/
# The first lines of its README say where the work is done
perl -0pi -e 's|\A(# [^\n]*\n)|$1\n> A copy of each release of [PDFjet](https://github.com/edragoev1/pdfjet), from\n> its folder `rust/`, where the work on it is done. Issues are welcome there.\n|' "$DEST/README.md"
if ! grep -q '^> A copy of each release' "$DEST/README.md"; then
    echo "$DEST/README.md: the line that says where the work is done is missing" >&2
    exit 1
fi

"$STAGE/rust/npm/build.sh" > "$STAGE/here.txt"
"$DEST/npm/build.sh" > "$STAGE/there.txt"
if ! cmp -s "$STAGE/here.txt" "$STAGE/there.txt"; then
    echo "pdfjet.wasm built from the copy is not the one built from $TAG:" >&2
    cat "$STAGE/here.txt" "$STAGE/there.txt" >&2
    exit 1
fi
(cd "$DEST" && cargo test -q --locked > "$STAGE/tests.txt" 2>&1) || { tail -40 "$STAGE/tests.txt" >&2; exit 1; }

git -C "$DEST" add -A
git -C "$DEST" commit -q -m "PDFjet $VERSION, from the tag $TAG of https://github.com/edragoev1/pdfjet"
git -C "$DEST" tag -a "$TAG" -m "$TAG RELEASE"
cut -d' ' -f1 "$STAGE/there.txt" | sed 's/^/pdfjet.wasm, SHA-256: /'
echo "$DEST: PDFjet $VERSION committed and tagged $TAG; push it with: git -C $DEST push origin main $TAG"
