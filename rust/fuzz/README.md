# Fuzzing the engine

The targets of cargo-fuzz (libFuzzer) for the parsers of untrusted bytes of
the crate, as the Go port fuzzes its own (its SECURITY.md). The rule: any
input leaves the code without a panic, in under 10 seconds, inside 256 MB. A
panic in the WebAssembly of @pdfjet/core is a trap.

| Target | The bytes as |
|---|---|
| `document` | the JSON of a document, `flow::write_json`, with the image `logo` |
| `image_png`, `image_jpeg`, `image_svg` | the image of a document of one image (the same target; the seeds differ; BMPs and WebPs too are seeds of `image_png`) |
| `image_webp` | a WebP image of up to a million pixels, `image::read_image`, whose size is that of its header |
| `font` | the user's font (its regular and bold face) of a document of a heading and paragraphs, with `ligatures` on for half of the inputs |
| `markdown` | (lossy UTF-8) the markdown element of a document |
| `request` | a request of the engine's own format, `request::write_request`, with every face of fonts/ |
| `pdf_reader` | a PDF, `pdf_reader::read_pdf`, each stream decoded |
| `xml` | XML, `xml_parser::parse_xml` |
| `decompressor` | the data of a filter of a PDF stream, the first byte picking the filter and the predictor |
| `otf` | a font, `OpenTypeFont::new`, the ligatures of its GSUB table, `ligature::Ligatures::read`, and its CFF table (or the bytes) subset, `cff_subset::subset_cff` |
| `varfont` | a variable font, `varfont::VariableFont::new`, and its instances at the least, default and greatest values of its axes, each read back by `OpenTypeFont::new` |
| `image_size` | an image measured before a request is drawn: its kind, a PNG's pixels, an SVG's cost |
| `svg_path` | (lossy UTF-8) the `d` of an SVG path |
| `markup` | (lossy UTF-8) a paragraph of markup |

The documents are drawn as the module of @pdfjet/core draws them: its six
bundled faces, the `bundled-fonts` feature, a fixed date and ID.

## Running

With a nightly Rust and cargo-fuzz (`cargo install cargo-fuzz`), from this
folder:

    cargo +nightly fuzz run -O -s none document -- -timeout=10 -rss_limit_mb=256 -max_len=65536

`-s none`: the crate is safe Rust but for src/wasm.rs, which no target
builds; without AddressSanitizer a run is faster and its memory is what the
code takes. The `-max_len` of each: 65536 for documents, images, PDFs and
the image size (70000 for `font` and `otf`, whose seeds are larger, and
131072 for `varfont`, whose seeds are variable fonts), 32768 for SVG, XML
and requests, 16384 for `decompressor`, 8192 for `markup`, 4096 for
`markdown` (a document of 4 KB of Markdown takes about 10 ms) and
`svg_path`. `-fork=1 -ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1`
keeps a run going past its findings.

With FUZZ_DEBUG set, the targets that draw a document print its refusal,
or None for a PDF: `FUZZ_DEBUG=1 target/x86_64-unknown-linux-gnu/release/document file.json`.

Seed the corpus (`corpus/<target>/`, not in git) with the files of its kind:
json-examples/*.json and the documents of the samples of npm/README.md and
npm/llms.txt for `document`; PNGs, JPEGs, BMPs and SVGs of tests/testdata/images,
json-examples and testdata/markdown-images; the WebPs of tests/testdata/webp; small .otf and .ttf fonts;
Markdown files; small PDFs. A finding is written to `artifacts/<target>/`;
`cargo +nightly fuzz tmin -O -s none <target> <file>` makes it smaller. Each
one fixed has its regression test, with its input under testdata/fuzz/ or in
the test.

While fuzzing (`cfg(fuzzing)`) the streams of a PDF that was read may decode
to 1 MB in all, not 256 MB, as the Go port's FuzzPDFRead has it: a few KB of
input reach the limit, and the ways past it are found.
