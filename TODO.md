# PDFjet — the plan

The library work that is open, in the four ports (Java, C#, Go and Swift),
and the checks that hold before each release. What each release brought is in
CHANGELOG.md; the work that is done is in the history of this file.

The library takes fixes and what belongs to writing a correct, compact PDF;
new features go to PDFjet Pro.

## The numbers

Releases are odd: 9.1.5, 9.1.7, 9.1.9, 9.2.1, 9.2.3, 9.2.5, 9.2.7, then 9.2.9. PDFjet Pro is released
with the library, the same day, with the same number.

After each release, main is the next even number, for customer builds: after
9.2.5, main is 9.2.6. Faults found after a release are fixed there, with
their tests.

1. A customer build is never public: no tag of the even number (Go and
   SwiftPM take versions from tags), nothing uploaded to NuGet or Maven
   Central, no GitHub release. The producer string says the even number,
   so a PDF tells it was made by a customer build. README.md's install
   lines name the last release; CHANGELOG.md has "## v9.2.6 — customer
   builds, not released" over the changes.
   The exception: 9.2.6, a pre-release (the owner, 12 December 2026), for
   the fix of 9.2.5's grid: the tag, a GitHub release marked pre-release
   with the zips, nothing on Maven Central or NuGet; its CHANGELOG heading
   "## v9.2.6 — 2026-12-12, pre-release".
2. The even number is released as the next odd one: its CHANGELOG section
   becomes "v9.2.7 — the date", the version moves to 9.2.7, and the release
   goes out as any release does; then main becomes 9.2.8.
3. After 9.2.9 the next release is 9.3.1, not 9.2.11 (the owner, 22
   December 2026): object streams in all four ports. Main stays 9.2.10
   until then.
4. From 9.3.1 the five versions have one number: PDFjet for Rust (the
   crate `pdfjet`) and PDFjet for JavaScript (@pdfjet/core), at 1.0.x
   until then, are released as 9.3.1 too, a jump made once (the owner, 22
   December 2026). After it, "PDFjet 9.3.1" is the same engine in Java,
   C#, Go, Swift, Rust and JavaScript, and in Pro. pdfjet-rust stays a
   repository of its own; its tags become v9.3.1 and after.

## Parity: the five ports

The aim is the same features in all five: Java, C#, Go and Swift, which are
in step, and Rust (pdfjet-rust, also PDFjet.wasm and @pdfjet/core), which
was the smaller one. Go leads; a feature is done when every column has it,
or the row says why one does not. Rust's API is its own (JSON first, a
builder, and drawing classes), so a row is about what the PDF can have, not
about the same class names. ✓ has it, — does not.

Checked 22 December 2026, against pdfjet main (9.2.10) and pdfjet-rust main
(1.0.13).

| Feature | Java | C# | Go | Swift | Rust |
|---|---|---|---|---|---|
| PDF/UA-1 and PDF/A tagging | ✓ | ✓ | ✓ | ✓ | ✓ every PDF |
| Object streams for tagged PDFs | ✓ | ✓ | ✓ | ✓ | ✓ |
| Fonts: OpenType CFF and TrueType, subset | ✓ | ✓ | ✓ | ✓ | ✓ |
| Variable fonts (instances, rvrn) | ✓ | ✓ | ✓ | ✓ | ✓ |
| Kerning (GPOS) and ligatures | ✓ | ✓ | ✓ | ✓ | ✓ |
| Right to left: Hebrew, Arabic | ✓ | ✓ | ✓ | ✓ | ✓ |
| Complex scripts: Indic, Thai, Khmer, Lao, Burmese (shaping, dictionary line breaks) | ✓ | ✓ | ✓ | ✓ | — |
| CJK line breaking | ✓ | ✓ | ✓ | ✓ | ✓ |
| TextLine, TextBlock, Paragraph | ✓ | ✓ | ✓ | ✓ | ✓ |
| TextFrame | ✓ | ✓ | ✓ | ✓ | ✓ |
| TextColumn, TextFlow | ✓ | ✓ | ✓ | ✓ | — (its own flow of headings and paragraphs) |
| Table, BigTable | ✓ | ✓ | ✓ | ✓ | ✓ |
| Markdown | ✓ | ✓ | ✓ | ✓ | ✓ |
| Images: PNG, JPEG, BMP; ImageData once for many PDFs | ✓ | ✓ | ✓ | ✓ | ✓ (prepareImage) |
| SVG, with gradients | ✓ | ✓ | ✓ | ✓ | ✓ |
| Paths, lines, shapes, arcs | ✓ | ✓ | ✓ | ✓ | ✓ |
| Barcodes: QR, Code 128, EAN-13, UPC-A | ✓ | ✓ | ✓ | ✓ | ✓ |
| GS1-128 barcodes and GS1 Digital Link (GS1.digitalLink) | ✓ | ✓ | ✓ | ✓ | — |
| Data Matrix | ✓ | ✓ | ✓ | ✓ | — |
| PDF417 | ✓ | ✓ | ✓ | ✓ | — |
| Bar chart | ✓ | ✓ | ✓ | ✓ | ✓ |
| Line chart | ✓ | ✓ | ✓ | ✓ | ✓ |
| Donut and pie charts | ✓ | ✓ | ✓ | ✓ | ✓ |
| Scatter chart | ✓ | ✓ | ✓ | ✓ | — |
| Bookmarks (outline) | ✓ | ✓ | ✓ | ✓ | ✓ from the headings |
| Links | ✓ | ✓ | ✓ | ✓ | ✓ |
| Annotations: text notes, circles, squares, polygons | ✓ | ✓ | ✓ | ✓ | — |
| File attachments | ✓ | ✓ | ✓ | ✓ | ✓ |
| Form fields: check boxes, radio buttons, text fields | ✓ | ✓ | ✓ | ✓ | — |
| Optional content (layers) | ✓ | ✓ | ✓ | ✓ | — |
| Stamp (content drawn once as a form XObject, placed on many pages) | ✓ | ✓ | ✓ | ✓ | — (PDF.edit draws each page's overlay as a form XObject of its own) |
| Blend modes | ✓ | ✓ | ✓ | ✓ | — |
| Viewer settings: page layout, page mode | ✓ | ✓ | ✓ | ✓ | — |
| Encryption (AES-128, AES-256) | ✓ | ✓ | ✓ | ✓ | ✓ |
| Reading: merge, split, stamp existing pages | ✓ | ✓ | ✓ | ✓ | ✓ (PDF.edit) |
| Page sizes of any [width, height] | ✓ | ✓ | ✓ | ✓ | ✓ |

The Rust gaps, in the order to close them: the scatter chart (the line
chart DONE 22 December 2026, pdfjet-rust 645f5ff, the donut chart 24
December, 4847366); the barcodes (GS1-128 and GS1 Digital Link, Data Matrix, PDF417); complex
scripts, with HarfRust ("Later (2027): complex scripts in Rust and
PDFjet.wasm with HarfRust" below), after measuring what it adds to
pdfjet.wasm; then
Stamp, the annotations, blend modes, viewer settings, form fields and
optional content. TextColumn and TextFlow stay out: Rust's flow does what
they do. Each is a port of the Go code, with the four ports' tests and
example PDFs as its check.

## Checks before each release

- **PDFjet Pro, the same day, with the same number.** The library is tagged
  first, then PDFjet Pro: `./set-version.sh X` in pdfjet-pro, its tests
  against the release, CHANGELOG.md, the tag vX. The library's CHANGELOG
  says what changed in it, plainly.
- **PDFjet's HarfBuzz, released with it, the same number.** Go: once the
  tag vX of the library is pushed, `harfbuzz/go.mod` requires it
  (`cd harfbuzz && go mod edit -require=github.com/edragoev1/pdfjet/v9@vX
  && go mod tidy`, the replace kept for working in the repository),
  committed with `go mod tidy` in `src/examples/example52` (which requires
  both modules; else `go vet` fails there), and that commit tagged
  `harfbuzz/vX`, as Go finds a module of a folder by the folder's tag. .NET: `package-nuget.sh X` makes
  `PDFjet.HarfBuzz.X.nupkg` beside `PDFjet` and `PDFjet.Fonts.World`, and
  checks it draws Khmer without hb-shape; the three are uploaded together.
- **The four ports agree.** `./check-examples.sh` builds and runs the
  examples and the unit tests of the four ports, compares the example PDFs
  with Java's, page by page and in every content stream, checks the PDF/UA and
  PDF/A files with veraPDF, opens the Java PDFs in PDFium, pdf.js and
  Poppler, and compares the snippets of the booklet in the four ports. The
  Build workflow runs the same checks on every push, but for the snippets,
  which it compiles and does not compare.
- **Swift where `Int` is 32 bits.** The Build workflow compiles the Swift
  library and its examples for 32-bit armv7 (`./check-swift-32bit.sh`, locally too), as
  the Swift Package Index builds every release for wasm32 and watchOS
  (`arm64_32`); it found 9.1.9's `0xFFFF_FFFF` there only after the tag.
- **The public API.** `./check-api.sh vX` (the last release) lists what
  was added and what was removed in each port: nothing is removed and no
  signature changes but those util/api-removed.txt lists, each with a line
  of CHANGELOG.md, and what is added is what CHANGELOG.md lists.
- **The manual viewer pass.** The PDFs in `pdf-files-to-test`, opened by
  hand in Acrobat Reader, and with NVDA where a file is tagged; see the README
  there for the files of each release. Example_42's shapes have their
  opacity in an ExtGState and in the annotation's `/CA`, which ISO 32000
  applies to the appearance, so a strict viewer could draw them at 25%:
  Acrobat draws them at 50%, as MuPDF, PDFium, Poppler and pdf.js do,
  beside squares of 50% and 25% over a black stripe (7 December 2026), so
  they stay as they are.
- **PAC.** The PDF/UA files in `pdf-files-to-test`, checked with PAC in
  Wine on Ubuntu; see the README there for which files go in.
- **Windows and macOS.** The Windows and macOS workflows, started by hand
  from the Actions tab on the commit to tag: Windows builds and runs the
  examples of the four ports, macOS the examples and the unit tests of Go.
  The Build workflow runs on Linux, with Swift on macOS too.
- **Benchmarks.** `benchmarks/run.sh` and the four ports' text and table
  benchmarks in `benchmarks/ports` and `benchmarks/table`, against the last
  release; the results are kept in their `results` folders.
- **Example_24.** The 2,546-page table in the four ports, against the last
  tag.

## Open

- **Later, not planned yet: fill in the form of an existing PDF (the
  owner, 14 December 2026).** Set the values of the AcroForm text fields
  and check boxes of a PDF that was read, such as a government or tax form,
  by the fields' names. Each filled field needs its appearance drawn, in a
  font that the form may not embed, so it is work of its own, not a small
  change; the most valued of the editing ideas of 14 December. Editing the
  text already on a page and true redaction stay out.

- **DONE (pdfjet-write 370390d, the Java Write on 9.2.9): Write's reference PDFs.** Move Write's Java jar
  to the 9.2.9 tag (get-libs.sh) and remake its reference PDFs
  (WRITE_OUT=... ./test.sh), so that Rust Write's check-pdf passes again:
  since 9.2.7's grid fix three documents differ, their headings higher.
  Dry run 15 December 2026, with the jar built from main (bf8790810) in a
  scratch worktree: test.sh 44/44, check-pdf all 13 the same (12 and the
  password one), PDF/A-3a and UA-1. Note: get-libs.sh is still on v9.2.5,
  not v9.2.7. The steps, in pdfjet-write:
  1. get-libs.sh: `PDFJET_TAG=v9.2.9`, and its comment; `./get-libs.sh`.
  2. `WRITE_OUT=$PWD/rust/tests/data/java ./test.sh` (44 passed).
  3. `mv rust/tests/data/java/password.pdf rust/tests/data/other/`.
  4. `rust/check-pdf.sh`: exit 0. Commit get-libs.sh and the 13 PDFs.

- **DONE: the 9.2.7 list (the owner, 12 December 2026)**, but for item 2,
  moved to 9.2.9 above.
  1. DONE 12 December 2026 (pdfjet-rust e80f359, with set_top_line and
     set_border_width): **Rust's BigTable: the setters of the other ports.** A column's text
     alignment (Rust has only `right_align_numbers`) and
     `set_vertical_lines(false)`; the benchmark's Rust statement has the
     vertical lines the other ports' do not. Tests beside the other ports'.
  2. Write's reference PDFs: moved to 9.2.9, above.
  3. DONE 12 December 2026 (pdf-libs-benchmarks 561955b): **The benchmark's
     version string.** `git describe` in pdf-libs-benchmarks'
     run-all.sh and run.sh scripts takes the `harfbuzz/v9.2.5` tag, and the
     log names PDFjet "harfbuzz/v9.2.5-3-g53877f752": `--match 'v*'`.
  4. DONE 12 December 2026: **One image used by many documents**, ImageData
     in the four ports (CHANGELOG, Unreleased (9.2.7)); in 9.2.7. The benchmark of
     12 December shows it, the letters with the PNG logo about twice the time
     of those with the SVG one.

- **DONE 12 December 2026 (for 9.2.7): the grid's empty line takes a
  larger paragraph's extra, and setParagraphGap is back** (CHANGELOG.md,
  Unreleased). A 13 pt name among 10 pt paragraphs took two lines more,
  and the benchmark's notice ran off the page. At the release: bump Write's
  Java jar and remake its reference PDFs (its check-pdf differs in three
  documents, the headings higher). The note as it was:
  **9.2.7: setParagraphGap back, as an opt-out of the grid.** 9.2.5 put
  TextFrame's rows on a grid of its main text, one empty line between
  paragraphs, so that frames side by side line up, and removed
  `setParagraphGap` (and TextFlow's gap argument) in the five ports and
  Rust: code that called it no longer compiles after the upgrade. Bring it
  back, additive: without it nothing changes (the grid, one empty line);
  with it the gap is those points and the rows after it are off the grid,
  as before 9.2.5, so frames side by side may not line up; one sentence in
  its doc says so. TextFlow's `add(paragraphs, gap)` back the same way.
  Tight gaps (4 to 6 pt) are what invoices, letters and labels ask for.
  Decided 12 December 2026 (the owner); the benchmark's SPEC went to one
  line between paragraphs for all four libraries meanwhile, and may go
  back to 6 pt once this is out.

- **Thai's two letters of another form.** Thai is real text (TextBlock),
  its lines Chrome's by ICU's dictionary, but ญ and ฐ take a form without
  their lower part before a lower vowel, by the font's GSUB, which PDFjet
  does not apply: a rare pair, drawn with the part that touches the vowel.
- **DONE 12 December 2026 (for 9.2.7): one image used by many documents,
  ImageData in the four ports.** A batch of 1,000 letters, each
  with a 386 by 395 RGBA PNG logo, spends nearly nine tenths of each letter
  on the logo (8.78 ms a letter, 1.00 without it, in Java): the PNG is
  decoded, its pixels and alpha split and both deflated again for every
  document. An image whose decoded and deflated data a second PDF can take
  as it is would make such a batch several times faster. To design,
  measured in the four ports first.
- **DONE 7 December 2026 (in 9.2.3): BigTable's wrapping measured as the line grows.**
  With SetWrapText, bigTableWrap measures the whole line again for each word
  it adds (`m.width(line + " " + word)`), so a field costs about the square
  of its words. TextBlock's way (Font's run and joinRuns): each word's run
  measured once and the line's width from the runs joined, exact to the bit,
  so every example PDF stays the same (check-examples.sh). Only without a
  fallback font, which measures in its own way. Long words are already cut
  by a binary search (bigTableRunesThatFit, bigTableCut). Measure first: the
  gain is for fields long enough to wrap over several lines. Swift's Font to
  be checked for run and joinRuns. Done already in the tools Worker's copy
  of BigTable, CSV to PDF (pdfjet-website f591aa7, about 30% faster on
  500 KB). Not planned for Forms' copy (pdfjet-forms src/pdf/BigTable.ts),
  whose fields are short answers (the owner, 30 November 2026).

- **DONE 7 December 2026 (in 9.2.3): Korean line breaking by design.** Korean is
  not counted by isCJK, on purpose, and breaks at its spaces; a test in each port.
  The note as it was: isCJK, which chooses how TextBlock
  breaks a line, counts the Hangul jamo (U+1100 to U+11FF) but not the
  11,172 syllables (U+AC00 to U+D7A3), in the four ports. So Korean breaks
  at its spaces, as English does: keep-all, which Korean documents mostly
  use, but by chance. A line is CJK only when more than half of it is, so a
  long run of Chinese with no spaces in a line mostly English is cut where
  it does not fit, without the kinsoku rules. (A Latin word in a line of
  Chinese is no longer cut, and the Chinese ranges are up to date, since 1
  November 2026, 718a8ae05 and b37e2bbee.) To do once a Korean reader has
  confirmed keep-all: Korean named on purpose, and a test of each case.

- **DONE 7 December 2026 (in 9.2.3): smaller tagged documents.** A cell
  holds its text, with no P in it, and an element has no /Type: the price
  list of 3,000 rows of 6 columns, PDF/A-3a and PDF/UA-1, from 4.9 MB to
  2.5 MB. The rest, about 120 bytes a cell, is the TD and its line of the
  xref table: object streams, below, would take most of it.

- **DONE 22 December 2026 (for 9.3.1): object streams.** Not the option
  planned here but on by default where they matter: a tagged PDF writes its
  structure elements 200 to a compressed object stream, with a
  cross-reference stream, when compression is on and the PDF is not PDF/A-1;
  in all five ports (Rust first, then Java, C#, Go and Swift, f085aff45).
  CHANGELOG.md, v9.2.10.

- **From Write: what its code does that the library should (22 December
  2026).** Write, the word processor on PDFjet for Rust, does four things
  of its own that belong in the library, in Go first and then the other
  ports, as the parity list asks:
  1. **The characters a font lacks, reported.** A character no font of its
     text has is drawn as an empty box, with no error; the library knows
     which (Font.lacks in Rust), and Write finds them again itself
     (check.rs, user_fonts.rs). The PDF is made as it is now, and the
     characters drawn as boxes are given with it, each with its font and
     where it is: in Java, C#, Go and Swift a list on the PDF after
     complete(), in Rust and @pdfjet/core beside the bytes. A fix of what
     the library tells, so the library's, not Pro's.
  2. **A font's details read from its file.** Family, weight, italic and a
     variable font's axes and their ranges, from the font's own tables,
     which the library already parses: fontInfo(bytes). Write reads them
     with skrifa (user_fonts.rs); a JavaScript program needs them for a
     font picker or to check a font uploaded. To decide: the library or
     Pro (it is a new feature).
  3. **Web and email addresses made links.** Write turns an address typed
     in the text into a link, tagged as PDF/UA asks and drawn blue and
     underlined (links.rs): http://, https://, www. and email addresses.
     In the library, off unless asked for, for paragraphs and Markdown.
     To decide: the library or Pro.
  4. **Maybe, Pro: the accessibility check of a document.** Write's
     check.rs: an image without a description, headings out of order, a
     language's letters in another alphabet; the warnings given back, not
     refused, beside what the library refuses already (an image with
     neither alt nor decorative).

- **@pdfjet/core: the cost of getting a document into the module (22
  December 2026).** Measured on the benchmark's documents, PDF/A-3a and
  PDF/UA-1, the same fonts: the Rust program compiled to WebAssembly, its
  data made inside the module, takes 1.13 ms for the invoice and 4.83 for
  the statement; PDFjet.wasm's JSON pdf() 1.39 and 6.28; the drawing API
  (@pdfjet/core/draw) 1.60 and 6.86, each drawOn its settings as JSON.
  Profiled the same day (Node --cpu-prof, a module with its names; the
  JSON documents natively too, as slow as in WebAssembly): not the parse
  (0.01 ms the invoice, 0.23 the statement) nor JSON.stringify (0.09), but
  1. the JSON engine's text: refuse_unshaped and needs_shaping decode
     every character of every paragraph for nine ranges, where one look
     at the bytes (none from 0xE0 up) settles most text; and the text
     made characters more than once (markup::str_of and runes_of,
     font::runes_of, ligated_runes): some 14% of the report, 0.8 ms;
  2. the fonts and images copied into the module for each document (put,
     writeDocument): 4-7%, which prepareFont and prepareImage save;
  3. a table's checks of each field (is_number, the split of its text):
     some 3% of the statement.
  Made cheaper for pdf() and the drawing API both (Forms too).
  **1 and 3 DONE 23 December 2026, for 9.3.1** (pdfjet-rust c5ee5df): the
  shaping check by bytes, a paragraph's direction read up to its first
  letter, ASCII a byte a character, a large table's fields not split and
  joined. The same PDFs; natively 9% fewer instructions for the report and
  10% for the statement; in Wasm the JSON report about 10% faster, the
  statement 11%. Left: 2, for which the benchmark's rule (each document
  given its bytes) leaves no room.

- **DONE 23 December 2026, for 9.3.1: the drawing API (@pdfjet/core/draw)
  draws the benchmark's documents.** pdfjet-rust 8256679: Paragraph and
  TextFrame (a frame going on over pages, skip()), StructElem.ARTIFACT,
  Cell.setBorderWidth and setBorderColor, and Table.setFooter (as
  BigTable's: drawn before its pages are written). The benchmark's Wasm
  program draws with them (pdf-libs-benchmarks, branch wasm-draw-api, until
  9.3.1 is on npm); its pages are the Rust port's, pixel for pixel. A
  Table's cells crossed as JSON, each with its style, 21.9 ms for the
  statement against Rust's 5.2; since pdfjet-rust def8c0c each style is
  sent once, about 9 ms (Java 8.3, C# 9.2, Go 7.8).

- **Before the crate `pdfjet` is published on crates.io: what is public.**
  Write builds on the crate's source folder and uses parts of it that were
  never meant as its API: pdf_obj::PdfObj, bytes::crc32,
  strings::trim_space, markdown::detached, pdf::joined and base. Once on
  crates.io, every public module is a promise to its users. Each of these
  is made an API of its own, documented and tested, or private, and Write
  has its own copy; then `cargo public-api` (or a list kept as check-api.sh
  keeps the four ports') shows what the crate promises.

- **DONE 14 December 2026: how well AI assistants write PDFjet code.**
  10 tasks, Java and C#, Haiku and Sonnet, with the guide and without (the
  harness is local, not in this repo). With the guide, before the work: 26
  of 40 programs passed; without it 7 of 40. After the guides' "Names that
  are easy to guess wrong" and three library changes for 9.2.9 (a page
  added twice is added once, Table.setTextAlignment, addFooter(null)
  explained): 78 of 80, two tries each; Sonnet 40 of 40, Haiku 38 of 40.
  The two failures were Haiku's own: a helper method without `throws
  Exception`, and a kanji mistyped in a `\u` escape, which two rules of
  the guides now cover. To run again before each release.
  The task as it was planned:
  About 10 everyday tasks
  (an invoice with a logo and a table, a 20-page report with page numbers,
  a letter in Bulgarian, a CSV file as a table, a form, a chart), written by
  a small model once with the language's llms guide and once without; a
  script compiles and runs every program and checks the PDF (it opens, the
  pages and text are there, PDF/UA passes). Gives the share that works the
  first time, and the traps to add to the guides.

- **DONE 13 December 2026: the benchmarks again, on the .ttf files**
  (pdf-libs-benchmarks a38c7c1 and fdef067: run-2026-12-13-all-ttf and
  run-2026-12-13-all-otf, which the report's switch shows beside the main
  run). pdf-libs-benchmarks gave
  PDFjet the .otf files of IBM Plex Sans and Noto Sans and the other
  libraries the .ttf files. The same run with every library on the .ttf
  files, to show beside it, both on the tag of the release, the machine
  otherwise idle.

- **2027: the masks and filters of logos made in Illustrator (the
  owner, 11 December 2026).** So that Forms embeds such logos as SVG, not
  as a PNG of 0.8 MB (the Thunderbird logo: 13 KB as SVG): a filter that
  changes nothing, as Illustrator's Adobe_OpacityMaskFilter, a single
  feColorMatrix of the identity matrix, is ignored; a mask whose content
  is a single shape filled with a gradient is drawn as a soft mask of that
  gradient, as the fades of gradient stops are. Any other mask or filter
  is drawn as now, and Forms keeps sending such a file to PNG (the VS Code
  icon's drop shadows). In the five ports, then Forms (src/SVGImage.ts,
  src/pdf/SVG.ts, the editor's preview, svgWarnings.ts), with the sizes
  before and after.

- **SVG masks: planned.** They matter for PDFjet itself: a program that
  draws an SVG with a mask has no other way, where Forms sends such a file
  to PNG. SVGImage draws gradients as shadings and fades their stops through
  a soft mask (December 2026), but a mask element is not drawn: the shapes
  it masks are drawn whole. A mask would be its content, drawn into a
  transparency group of its own (a form XObject with its own /Resources, its
  shadings and graphics states), the /SMask of a graphics state with /S
  /Luminosity, under the mask's maskUnits, maskContentUnits and its x, y,
  width and height. SVG masks a group as one, where the reader draws path by
  path, so a masked group would be drawn into a group XObject too. Of the
  logos tried, only the Thunderbird logo has one, a faint highlight near the
  head, not seen at the size of a logo (1.9% from Chrome without it).
  Gradients on strokes and on text, drawn in the mean color of their stops,
  are left for the same day.

- **Later (2027): complex scripts in Rust and PDFjet.wasm with HarfRust.**
  HarfRust (github.com/harfbuzz/harfrust, MIT) is the HarfBuzz project's
  own port of HarfBuzz to Rust, pure Rust, so it builds for WebAssembly with
  no C toolchain. PDFjet for Rust draws Hindi, Khmer and the other complex
  scripts as boxes today, having no shaper; with HarfRust as an optional
  cargo feature (`shaping`) it would draw them as the other ports do, as
  Go does with go-text and .NET with PDFjet.HarfBuzz. First measure what it
  adds to the wasm module (1.7 MB compressed in 1.0.11), then decide whether
  @pdfjet/core takes it or a separate module does. Its font reader,
  read-fonts, and HarfRust itself go into the third-party notices.
  With it, one Rust executable or one wasm module draws every script with
  nothing from the platform (no java.awt.font, Core Text or Android). What
  the shaper does not do:
  - Line breaks of Thai, Lao, Khmer and Burmese, written without spaces
    between words, need a dictionary, as ICU's in Java's
    DictionaryLineBreaks: in Rust, ICU4X's segmenter (Unicode license), its
    dictionaries several MB. In wasm, a module of its own, loaded only for
    such text.
  - Fonts: each script still needs its font, as the Noto fonts; an
    executable can carry them all, wasm keeps them as separate npm files,
    as the world fonts are.
  - Right to left (Arabic, Hebrew) stays as it is, apart from shaping.
  To check: the shaper reads the font file PDFjet embeds, so its glyphs
  may be written as text, with their text attached (ActualText), not as
  outlines, so that the text can be selected and searched.

- **Later, optional: Go with TinyGo.** TinyGo 0.44 (WebAssembly, WASI)
  built Example_51 unchanged on 25 November 2026, the same PDF as standard
  Go once uncompressed. Build and run every Go example with TinyGo and
  compare each PDF with standard Go's (images, SVG, barcodes, encryption,
  PDF/A included). If all match, one line in the Go README: "Builds with
  TinyGo (tested with TinyGo 0.44, WebAssembly/WASI): every example makes
  the same PDF as standard Go." If some fail, fix them or say nothing.

## Known and accepted (document, do not fix)

- Only Arabic and Persian letters are shaped by PDFjet itself. The Indic
  scripts, Sinhala, Khmer, Lao and Myanmar are drawn by `TextBlock` and
  `TextLine`, with the platform's shaper (java.awt.font, Android, Core
  Text) or PDFjet's HarfBuzz add-ons (HarfBuzzSharp in .NET, go-text in
  Go), or `HBShape` when set: their glyphs drawn as
  outlines, the text as the actual text of tagged content. PDFjet's font
  code reads no GSUB.
- No Nastaliq Urdu.
- No explicit bidi embedding, override or isolate controls.
- Poppler separates an Arabic comma from its word; MuPDF moves numbers next to
  words and can move a bracket at a line end.
- MuPDF puts spaces inside vowelled Arabic and Hebrew words drawn from `.otf`
  fonts; Poppler extracts them whole.
- Readers disagree on `EncryptMetadata false`, so PDFjet always encrypts the
  metadata and says so.
- Full CommonMark is not planned: PDFjet's Markdown is the practical subset
  that documents use, as its Bidi covers what text needs without the whole of
  UAX #9.
- No GIF and no TIFF images: a GIF or a TIFF is a PNG in one command of
  any free converter, without loss. PDFjet reads PNG, JPEG, BMP and SVG,
  and Markdown for documents; not HTML.
- No text extraction: PDFjet makes PDFs.
- Any `.ttf` or `.otf` file can be loaded, and it is embedded as a subset.
