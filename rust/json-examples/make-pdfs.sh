#!/bin/bash
# The PDF of each document of this folder, beside it, drawn by the Rust
# engine (../examples/json_pdf.rs); its images are the files of this
# folder by their names without the extension (logo.svg is "logo").
#
#   ./make-pdfs.sh
cd "$(dirname "$0")" || exit 1
(cd .. && cargo build -q --release --example json_pdf) || exit 1
for json in *.json; do
    ../target/release/examples/json_pdf "./$json" "${json%.json}.pdf" || exit 1
    echo "${json%.json}.pdf"
done
