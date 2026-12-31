#!/bin/bash

# Checks the Rust port, rust/: its formatting (cargo fmt), its lints (cargo
# clippy, a warning fails) and its tests (cargo test), with the features a
# program has by default and then with the feature encryption, which PDFjet
# Write asks for. The Rust is the one of rust/rust-toolchain.toml, which
# rustup installs. The fuzzing (rust/fuzz/README.md) and the checks of the npm
# package (test.mjs, types-test.mjs and check-docs.mjs of rust/npm, with
# veraPDF and tsc) are run before a release, not here.
cd "$(dirname "$0")/rust" || exit 1

cargo fmt --check || exit 1
cargo clippy --locked --all-targets -- -D warnings || exit 1
cargo clippy --locked --all-targets --features encryption -- -D warnings || exit 1
cargo test --locked || exit 1
cargo test --locked --features encryption
