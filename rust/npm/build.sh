#!/bin/bash
# The WebAssembly of @pdfjet/core: the engine with its fonts inside (and
# in fonts/ the faces it leaves out), built
# the same, byte for byte, on any computer with the Rust of
# rust-toolchain.toml: the paths of this folder and of Cargo's downloads
# written as /pdfjet and /cargo, not as they are here. Its SHA-256 is
# printed; compare it with the release's. THIRD-PARTY-NOTICES.txt is
# made again with it: the crates built in and their licenses.
#
#   ./build.sh
set -e
cd "$(dirname "$0")/.."
root=$PWD
cargo_home=${CARGO_HOME:-$HOME/.cargo}
export RUSTFLAGS="-C target-feature=+simd128 --remap-path-prefix=$root=/pdfjet --remap-path-prefix=$cargo_home=/cargo"
cargo build -q --release --locked --lib --target wasm32-unknown-unknown --features bundled-fonts
cp target/wasm32-unknown-unknown/release/pdfjet.wasm npm/pdfjet.wasm
cp json-schema/pdfjet.schema.json npm/pdfjet.schema.json
# The faces of the fonts that the module does not carry, given in the
# options by those who use them: Plex Serif, and Cascadia Mono's italics
rm -rf npm/fonts && mkdir npm/fonts
cp fonts/IBMPlexSerif/IBMPlexSerif-{Regular,Bold,Italic,BoldItalic}.otf fonts/CascadiaMono/CascadiaMono-{Italic,BoldItalic}.otf npm/fonts/
python3 -I third-party-notices.py --crate . --target wasm32-unknown-unknown --features bundled-fonts \
    --title "pdfjet.wasm of @pdfjet/core holds the work of others, each under its own
license. The fonts and their license are in FONTS.txt; the rest follows." \
    --section "libm: the notices of its trigonometry=third-party/libm-sun.txt" \
    --section "The ICC profile=third-party/icc-profile.txt" \
    --out npm/THIRD-PARTY-NOTICES.txt >/dev/null
sha256sum npm/pdfjet.wasm
