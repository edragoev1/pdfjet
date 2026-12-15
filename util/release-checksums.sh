#!/bin/bash
# Writes SHA256SUMS, the SHA-256 of each file of a GitHub release, and
# SHA256SUMS.asc, its signature by the same GPG key that signs the Maven
# Central bundle (package-maven.sh). The files of a release are built on this
# machine, not by GitHub, so GitHub cannot attest how they were built; the
# signed list lets anyone check that a file is the one PDFjet Software
# released:
#
#   gpg --verify SHA256SUMS.asc SHA256SUMS
#   sha256sum --check --ignore-missing SHA256SUMS
#
# Run by the owner, in a terminal, as gpg asks the passphrase of the key:
#
#   util/release-checksums.sh release-assets \
#       .commercial-packages/PDFjet-ForJava-Core.zip .commercial-packages/PDFjet-For.NET-Core.zip \
#       release-assets/PDFjet.jar release-assets/PDFjet.dll \
#       .commercial-packages/PDFjet-ForJava-Core-X.Y.Z.cdx.json .commercial-packages/PDFjet-For.NET-Core-X.Y.Z.cdx.json
#
# The first argument is the folder SHA256SUMS and SHA256SUMS.asc are written
# to; the rest are the files, named in the list as they are named in the
# release, without their folders. GPG_KEY chooses a key other than the
# default one, as in package-maven.sh. PDFJET_UNSIGNED=1 writes the list
# without a signature, to look at; it is not for a release.

set -euo pipefail

if [ $# -lt 2 ]; then
    echo "Usage: $0 OUTPUT_FOLDER FILE..." >&2
    exit 1
fi
out=$1
shift
mkdir -p "$out"

# Two files of one name could not both be in a release, nor told apart in
# the list.
names=$(for f in "$@"; do basename "$f"; done | LC_ALL=C sort)
if [ -n "$(uniq -d <<< "$names")" ]; then
    echo "Two files have the same name: $(uniq -d <<< "$names" | tr '\n' ' ')" >&2
    exit 1
fi

# Sorted by name, so that the same files give the same list.
sums=$out/SHA256SUMS
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
for f in "$@"; do
    [ -f "$f" ] || { echo "$f is not a file" >&2; exit 1; }
    printf '%s  %s\n' "$(sha256sum "$f" | cut -d' ' -f1)" "$(basename "$f")"
done | LC_ALL=C sort -k2 > "$tmp"
mv "$tmp" "$sums"
chmod 644 "$sums"
trap - EXIT

rm -f "$sums.asc"
if [ -n "${PDFJET_UNSIGNED:-}" ]; then
    echo "PDFJET_UNSIGNED: no signature; this list is not for a release." >&2
else
    gpg --yes --armor --detach-sign ${GPG_KEY:+--local-user "$GPG_KEY"} --output "$sums.asc" "$sums"
    if ! gpg --verify "$sums.asc" "$sums" 2> /dev/null; then
        echo "The signature of $sums does not verify." >&2
        exit 1
    fi
    echo "Signed by: $(gpg --verify "$sums.asc" "$sums" 2>&1 | sed -n 's/.*using [A-Z]* key \(.*\)/\1/p' | head -1)"
fi

cat "$sums"
if [ -n "${PDFJET_UNSIGNED:-}" ]; then
    echo "Wrote $sums, unsigned"
else
    echo "Wrote $sums and $sums.asc"
fi
