# PDFjet for Rust and WebAssembly

Accessible PDFs from JSON. You describe the document, its headings,
paragraphs, lists, tables, images, barcodes and charts, and get back
the bytes of a PDF that is tagged for screen readers (PDF/UA-1) and ready
for archiving (PDF/A-3a). Every PDF, every time: there is nothing to turn on.

This is the source of two packages:

- **The crate `pdfjet`**, for Rust programs.
- **The npm package `@pdfjet/core`**, the same engine compiled to
  WebAssembly, for Node, Bun, Deno, Cloudflare Workers and browsers. Its
  README, with the whole JSON of a document, is [npm/README.md](npm/README.md).

PDFjet has made PDFs since 2001, in [Java, C#, Go and
Swift](https://github.com/edragoev1/pdfjet). This is its engine in Rust, with an API of its own: a document is JSON.

## Rust

```rust
let doc = r#"{"title": "Hello", "language": "en-US", "content": [{"heading": "Hello", "level": 1}]}"#;
let bytes = pdfjet::pdf(doc, &pdfjet::Options::new())?;
std::fs::write("hello.pdf", bytes)?;
```

The document is the JSON of [npm/README.md](npm/README.md); images and
fonts are given in `Options` by their names. The built-in fonts, IBM Plex
Sans and Cascadia Mono, are in the crate (the feature `bundled-fonts`, on
by default). [llms.txt](llms.txt) is the guide for Rust programs, with
samples: an invoice, a report made from data, a label drawn at points, a
PDF stamped.

## Build

```bash
cargo test                 # the engine's tests
npm/build.sh               # npm/pdfjet.wasm, and its SHA-256
cd npm && node test.mjs    # the package in Node (needs veraPDF and poppler)
```

`json-examples/make-pdfs.sh` draws each JSON example beside it.

## Editing PDFs

`editor::PdfEditor` makes a PDF of the pages of PDFs you already have:
pages stamped, turned, left out, reordered or merged from several PDFs,
with new pages between them (`examples/edit_pdf.rs`; in JavaScript,
`PDF.edit()`). The PDF it writes is PDF 1.7, the one kind of PDF here that
is not PDF/UA or PDF/A: the pages it reads were not made for them.

## The same bytes as the release

`npm/build.sh` builds `pdfjet.wasm` with the Rust of `rust-toolchain.toml`,
the paths of your computer left out of it, so that it is the same file on
every computer. Build it from the release's commit and compare its SHA-256
with the one in the release notes: the module npm gave you is this source.

## The folders

| Folder | What it holds |
| --- | --- |
| `src` | The engine |
| `tests`, `testdata` | Its tests, and the fonts they use in `testdata/fonts`, each with its license: IBM Plex Sans Arabic, Hebrew and Variable, and Source Sans 3 Italic, a variable .otf |
| `examples` | Small programs: a JSON document to a PDF, a PDF read, and others |
| `fonts` | IBM Plex Sans, IBM Plex Serif and Cascadia Mono, with their licenses: the variable fonts of Plex Sans (upright and italic) and Cascadia Mono (upright) built into the module, Plex Serif and Cascadia Mono's italics shipped in the npm package's `fonts` folder, and the static faces for the native engine |
| `json-examples` | Documents as JSON (an invoice, a receipt, a report, barcodes, a bar chart, a line chart, a donut chart, Markdown), each with its PDF |
| `json-schema` | The JSON Schema of a document |
| `npm` | The npm package `@pdfjet/core` |

## PDFjet Pro

E-invoices of ZUGFeRD, Factur-X and XRechnung, the Swiss QR-bill, the EPC
QR code, hyphenation and digital signatures (PAdES) are in PDFjet Pro for JavaScript, a module loaded in
place of this one, with the same `pdf()`. It is sold under a commercial
license: [pdfjet.com/javascript](https://pdfjet.com/javascript/).

## License

MIT, in [LICENSE](LICENSE). The fonts are under the SIL Open Font License
1.1, their texts in `fonts`. The crates built into the WebAssembly module
are under their own licenses, whose texts and notices
`third-party-notices.py` writes into `npm/THIRD-PARTY-NOTICES.txt`.
