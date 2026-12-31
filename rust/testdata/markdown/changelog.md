# Changelog

All notable changes to PDFjet are documented in this file. PDFjet ships four
parallel, hand-synchronized ports — Java (`com/pdfjet`), C# (`net/pdfjet`), Go
(`src`), and Swift (`Sources/PDFjet`) — kept behaviorally identical across
languages.

This is the first entry in this file; earlier releases were not tracked here.

## v9.2.2 — customer builds, not released

The faults found after 9.2.1 and small improvements, given to the customers
who need them before 9.2.3 (TODO.md, "The numbers"). Nothing yet.

## v9.2.1 — 2026-11-23

The release notes, the most important first; every change in detail follows,
under "In detail". In the four ports, Java, C#, Go and Swift, unless said.
It includes everything given to customers as the 9.2.0 builds.

### Highlights

- **Hindi, Khmer and the other Indic and Southeast Asian scripts in
  `TextBlock` and `TextLine`, and in `TextFrame` and `TextColumn`:** Hindi,
  Bengali, Tamil, Telugu, Kannada, Malayalam, Gujarati, Gurmukhi, Odia,
  Sinhala, Khmer, Lao and Burmese, shaped by a text engine and drawn as
  outlines, tagged for screen readers (PDF/UA); mixed with English, Arabic or
  Thai in one block; in Table cells; turned. Java and Android and Swift on
  Apple platforms use the platform's engine; .NET and Go add PDFjet's
  HarfBuzz, nothing to install (`PDFjet.HarfBuzz` on NuGet,
  `github.com/edragoev1/pdfjet/harfbuzz/v9`); `HBShape` runs HarfBuzz's
  `hb-shape` anywhere, when asked for.
- **Noto Sans for these 13 scripts,** Regular and Bold, in the world fonts.
- **Thai, Lao, Khmer and Burmese lines break between words,** by ICU's
  dictionaries, as Chrome breaks them: the Thai UDHR's lines are Chrome's,
  line for line.
- **Arabic and Hebrew paragraphs right to left by themselves** in a
  TextBlock.
- **Large PNGs in a fraction of the memory** in Go, Java and C#: 22 MB in
  place of 1.3 GB for an 8000 by 8000 PNG with alpha, in Go.
- **Swift on 32-bit `Int`** (watchOS, wasm32), and the Swift package from
  pdfjet-swift, a fraction of the 1 GB clone SwiftPM made.

### Behavior changes since 9.1.9

Each is described in detail below.

- Hindi and the other scripts above, in a TextBlock, a TextLine, a TextFrame
  or a TextColumn, are shaped and drawn as outlines, where they were drawn as
  text, their letters wrong. In .NET and Go without PDFjet's HarfBuzz add-on
  or a shaper set, and in Swift on Linux without a shaper set, the document
  fails saying what to add.
- A TextBlock paragraph whose first letter is Arabic or Hebrew is right to
  left, aligned to the right, unless `setRightToLeft` was called: a block
  of `"Hello\nمرحبا"` draws its second line from the right.
- Thai text without zero width spaces breaks between its words, not only
  at its spaces.
- An SVG's text in Markdown is in the document's fonts, in the style it
  asks for, not in the fonts PDFjet carries.
- `drawGlyphs` in an untagged document marks its glyphs with their text as
  actual text, as it did in a tagged one only.
- `Stamp.drawPath` in Java and .NET writes its path's operators and line
  breaks, as Go and Swift always did.

### In detail

- **New: `TextBlock` and `TextLine` draw every script.** A paragraph of a
  TextBlock in Hindi, Bengali, Gurmukhi, Gujarati, Odia, Tamil, Telugu,
  Kannada, Malayalam, Sinhala, Khmer, Lao or Burmese, scripts whose letters
  change shape and place, is wrapped and shaped by a text engine and drawn as
  outlines within the block's layout, each line tagged with its text in its
  language for screen readers (PDF/UA); the other paragraphs, English, Thai,
  Arabic or Hebrew, are drawn as text, as before. A block can mix them, and in
  a `Table` cell it is as any TextBlock. A TextLine of these scripts is shaped
  as one line, and turned with `setTextRotation` as its text would be.
  `TextFrame` and `TextColumn` measure their words as they draw them, shaped,
  each word shaped once however often it is measured; the spaces between them
  are the font's. A paragraph is shaped once, and again only in another font,
  fallback font, size or language. Give the block its font, and a fallback
  font for the other characters (English words in Hindi), and its language; a
  fallback font the text engine cannot read, as a core font, is left out of
  the shaping. The text engine is a `Shaper`, given a `ShapingRequest` (the
  text, its language, the font files, the size, the width) and giving back
  `ShapedLine`s (each glyph's font index, number and place, and the line's
  width): Java's java.awt.font on servers and desktops, and Android's own on
  Android 12 and later, both in the one jar; Core Text in Swift on Apple
  platforms; PDFjet's HarfBuzz add-ons in .NET and Go (below); `HBShape`
  anywhere, when set (below); or a shaper of the program's own, with
  `setShaper`, or for every block and line with `SetDefaultShaper` (.NET,
  Swift: on TextBlock; Go: the package function). The fonts are loaded by
  path, as the fonts PDFjet carries are, or from their bytes, with the new
  `Font(pdf, byte[])` (Go `NewFontFromBytes`), as the engine reads the same
  file. The glyphs are outlines, each line marked with its text as actual
  text, in untagged documents too; viewers differ in how they select and
  search it, and `PDF.attachText` attaches the text whole for anyone who needs
  it. Example_52 draws the whole Universal Declaration of Human Rights, in
  Hindi and then in Khmer, a TextBlock a paragraph, and attaches its text; on
  Android 12 and 15 (emulators) a full page of Hindi or Khmer is about 70 KB
  and passes PDF/UA. For the customers of the 9.2.0 builds: their
  `ComplexText` is gone; `new ComplexText(hindi, text)` is `new
  TextBlock(hindi, text)`, and a TextBlock does not flow from page to page:
  draw one a paragraph, measured first with `drawOn(null)`.
- **A line wider than its TextBlock starts at its left side** when aligned
  to the right or the center, and overflows to the right, as with LEFT: a
  word a shaper cannot break, wider than the block, was drawn left of it,
  outside the block (found by fuzzing, FuzzTextBlockLayout).
- **A TextBlock paragraph whose first letter is Arabic or Hebrew is right
  to left by itself,** aligned to the right, where it was drawn left to
  right unless `setRightToLeft(true)` was called; `setRightToLeft`, true or
  false, still sets the whole block.
- **Java's shaping, java.awt.font, kerned and without invisible glyphs,
  as HarfBuzz shapes:** compared on the UDHR of Hindi, Bengali,
  Tamil, Burmese, Khmer, Lao and Sinhala in Noto Sans (585 paragraphs),
  java.awt.font gave HarfBuzz's glyphs (hb-shape 15.2.0 and go-text agree
  to the last place) but placed Lao and Burmese up to 3.3 points apart at
  10 points: it leaves a font's kerning out unless asked. And it gives a
  zero width non-joiner the invisible glyph 0xFFFF, not a glyph of the
  font, which failed the PDF ("The font has no glyph number 65535") in 46
  of the 95 paragraphs of Bengali. The fonts are kerned, and the invisible
  glyphs left out, as they draw nothing; the seven
  languages now within 0.003 points of HarfBuzz. A test: Bengali with a
  zero width non-joiner drawn.
- **New: PDFjet's HarfBuzz for .NET and Go, nothing to install,** on
  Windows, Linux (Alpine too) and macOS, x64 and arm64 (AWS Graviton): in
  .NET the NuGet package `PDFjet.HarfBuzz`, HarfBuzz through HarfBuzzSharp,
  added next to `PDFjet` and found by its name, no code; in Go the module
  `github.com/edragoev1/pdfjet/harfbuzz/v9`, go-text/typesetting (HarfBuzz
  in pure Go), one line: `import _ "github.com/edragoev1/pdfjet/harfbuzz/v9"`.
  Add-ons of their own, so that PDFjet itself keeps no dependency; released
  with PDFjet, of the same version. They shape as `HBShape` does, the same
  runs and line breaks, and give the same lines as `hb-shape`, glyph for
  glyph, on the Universal Declaration of Human Rights in Hindi, Khmer, Lao
  and Burmese (tests in both ports). New API for it: in Go `HarfBuzz`,
  `HarfBuzzGlyph`, `NewHarfBuzzShaper` and `SetDefaultShaper`; in .NET
  `IHarfBuzz`, `HarfBuzzGlyph`, `HarfBuzzShaper` and
  `TextBlock.SetDefaultShaper`. Example_52 uses them.
  In Go, a panic of go-text is an error: v0.3.5, its latest, panics on
  a virama and vowel signs after an emoji ("😀्िि"), where HarfBuzz draws
  a dotted circle; the document fails saying so, and the program goes on
  (found by fuzzing, FuzzHarfBuzzTextBlock).
- **A TextBlock or TextLine given no shaper, in .NET and Go,** which have
  no text engine of their own: the shaper of `SetDefaultShaper`, else PDFjet's
  HarfBuzz where the program has it; `HBShape`, HarfBuzz's program
  `hb-shape`, only when given with `SetShaper`, so that a program shapes the
  same wherever it runs, whatever is installed there. Without either,
  the document fails saying what to add; in Swift on Linux it says to give
  `.setShaper(HBShape())` or `TextBlock.setDefaultShaper(HBShape())`.
  Java (java.awt.font) and Swift on Apple's platforms (Core Text) keep their
  engine.
- **New: `HBShape`, a shaper that runs HarfBuzz's `hb-shape`** (the four
  ports; in Swift on macOS and Linux): Hindi, Khmer and the other scripts
  TextBlock shapes, shaped by HarfBuzz, the text engine of Chrome and Android,
  on any server, with nothing linked into the program: `hb-shape` is installed
  on the server (HarfBuzz 15 or newer: `apt install libharfbuzz-bin`, `brew
  install harfbuzz`, or HarfBuzz's Windows zip). `new HBShape(path)` (Go:
  `HBShape.Program`) runs an `hb-shape` that is not on the PATH, as the
  Windows zip's, and `getVersion()` (Go: `Version()`) gives its version. It
  talks with `hb-shape` through files, not pipes, the same on every system;
  each run of one font is shaped in that font, a mark in the font of its
  character; lines break at spaces and, in Lao, Khmer, Burmese and Thai,
  between words, by ICU's dictionaries. HarfBuzz 8.3.0 and 15.0.0 shape the
  UDHR of 15 of these languages identically (147,777 glyphs). Tests, skipped
  where `hb-shape` is not installed: its glyphs hb-shape's own; the Khmer UDHR
  broken only between words; Hindi with an English word, and Khmer, drawn.
  After an ultra review (22 November 2026): `hb-shape` shapes left to right,
  as TextBlock draws, not guessed, so that an Arabic or Hebrew run of a
  fallback font breaks no line; it is given only a language of a BCP 47 tag's
  letters, digits and hyphens, and, in .NET, each argument escaped as the
  command line reads it back; its temporary files are in a folder of the
  user's alone, in .NET and Swift as in Go and Java; and a Thai line with half
  of an emoji is drawn, in .NET, where it failed the document. PDFjet's
  HarfBuzz keeps the fonts of the last documents only, and shapes left to
  right too. TextBlock runs Thai's dictionary only on a line it breaks.
- **Thai lines break between words, by ICU's dictionary** (the four
  ports): `TextBlock` puts a zero width space at each end
  of a word in Thai text that has none, where ICU's Thai dictionary finds
  it, and breaks there. Behavior change: such text was broken only at its
  spaces, a phrase too long for a line inside a word, at any character:
  in the Thai UDHR, 300 points wide in IBM Plex Sans Thai 12, 23 of 165
  breaks were inside a word; now its 225 lines are Chrome's, line for line.
  Text with zero width spaces of its own is left as it is (Example_04).
  The engine is a port of ICU's dictionary break engines (dictbe.cpp) for
  Thai, Lao, Khmer and Burmese, and the dictionaries are ICU's, carried
  with the world fonts (resources/fonts/world/ICUDictionaries, 4.3 MB, the
  Unicode License): a program without the world fonts draws no Thai and
  carries none of them. Tested against ICU 78.3: every run of the four
  scripts in their UDHR broken into ICU's words (2,381 runs, 7,144 word
  ends). The UDHR of Thai, Lao and Burmese added to resources/data/udhr.
  And in Java, java.awt.font's lines of Lao, Khmer and Burmese break
  between their words: the JDK's line breaker breaks them nowhere
  but at spaces (Thai it breaks by a dictionary of its own), so a phrase
  wider than a line was broken inside a word; java.awt.font's
  LineBreakMeasurer is now given the JDK's breaks and ICU's word ends.
  Behavior change for those scripts in Java; tested on the Khmer UDHR, no
  break inside a word.
  A word end is never placed before a mark, which stays with the letter
  before it, as ICU's rules have it: a mark after a sign that takes none,
  as ฯ then ุ, ended a word before it (found by fuzzing,
  FuzzDictionaryWordEnds).
- **The Swift package from pdfjet-swift**: Swift apps take PDFjet from
  `https://github.com/edragoev1/pdfjet-swift`, the same library as a
  download a fraction of the size, where SwiftPM cloned the 1 GB pdfjet
  repository.
- **Swift builds where `Int` is 32 bits**: wasm32 and watchOS
  (`arm64_32`), where the Swift Package Index's builds of 9.1.9 failed on
  `Page.swift` ("integer literal '4294967295' overflows when stored into
  'Int'"). The order of combining marks and the kerning pairs read from
  GPOS now sort on `Int64` keys; on a 32-bit `Int` their shifts of 32 and
  40 bits also lost the mark order and the second glyph of each pair.
  The library and the 85 examples compile for 32-bit armv7.
- **The text of an SVG in Markdown is in the document's fonts**, in the
  four ports: an image `![…](diagram.svg)` draws its text in the
  Markdown's fonts in the style the SVG asks for: regular, bold for a
  weight of 600 or more, italic, bold italic, and the code font for a
  monospace family. Behavior change: such text was in the fonts PDFjet
  carries, IBM Plex Sans, IBM Plex Serif or Cascadia Mono by its family,
  whatever the document's fonts; and a program built without them (Go's
  `pdfjet_nofonts`) failed with "Reading the font …", as pdfjet.com's
  Markdown to PDF did for any pasted SVG with text. A serif family is in
  the regular font, as Markdown has no serif one. Tests in the four ports.
- **Fixed: `Stamp.drawPath` in Java and .NET.** Stamp had no way to
  append a single character, so Java and C# turned each character into a
  number: a curve's `c` was written as `99`, and the line break after each
  operator as `10`, so a stamp's path ended `S10` and a viewer could not
  read it. Since Stamp was added; Go and Swift were right. Behavior change:
  the path is now drawn. Tests in Java and C# (found by the cleanup scan of
  23 November 2026).
- **A PNG read a row at a time, in Go, Java and C#**: its image data
  inflated as a stream, each row's filter undone with the row before it,
  and its samples and its alpha compressed as they come, never the whole
  image in memory. An 8000 by 8000 PNG with alpha takes 22 MB and 1.3 s in
  Go, not 1.3 GB and 2.0 s; 62 MB and 2.1 s in Java, not 2.1 GB and 3.5 s;
  108 MB and 2.0 s in C#, not 1.3 GB and 2.6 s, the most of it the runtime's
  own. The PDF is the same, byte for byte, and a broken PNG fails in the
  same words. Swift unchanged.
  Its buffers grow with the data as it inflates, not with the width the
  header claims: an 88-byte PNG claiming a row of 808 million pixels took
  1.2 GB in Go before it failed as data shorter than the image, and now
  takes less than 1 MB (found by fuzzing, FuzzPNGImage). Tests in Go, Java
  and C#. A palette PNG with transparency is inflated once, its alpha read
  as its rows are checked, where it was inflated twice; in Java and C#,
  image data cut short is checked as a stream for its error, as in Go,
  where it was inflated whole into memory first (code review, 23 November
  2026).
- **Smaller glyphs from `drawGlyphs`**, in the four ports. Each glyph's
  outline is written in whole units of the font, where the control points of
  a TrueType quadratic curve drawn as a cubic one had two decimals; they move
  by at most half a unit, 0.05% of the em, unseen at any size (Example_52 at
  600 dpi: no pixel changes from ink to paper or back). The glyph's form
  XObject leaves out the empty `/Resources <<>>` and the optional
  `/Type /XObject`. Example_52 is 11% smaller (Java 202,080 bytes to 180,464),
  and still passes PDF/UA. Nothing else changes: the other examples are the
  same, but for the version and Example_37's Data Matrix text.
- **Noto Sans for the scripts TextBlock shapes, in the world fonts**:
  Noto Sans Devanagari 2.007 (Hindi, Marathi, Nepali, Sanskrit), Bengali
  3.011, Gurmukhi 2.004, Gujarati 2.106, Oriya 2.007, Tamil 2.004, Telugu
  2.005, Kannada 2.006, Malayalam 2.104, Sinhala 3.000, Khmer 2.004, Lao
  2.003 and Myanmar 2.107, Regular and Bold, the unhinted .otf files of
  Noto's releases, unmodified, each with its license (SIL Open Font License
  1.1): HarfBuzz, the engine of Chrome and Android, is tested with them. A
  class or package of constants for each family in the four ports
  (`NotoSansDevanagari.Regular` and the others), in the world packages
  (resources/fonts/world, Maven's pdfjet-fonts-world, NuGet's
  PDFjet.Fonts.World, Go's world package, Swift's PDFjetFontsWorld): 97
  fonts carried, where 9.1.9 carried 71, the world fonts about 54 MB.
  PDFjet does not shape these scripts itself: the fonts are for TextBlock,
  TextLine and `drawGlyphs`, the platform's text engine shaping the text
  with the same file. Thai, Arabic and Hebrew, which PDFjet lays out
  itself, stay in IBM Plex. Example_52
  draws its Hindi in Noto Sans Devanagari and its Khmer in Noto Sans Khmer,
  the fonts PDFjet carries (272 KB in Java, 6 pages); the `drawGlyphs` tests
  keep Noto Sans Devanagari's .ttf, for the TrueType outlines.

## v9.1.9 — 2026-11-17

The release notes, the most important first; every change in detail follows,
under "In detail". In the four ports, Java, C#, Go and Swift, unless said.

### Highlights

- **BigTable, for tables of any length:** `setWrapText(true)` wraps long
  fields within their columns, each row as tall as its tallest field, the
  memory still flat (Example_51); `setFallbackFonts` draws the characters
  the table's fonts lack, such as Chinese in a Latin table;
  `setBorderWidth`. And a `BigTable` now takes the look of a `Table`, so
  that either can take the place of the other: `setColumnWidths` in points,
  `setTopLine(false)`, and corners closed as a `Table` closes them.
- **Smaller PDFs.** An .otf is embedded as a subset of the glyphs drawn
  alone, without subroutines: a page of code in Cascadia Mono is 16.9 KB in
  place of 208.8 KB. A .ttf subset has the glyphs drawn alone, numbered
  again, which a CIDToGIDMap maps the PDF's glyph numbers to: a notice in
  eight languages in Noto Sans is 42% smaller, in IBM Plex Sans 8%. A
  `Table` writes its borders as continuous lines, and a `BigTable` no text
  for an empty field: a long table is 4 to 5% smaller. Links to one address
  share one action.
- **Every font PDFjet carries is an .otf:** IBM Plex Sans and Serif,
  Cascadia Mono, and IBM Plex Sans Arabic, Hebrew and Thai. A document
  embeds about a fifth less of them; a Go program is 2.2 MB smaller, and
  the NuGet `PDFjet.dll` 8.0 MB in place of 10.2 MB.
- **33 new examples, Example_53 to Example_85:** whole business documents
  and printable forms, from an invoice and a statement of account to a
  sheet of shipping labels, each PDF/UA, the amounts exact.
- **Guides for AI coding assistants,** `llms-java.txt`, `llms-dotnet.txt`,
  `llms-go.txt` and `llms-swift.txt`, their samples built and checked in
  every port; the Java and .NET guides are in their packages too.
- **New:** `Page.drawGlyphs` draws glyphs shaped by another text engine as
  outlines, and `PDF.attachText` attaches a document's text (Example_52);
  `TextFrame.setLineSpacing`; `QRCode.fits`; `Table.setJoinedBorders`.
- **Faster:** `TextBlock` wraps a paragraph 13% to 24% faster.

### Behavior changes since 9.1.7

Each is described in detail below, with how to keep what 9.1.7 did where
there is a way.

- Every line PDFjet draws is 0.5 points wide unless set, where it was 0, the
  thinnest line of the device. For the old hairline, set 0:
  `cell.setBorderWidth(0f)`, `line.setStrokeWidth(0f)`,
  `page.setDefaultPenWidth(0f)`; `Arc` and `Ellipse` too
  (`setStrokeWidth(0f)`).
- A PNG whose interlace method is not 0 or 1, or that has an unknown critical
  chunk (such as Apple's `CgBI`), is refused; it was embedded as garbage.
- The XML reader, of SVG images and invoices, refuses a processing
  instruction with no target (`<?>`, `<? ?>`), and `<!-->` no longer ends a
  comment.
- Reading a PDF refuses one that numbers an object so far above the objects
  it has that its empty numbers would pass the reader's budget (a 2 MB file
  numbered 2,000,000, say); such files took hundreds of bytes of memory a
  byte.
- An image copied from an existing PDF into a PDF/A document is refused when
  its filter is LZWDecode, Crypt or not standard, which PDF/A forbids; and
  any copied image whose /Width, /Height, /BitsPerComponent, /ImageMask,
  /SMaskInData or /Filter is not a valid value is refused, where it was
  written as read.
- SVG text: each of x, y, dx and dy comes from the closest text or tspan
  that sets it, as browsers do; a tspan's dx replaced the text's instead of
  adding to it.
- Barcodes and PDF417 draw their bars with butt caps whatever the page's
  line cap, and charts draw their text upright whatever the page's text
  rotation; neither changes the page's settings any more.
- The fonts PDFjet carries are .otf files, and the path to the .ttf of one
  no longer loads: the error names the .otf. Use the constants, such as
  `IBMPlexSans.Regular`, which name the .otf.
- A `Table` that goes on to the next page draws a line under its last row on
  each page, where the grid was left open.
- A `Table` writes the borders of its cells as continuous lines: the same
  look, other bytes. `setJoinedBorders(false)` writes each cell's own, as
  9.1.7 did, byte for byte.
- A `BigTable` closes the corners of its lines, by half the width of the
  pen; it writes no text for an empty field, and strokes the lines of a
  page as one path, the look otherwise the same.
- A subset of a .ttf has the glyphs drawn alone, numbered again, and its
  CIDFont a `CIDToGIDMap` stream in place of `/Identity`; the content
  streams, the widths and the ToUnicode map are as before.
- The links to one address share one action: `/A n 0 R` in place of the
  action in each link.
- In `Markdown`, a heading stays with the table under it, over a short
  paragraph too.
- In `TextFrame`, a word wider than the frame takes no empty piece after it,
  and a centered or right-aligned row wider than the frame starts at its
  left edge.
- In a tagged document, a `Stamp` with no description drawn inside real
  content is part of that content, not an artifact, so the document passes
  PDF/UA.

### In detail

Behavior change, in the four ports: **every line PDFjet draws is 0.5 points
wide unless set.** `Cell`, `Table`, `BigTable`, `Rect`, `Line`, `Path` and
the page's default pen (`Page.setDefaultPenWidth`) drew a width of 0, as
`TextBlock` and `TextFrame` already did not. In PDF a width of 0 is the
thinnest line the device makes: a whole pixel on a screen at any zoom,
heavier than 0.5 points when zoomed out, and faint or gone in print, and
ISO 32000 (8.4.3.2) advises against it. Tables and boxes look and print a
little lighter and more even. A program that wants the old hairline sets 0:
`cell.setBorderWidth(0f)`, `line.setStrokeWidth(0f)`,
`page.setDefaultPenWidth(0f)` (Go `SetBorderWidth(0)`, and so on). For
example, a `Cell` drawn with no width set wrote `0 w` before its borders; it
now writes `0.5 w`.

Behavior change, in the four ports, in the bytes and not the look: **a
`Table` writes the borders of its cells as continuous lines.** Each cell
stroked its own sides, one short line for each, so a table of 10 columns
wrote 10 lines for every rule across it. The borders that touch, on the
same row or column and of the same color and width, are now one line, from
the left edge of the table to the right and from its top to its bottom.
Nothing else changes: each cell keeps its own borders, which sides, what
color and how wide (`Cell.setBorder`, `setBorderColor`, `setBorderWidth`),
and a cell of another pen draws its own lines with it; a background, an
image, a text block or a point drawn over a line is drawn over it still;
and a table on a page with a dash pattern draws each cell's borders as
before. Poppler draws the pages of the 85 examples and of tables of random
borders, colors, widths and backgrounds pixel for pixel as before; MuPDF,
anti-aliasing, draws them the same but for the dot where two lines that met
were stroked twice and darker. A table of many rows is 4 to 5% smaller
(Examples 21, 23 and 83), a business document about 1%. For example, the
line under a two-column row was written `49.75 724.13 m 110 724.13 l` and
`109.75 724.13 m 170 724.13 l`; it is now `49.75 724.13 m 170 724.13 l`. A
program that wants each cell's own lines, as before, byte for byte, calls
`table.setJoinedBorders(false)` (C# and Go `SetJoinedBorders(false)`).

Changed, in the four ports, in the bytes and not the look: **a subset of a
TrueType font (.ttf) has the glyphs drawn alone, numbered again.** A subset
kept every glyph number of the font, the outlines of the glyphs not drawn
emptied, and its loca and hmtx tables an entry for each: 4,503 of them for
Noto Sans, 1,019 for IBM Plex Sans, whatever the page drew. It now has the
glyphs kept alone, numbered from 0 in the order of their numbers in the
font, a composite glyph's parts named by their new numbers, and the maxp,
hhea, loca and hmtx tables made for them; the CIDFont maps the PDF's glyph
numbers, its CIDs, to them with a `CIDToGIDMap` stream (ISO 32000-1,
9.7.4.2) in place of `/Identity`. The content streams, the widths, the
ToUnicode map and the CIDSet of a PDF/A-1 document are of the glyph numbers
of the font, as before; the CIDSet ends at the last glyph kept. A notice in
eight languages, Greek and Cyrillic among them, is 42% smaller in Noto Sans
(36.9 to 21.5 KB), whose letters of those scripts have numbers in the
thousands, and 8% in IBM Plex Sans (28.6 to 26.2 KB). A page whose glyphs
all have low numbers is a few dozen bytes larger, the map's own object: an
invoice in IBM Plex Sans, 40 bytes of 22 KB. Poppler and MuPDF draw the
pages as before, pixel for pixel, and veraPDF passes PDF/A-1b, 2b, 3b and
PDF/UA-1 documents of them; a .otf subset is as before. For example, the
CIDFont of a .ttf subset wrote `/CIDToGIDMap /Identity`; it now writes
`/CIDToGIDMap 9 0 R`.

Changed, in the four ports, in the bytes and not the look: **a `BigTable`
writes no text for an empty field, and strokes the lines of a page as one
path.** An empty field wrote a text object that showed nothing, and each
row stroked its own line, with the pen set and set back around it; the
lines of a page, those above the rows, the vertical lines and the line
under the last row, are now one path, stroked when the page is done. In a
PDF/UA document an empty field is still a cell of the table, with nothing
in it. Poppler draws the pages as before, pixel for pixel; MuPDF,
anti-aliasing, draws the pixels where two lines cross a shade lighter,
painted once rather than twice.

Added, in the four ports: **`BigTable.setColumnWidths` and
`BigTable.setTopLine`, so that a `BigTable` takes the look of a `Table`,
and either can take the place of the other.** `setColumnWidths(...)` gives
the columns their widths in points, as a `Table`'s cells have them, and the
table is as wide as their sum; `setColumnWidthsInPercent` filled the width
of the page, so a narrower table could not be made. `setTopLine(false)`
leaves out the line above the header, for a table of rules under its rows
alone. With `setBorderColor(Color.black)`, `setShadingColor(Color.transparent)`,
`setPadding(2f)`, `setVerticalPadding(2f)` and `setFooter(null, null)`, a
`BigTable` draws a `Table`'s defaults as Poppler shows them pixel for pixel,
but the line under the header, which a `Table` strokes twice; the guides for
AI coding assistants, llms-*.txt, say how. BigTable's own defaults are as
before.

Behavior change, in the four ports: **a `BigTable` closes the corners of its
lines, as a `Table` does.** Each horizontal line starts half the width of
the pen left of the table, and each vertical line runs half of it past the
top and the bottom of the table, where the lines met with a notch of half
the pen's width. For example, the top line of a table at x = 10, 0.5 points
wide, was written from `10`; it is now written from `9.75`.

Changed, in the four ports: **a font of CFF outlines (.otf) is embedded as
a much smaller subset.** The subset was the whole font with an `endchar` in
place of every glyph not drawn and a `return` in place of every subroutine
not called, whose INDEX offsets, one for each glyph of the font, deflate
hardly shrinks: 48.6 KB for a line of Korean in IBM Plex Sans KR, more than
its TrueType edition. It is now a CIDFont of the glyphs drawn alone, its
charset giving each its number in the font as its CID (ISO 32000-2,
9.7.4.2), so the content streams, the widths and the ToUnicode map are as
before; a name-keyed font is written as a CIDFont of Adobe-Identity-0; the
subroutines not called are empty, the Font DICTs and the strings not used
left out, and every INDEX has its least offset size. A line of Korean
embeds 2.9 KB (its .ttf 7.4 KB); a page of IBM Plex Sans
in Latin, Cyrillic or Greek is about a fifth smaller from its .otf than from
its .ttf, and written faster. The four ports write the same bytes, checked on
the subsets of 123 to 138 fonts with seven sets of glyphs each, and on
thousands of damaged fonts, which each port refuses alike; MuPDF, PDFium,
Poppler and pdf.js draw the glyphs as before, and veraPDF passes.

Changed, in the four ports: **a CFF
subset has no subroutines, and is smaller.** Each glyph kept is written with
the subroutines it calls in place of its calls (Technical Note #5177), and
the subset has no Global Subrs and no Subrs. A PDF/A-3a page of IBM Plex
Sans or Serif in Latin, Cyrillic or Greek is 1 to 4% smaller; 100, 500 and
2000 characters of Korean in IBM Plex Sans KR are 26, 37 and 17% smaller,
of Traditional Chinese in IBM Plex Sans TC 56, 27 and 21%, and a form of
Latin with a line of each 10%. Written as fast for a page of Latin, 10 to
20% faster up to 500 characters of Korean or Chinese, and about 6% slower
for 2000, where the larger charstrings take longer to compress. A glyph
that computes a number, by an arithmetic operator, keeps the subroutines it
calls, as before; a font kept whole keeps its own.

Changed, in the four ports: **an .otf of a FontMatrix of its own is
subset too, and every name-keyed font's subset writes its matrices.** A
name-keyed font whose Top DICT has a FontMatrix, as Microsoft's Cascadia
Mono .otf of 2,048 units to the em, was embedded whole. Every name-keyed
font is now written as a CIDFont whose one Font DICT has `[1 0 0 1 0 0]` and
whose Top DICT has the font's FontMatrix, its own or `[0.001 0 0 0.001 0
0]`, written, the two concatenated the font's (PostScript Language
Reference, 5.11.3): a reader can neither take the default twice nor the
Font DICT's matrix for the whole one. A PDF/A-3a page of code in Cascadia
Mono Regular is 16.9 KB in place of 208.8 KB, and 23.3 KB from its .ttf;
MuPDF, PDFium, Poppler and pdf.js draw it as from the whole font.

Behavior change, in the four ports: **IBM Plex Sans and Serif are carried
as .otf, not .ttf.** Their constants, `IBMPlexSans.Regular` and the other
27, are paths to IBM's .otf files, such as
`fonts/IBMPlexSans/IBMPlexSans-Regular.otf`, which `resources/fonts`, the jar
of Maven Central, the NuGet package, the Go module and the Swift product
carry in place of the .ttf; Cascadia Mono and IBM Plex Sans Arabic, Hebrew
and Thai too, below. With the compact CFF subset above, a document
embeds about a fifth less of them, and usually writes it faster: Example_01
is 20,001 bytes in place of 24,394, Example_14 32,145 in place of 40,468,
and the 37 examples under 200 KB that draw in them are 16% smaller in all,
1,539,354 bytes in place of 1,825,697. The fonts
PDFjet carries for the European languages are 9.2 MB in place of 11.1 MB: a
Go program is 1.9 MB smaller (Example_01, 15.7 to 13.8 MB), and the
`PDFjet.dll` of NuGet 10.2 MB in place of 12.1 MB. The .otf and .ttf of IBM's
release have the same advance widths, the same kerning in Latin, Greek and
Cyrillic and the same line metrics, so the text is laid out as before, to
the point; the glyphs are the same designs, in cubic outlines, but their
numbers are not those of the .ttf, so the content streams change, and the
text a reader copies and the pages it draws do not. The font descriptor has
IBM's italic angle, -11.31 for Plex Sans and -14.04 for Plex Serif, which
the .ttf rounded to -11 and -14. To keep the TrueType edition, use a .ttf of
one's own by its path, such as IBM's, from github.com/IBM/plex. Example_07
shows a .ttf font in IBM Plex Sans, IBM's .ttf, which the examples have in
`examples/fonts`, beside the .otf PDFjet carries: the same design, from both
files.

Behavior change, in the four ports: **Cascadia Mono is carried as .otf, not
.ttf.** Its constants, `CascadiaMono.Regular` and the other nine, are paths
to Microsoft's .otf files, of release 2407.24, the release of the .ttf it
carried, such as `fonts/CascadiaMono/CascadiaMono-Regular.otf`, which
`resources/fonts`, the jar of Maven Central, the NuGet package, the Go
module and the Swift product carry, unmodified, in place of the .ttf. The
ten faces are 2.9 MB in place of 5.1 MB, 43% smaller, so the fonts PDFjet
carries for the European languages are 7.0 MB in place of 9.2 MB: a Go
program is 2.2 MB smaller (Example_01, 13.8 to 11.6 MB), and the
`PDFjet.dll` of NuGet 8.0 MB in place of 10.2 MB. The .otf and the .ttf have
the same 2,048 units to the em, advance widths, line metrics, italic angle
and characters, and the same glyph numbers, and neither kerns, so the text
is laid out as before and the content streams are the same; the .otf has a
FontMatrix of its own, which the CFF subset above carries. A document embeds
less of it: a PDF/A-3a page of code in Cascadia Mono Regular is 17,531
bytes in place of 24,484, Example_18 41,963 in place of 47,856, and
Example_19 59,005 in place of 65,751, and the pages render the same but for
anti-aliasing. The SVG text of a monospace family is drawn in the .otf.
Microsoft's .ttf is at github.com/microsoft/cascadia-code, to use by its
path. The tests of TrueType outlines that read Cascadia Mono, a font of 2,048
units to the em and the long offsets of `loca`, read Microsoft's .ttf of
Regular in `tests/fonts`.

Behavior change, in the four ports: **IBM Plex Sans Arabic, Hebrew and Thai
are carried as .otf, not .ttf, so every font PDFjet carries is an .otf.**
Their constants, `IBMPlexSansArabic.Regular` and the other 20, are paths to
IBM's .otf files, of the release of the .ttf it carried, such as
`fonts/IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf`, which
`resources/fonts/world`, the jar `com.pdfjet:pdfjet-fonts-world`, the NuGet
package `PDFjet.Fonts.World`, the Go package `world` and the Swift product
`PDFjetFontsWorld` carry, unmodified, in place of the .ttf. The 21 faces are
2.2 MB in place of 3.2 MB, so a Go program that imports `world` is 1.1 MB
smaller (Example_04, 65.3 to 64.2 MB); compressed, as in the jar and the
NuGet package, they are 0.1 MB smaller. Checked with fontTools on each of
the 21 pairs: the same units per em, line metrics of `hhea` and `OS/2`,
italic angle, advance widths and character map, and the same `GPOS`, `GSUB`
and `GDEF` tables, glyph for glyph by name, so the kerning, the marks of
Arabic and Hebrew and the tone marks of Thai go where they went; the .otf
leave out the two glyphs of U+0000 and U+000D the .ttf have. The glyph
numbers are not those of the .ttf, so the content streams change: in
Example_04, and in a page of every face in Arabic with its marks, Hebrew
with its points and Thai, the content streams are the same but for the
glyph numbers, which are the same glyphs, the text pdftotext copies is the
same, and MuPDF draws the pages the same but for anti-aliasing. A document
embeds less of them: Example_04 is 37,327 bytes in place of 49,981.
The tests of TrueType outlines that read IBM Plex Sans Thai, the short
offsets of `loca` and a format 4 map with a glyph ID array among them, read
IBM's .ttf of IBM Plex Sans in `tests/fonts`, which has them too.

Behavior change, in the four ports: **a path to the .ttf of a font PDFjet
carries as .otf does not load: the error names the .otf.** A path loads the
file it names, and PDFjet never reads one font file in place of another, so
that the font a document embeds is the one its code names. For example,
`new Font(pdf, "fonts/IBMPlexSans/IBMPlexSans-Regular.ttf")`, with no such
file, read IBM Plex Sans's .ttf in 9.1.7; it now throws (in Go,
`NewFontFromFile` panics and `ReadFontFromFile` returns the error, which is
`fs.ErrNotExist`): "No bundled font
fonts/IBMPlexSans/IBMPlexSans-Regular.ttf; PDFjet carries it as
fonts/IBMPlexSans/IBMPlexSans-Regular.otf (or use the constant
IBMPlexSans.Regular)." Write `IBMPlexSans.Regular` or the .otf path. The
same for the .ttf of every face of IBM Plex Sans and Serif, Cascadia Mono
and IBM Plex Sans Arabic, Hebrew and Thai; a Java or C# program compiled
against 9.1.7, which has the .ttf paths of the constants in it, is compiled
again. A .ttf file at that path, or of that name in `resources/fonts`, is
read, as any file is: PDFjet works with any TrueType (.ttf) or OpenType
(.otf) font file by its path, and Example_07 draws in IBM's .ttf of IBM Plex
Sans, from `examples/fonts`, on purpose. Also: a path to a `.ttf.stream`
or `.otf.stream` file (the fonts before 9.0.5) is no longer read as the font
of the same name; it fails as any missing file does. The booklet's snippet
of a font file reads an .otf PDFjet carries, and says that a .ttf is read
the same way.

Added, in the four ports: **BigTable wraps long fields within their
columns.** `BigTable.setWrapText(true)` (Go `SetWrapText`, C#
`SetWrapText`, Swift `setWrapText`): a field too long for its column wraps
at its spaces, a word longer than its column broken, and each row is as tall
as its tallest field, so that no column is cut short and none is lost off
the page. The columns keep their widths when they fit the page; otherwise
the narrow ones keep theirs and the others share the rest equally, or the
widths of `setColumnWidthsInPercent`. A row that does not fit what is left
of a page starts the next one; a row taller than a whole page is cut at the
lines that fit, ending in " ...", its cell in a PDF/UA document keeping the
whole text. "Page i of N" stays right, and the memory stays flat, a row at a
time. Off unless set: a table drawn before is drawn the same, byte for byte.
Example_51: eight columns of the Electric Vehicle data on portrait pages,
wrapped. Also new on `BigTable`: `setFallbackFonts(Font header, Font rows)`,
the fonts that draw the characters the table's fonts do not have, such as
Korean or Chinese in a table set in a Latin font, and `setBorderWidth(float)`
(0.5 unless set, as above).

Added, in the four ports: `QRCode.fits(String text, ErrorCorrectionLevel
level)` (Go `qrcode.Fits`, C# `QRCode.Fits`, Swift `QRCode.fits`), whether a
text fits in a QR code at the level, so that a program can refuse it before
it draws and say why, where the constructor would throw. The limit is in
UTF-8 bytes, not characters: at level M, 2,331 bytes of ASCII, or 2,330 with
the ECI of a text that is not all ASCII, so 776 euro signs fit and 777 do
not.

Fixed, in the four ports: in `Markdown`, a heading stays with the table
under it. Over a short paragraph that does not end in a colon (three lines
at most), the heading kept only the paragraph's first line, and a table that
did not fit under them started the next page, leaving the heading and the
paragraph alone at the bottom of this one; now the three go together. And a
heading right over a table was left apart from it at the one place on a page
where the two fit by less than the space after the heading, which the
measure left out. Behavior change: such a heading starts the next page with
its paragraph and table.

Fixed, in the four ports: a word wider than its `TextFrame`, as one letter
in a narrow column, took a row of its own and the end of its text line went
in an empty row after it: a listener was told of an empty piece, and a
centered paragraph of one such letter reported its text 2.5 points right of
the frame's left. The row now takes the word as it takes a word that fits.
Behavior change: no empty piece after such a word (`"W"` centered in a frame
5 points wide at x 10: `getTextX()` is 10, not 12.5); the rows are where they
were.

Changed, in the four ports: the links to one address share one action. Each
link annotation carried its URI itself, so twenty links to an address of
20,000 characters added about 800 KB; now the first link to an address
writes `<< /S /URI /URI <...> >>` as an object of its own and every link to
it refers to it, `/A 12 0 R`. Each link keeps its own description
(`/Contents`), as PDF/UA asks. Behavior change: a link writes `/A n 0 R`
where it wrote `/A << /S /URI /URI <...> >>`.

Fixed, in the four ports: a centered or right-aligned row of `TextFrame`
wider than the frame, as one character wider than a narrow column, was
shifted out to the left of the frame, over a column beside it. It now
starts at the frame's left edge and runs past its right, as a word
processor has it. Behavior change: such a row is drawn from the frame's
left edge (for "WW" centered in a frame 10 points wide, at 10, not 9.34).

Added, in the four ports, from PDFjet Write, which lays out its pages with
TextFrame:

- `TextFrame.setLineSpacing(float)` (Go `SetLineSpacing`, C#
  `SetLineSpacing`, Swift `setLineSpacing`): the space between the lines of a
  paragraph, as a factor of the font's own, from 0.8 to 3 (NaN taken as 1).
  The gap between paragraphs is `setParagraphGap`'s and stays as it is. The
  default, 1, lays out every frame exactly as before: the same baselines, to
  the bit.
- `TextFrame.setListener(TextFrame.Listener)` (Go `SetListener` with
  `TextFrameListener`, C# the delegate `TextFrame.Listener`, Swift the
  closure `TextFrame.Listener`): told of each line of text as it is drawn, at
  its x and baseline, with the text line of the paragraph it is a piece of
  (none for a list's label), so that a program can draw a preview of exactly
  the lines of the PDF, or tell which text a point on the page is. Not told
  of the lines `drawOn(null)` only measures. With no listener, nothing
  changes.

- `Page.drawGlyphs(Font font, int[] glyphs, float[] positions, String text,
  String language)` (Go `DrawGlyphs`, C# `DrawGlyphs`, Swift `drawGlyphs`):
  draws glyphs that another text engine shaped -- Java's java.awt.font,
  Android's TextShaper, Apple's Core Text, HarfBuzz -- by their numbers in
  the font, at their places (x and baseline y from the top left), as
  outlines: PDFjet reads each glyph's outline from the font file itself, the
  glyf table of a TrueType font (composite glyphs too) or the charstrings of
  a CFF font, and fills it in the page's brush color. Each glyph is drawn
  once, as a form XObject, and placed wherever it is drawn; the font is only
  read, not embedded. In a tagged document the glyphs are part of the
  paragraph they are drawn in, or a paragraph of their own, with the text as
  their actual text and the language given, so screen readers read them and
  PDF/UA passes. The text looks the same in every viewer and in print, but
  it cannot be selected, copied or searched. This is how Hindi, Khmer and
  the other scripts PDFjet does not shape itself are drawn, with no shaping
  engine in PDFjet and no dependency added. Example_52 draws a Letter page
  of the Universal Declaration of Human Rights in Hindi and one in Khmer,
  shaped by java.awt.font (Java), HarfBuzz through HarfBuzzSharp (C#),
  go-text/typesetting (Go) and Core Text (Swift, on a Mac); each shaping
  package is the example's alone. The examples break lines at spaces only:
  Khmer, Thai, Lao and Burmese, written without spaces between words, need
  a line breaker such as ICU's, in the program.

- `PDF.attachText(String name, String text)` (Go `AttachText`, C#
  `AttachText`, Swift `attachText`): attaches the text, in UTF-8, as a file
  the document carries: an associated file of the relationship Source and
  the media type `text/plain; charset=utf-8`, described as "The text of this
  document." A document whose text is drawn as outlines carries its exact
  text this way; Example_52 attaches the text of each page. It is attached
  only when called; PDF/A-1 and PDF/A-2, which carry no such file, refuse it.

No behavior change: none of these does anything until it is called.

Faster, in the four ports: `TextBlock` wraps a paragraph about 13% to 24%
faster (100 pages of paragraphs: Java 21 to 17 ms, C# 27.0 to 20.5 ms, Go
18.5 to 14.9 ms, Swift 41.0 to 35.6 ms). The line is measured as it grows,
a word at a time, rather than whole again for each word, in whole font units
summed exactly, so the lines break where they did. Only a paragraph drawn in
one font of a .ttf or an .otf; the rest is measured as before. No behavior
change: the 57 examples and 2,000 random text blocks write the same PDFs as
before, to the byte, but for their dates and IDs.

Fixed, in the four ports: a `Stamp` with no alternate description and no
actual text, drawn inside the real content of a tagged document (between
`addBDC` and `addEMC`, as a paragraph whose letters are stamps is), is now
part of that content. It was marked as an artifact there, and an artifact
inside tagged content breaks PDF/UA (ISO 14289-1, 7.1-1 and 7.1-2): every
such placement failed veraPDF. Drawn anywhere else, a stamp is marked as
before, and a described stamp is still an element of its own. This lets a
program draw text PDFjet cannot shape (Hindi, Khmer) as outlines, each
letter drawn once as a stamp and placed wherever it appears, in an
accessible PDF: a page of Khmer prose, 726 KB with every letter drawn in
full, is 180 KB, and passes veraPDF.

Behavior change: in a PDF/UA document, `page.addBDC(StructElem.P, "km",
text, text); stamp.drawOn(page); page.addEMC();` wrote `/Artifact BMC` and
`EMC` around the stamp's `Do`; it now writes the `Do` alone, inside the
paragraph. Untagged documents, and stamps drawn outside marked content or
given a description, write exactly what they did.

Fixed, in the four ports: a `Table` that goes on to the next page left the
grid open at the bottom of every page but the last. A cell draws its top
border, and the line under a row is the top border of the row under it,
which is on the next page; only the last row of the table had a line under
it. Now the last row drawn on each page is closed with that line, for the
cells that have lines, as the line under the header is: the same width,
color and place, drawn for that page alone, so the cells keep their borders.
A cell that spans rows past the page break is closed at the bottom of the
page too. A table whose end has no line (one with no lines, or whose first
row has a cell without a top border) gets none, and a table with footer
rows already had one, the top of the footer.

Behavior change: a table drawn over several pages, by `drawOn(pdf, pages,
pageSize)`, `drawOn(pdf, first, pages, pageSize)` or by drawing it again on
a new page while it has rows left, draws a line under its last row on each
page. For example, 200 rows of default cells in two columns at 50, 50 with
`setBottomMargin(50f)` on Letter pages drew 38 horizontal rules on page 1,
over its 38 rows, and now draws 39. A table that fits on one page writes
what it did, to the byte; of the examples, Example_23 changes, on its five
pages that the table goes on from.

Added, in Go only, the constructors that return their error, as
`ReadTableFromFile` does, for a file or a text PDFjet cannot read, which the
constructors of Java, C# and Swift throw: `ReadImage(pdf, reader)` (of
`NewImage`: a file that is not a PNG, JPEG or BMP, or one cut short),
`ReadFontFromFile(pdf, path)` (of `NewFontFromFile`: a path that is not a
file, nor a font PDFjet carries, or a font that cannot be read) and
`qrcode.EncodeQRCode(text, level)` (of `NewQRCode`: a text too long for a
QR code at the level). Each returns the error in the words the constructor
panics with, and adds nothing to the PDF for what it refuses. The
constructors, which return no error, panic as they did.

Added, in the four ports: **33 new examples, Example_53 to Example_85,
whole business documents and printable forms.** The documents developers
ask PDFjet for most, each a complete program to start from, written to be
read by people and by AI coding assistants alike: an invoice, a quote, a
receipt, a statement of account, a delivery note, a purchase order, a price
list, a credit note, a payment reminder, a pro forma invoice, a product
catalog and a proposal; a business letter, a certificate, a timesheet, an
expense report, and the agenda and the minutes of a meeting; forms to print
and fill in by hand, among them a job application, an appointment request,
a consent form, an incident report, an inspection checklist, an order form,
a rental application and a volunteer sign-up sheet; and a sheet of thirty
shipping labels with QR codes. The amounts are exact, never floating point
(Java `BigDecimal`, C# `decimal`, Swift `Decimal`, Go integer cents),
computed from the lines, never typed in, and the tables go on to as many
pages as they need. Every one is PDF/UA, and the invoice, the quote,
the receipt, the statement, the purchase order, the credit note and the pro
forma invoice are PDF/A-3a as well. The four ports write the same PDFs, and
the scripts, the workflows and the packaging build and check 85 examples
(Swift's Example_52, Core Text's, on a Mac only). `examples-java.html`,
`examples-dotnet.html`, the README and the four `llms-*.txt` guides list
them.

Added: **guides for AI coding assistants,** `llms-java.txt`,
`llms-dotnet.txt`, `llms-go.txt` and `llms-swift.txt`, with `llms.txt`
linking them: the install, the rules where code goes wrong, and three
samples, which `check-llms.sh` builds, runs and checks in every port. The
Java guide is in the Java Core zip and the Maven jars, the .NET guide in
the .NET Core zip and the NuGet package PDFjet.

Fixed: **the marks of a letter are placed in linear time.** For each mark,
PDFjet looked for its letter back past all the marks before it, and sorted
the marks of a letter by insertion, so the time grew with the square of the
marks on one letter: "Zalgo" text of 16,000 marks on a letter took 2.3 s in
Go and 4 s in the browser. The letter is now found once for all the marks
beside it, and the marks are sorted stably by their order; each mark goes
where it went, as Go's `TestMarkOffsets` checks against the code it
replaced, and the four ports write the same pages of random Latin, Hebrew,
Arabic and Thai marks. The 16,000 marks take 0.01 s.

Fixed, in the four ports, from the review of 9.1.9 (16 November 2026):

- **A .ttf added to an existing PDF** (`new Font(objects, stream)`) and
  subset drew the wrong glyphs: since its subset is numbered again (above),
  its CIDFont needs the `CIDToGIDMap` a new PDF writes, and it said
  `/Identity`. It now writes the map; a font kept whole keeps `/Identity`.
  9.1.7 is not affected.
- **The outlines `drawGlyphs` reads from a font are bounded.** A TrueType
  composite glyph of many parts, nested 16 deep, took time that grew
  exponentially; the glyphs and points one glyph reads are now bounded, as
  the work of a CFF charstring is. A point past 1,000,000 units or not a
  finite number, a FontMatrix entry past 1,000, and the charstring operators
  `index`, `roll`, `put` and `get` with an operand out of range are a damaged
  glyph, an error, alike in the four ports and on every processor, where Go
  wrote numbers of no meaning into the page and Swift stopped.
- **`drawGlyphs` takes positions between -1,000,000 and 1,000,000 points
  and a font size of more than 0 and at most 10,000 points;** others are an
  error.
- **Drawing on a page of an existing PDF that has no content** wrote a
  content stream that began with `Q`, restoring a graphics state never
  saved; it now begins with `q`.
- Swift: a font whose table directory names a table with a byte past 127,
  such as `0xE8 "ead"`, was read as `head` and stopped Swift; it is a table
  of an unknown name, as in the other ports.

Fixed, from the full review of 9.1.9 (16 November 2026, evening), each with
tests in the four ports:

- **Reading:** a stream whose /Length is an object inside an object stream,
  as pdfTeX and Ghostscript write them, is read whole; it was cut at the
  first "endstream" in its data, or lost a carriage return at its end, when
  read, merged or copied. The empty objects of a file numbered high are
  taken from the reader's budget (above).
- **Fonts:** `drawGlyphs` takes every glyph of the font, also those past its
  horizontal metrics (`hhea` numberOfHMetrics), such as Cascadia Mono's
  U+2427; the document failed. A character the cmap maps but the OS/2
  first or last character index leaves out is drawn with its glyph, not
  .notdef (ﬁ and ﬂ in Liberation Sans Narrow).
- **PNG:** an unknown interlace method or critical chunk is refused (above).
- **SVG:** S and T with several sets of numbers reflect the control point
  for each set, so optimized icons such as Material's circle are round; an
  SVG that reads attributes, styles or transforms again past 20,000,000
  characters through use elements, markers or clip paths is refused, where
  it ran for minutes; a text of a font size a PDF cannot hold is left out,
  where it failed the document; mid markers are not drawn inside elliptical
  arcs, and once where a command follows Z; a duplicated id names the first
  element in document order, as browsers do; a use inside the element it
  refers to is a circular reference, not drawn; Go and Swift stop reading a
  file or stream at the 20 MB limit, and Go converts path data one operation
  at a time, half the memory.
- **TextFrame:** a word joined to a letter wider than the frame goes on the
  next row and is broken there, where it ran past the right edge;
  `setLineSpacing` spaces the empty rows of `<br><br>` too; a listener is
  told only of pieces with text; Java, C# and Swift drew a letter of more
  than about 255 combining marks without the marks past the 256th
  character.
- **Tables:** `BigTable` with `setWrapText` starts the next page with the
  first row when it fits there, where it cut it on the page `setFirstPage`
  set; one long unbroken word (base64, say) is wrapped in time in
  proportion to its length, 100,000 characters in 0.03 s where it took
  9.7 s; `setTableData` with a negative number of header rows is an error,
  where it drew nothing; Go's `Cell.SetRowSpan` past the range of an int32
  is clamped, as `SetColSpan` is.
- **Standards:** `attachText` writes the media type `text/plain` (the
  description says UTF-8), so a PDF/A-3 document with its text attached is
  PDF/A-3; a polygon annotation with an odd number of values leaves the last
  out, where it crashed, and is refused in a PDF/A-1 document, which cannot
  have one; a Figure drawn inside a paragraph drawn word by word
  (CompositeTextLine, TextFrame, TextColumn) is in the structure tree, where
  screen readers never reached it; Swift kept named destinations apart that
  differ only in Unicode normalization.
- **Graphics:** barcodes and charts keep to their own line caps and text
  rotation (above); `Arc.setStartPointToEndOf` with two radii starts the arc
  at the end of a slanted line; a Swift chart of a size past the range of
  Int records its error, where it crashed.

Fixed, from the third review of 9.1.9 (16 November 2026), each with tests in
the four ports:

- **SVG:** path data used again (the d of a path, the points of a polyline)
  counts a quarter of its characters against the limit on attributes read
  again, added in this release, so a detailed symbol or clip path reused a
  thousand times is drawn again; path data padded to fool it is still
  refused. Text x, y, dx and dy as browsers place them (above).
- **Images copied from PDFs:** the PDF/A filter check and the checked values
  (above); /Width, /Height, /BitsPerComponent and /ImageMask in objects of
  their own are read from them, where the object number was written; a
  JPEG 2000 image's /SMaskInData is copied, so it keeps its transparency
  (and PDF/A-1 refuses it, as a soft mask).
- **Reading:** Swift finds a /Filter or /DecodeParms in an object stream for
  a stream whose /Length is in one too, as the other ports.
- **Fonts:** callsubr and callgsubr in a CFF glyph, and Swift's put and get,
  compare their number before making it an integer, so a NaN or a fraction
  below 0 is a damaged glyph on every processor; Java and C# compute GPOS
  MarkToMark anchors in 64 bits, where a large class count wrapped round.
- **PNG:** the four ports check the image data right after the bytes an image
  needs as zlib does, so they accept and refuse the same damaged PNGs; Swift
  reads a stored block cut short after them.
- **BigTable:** with setWrapText, a first row that fits only a new page starts
  the table there, header and all, where the setFirstPage page was left
  with the header alone.
- **Tagged PDF:** a Figure text line that a TextFrame or TextColumn wraps is
  one Figure, its alternative description read once.
- Java and C#: a `PolygonAnnotation` whose vertices were never set is an
  empty polygon, as in Go and Swift, where `complete` threw.
- Go: checking the image data of a PNG refuses a Deflate block whose
  incomplete code has one symbol longer than a bit, as zlib, puff.c and the
  other ports do.

## v9.1.7 — 2026-11-05

The next release, with PDFjet Pro's 9.1.7 (TODO.md).

Behavior changes since 9.1.5, from the reviews before this release:

- An SVG with `<text>` is now drawn with its text, in a font PDFjet carries.
- On a page read from a PDF, an SVG with `<text>` needs `SetFont` and the font
  added to the page. Without them it is an error, where the text was left out.
- The CJK font constants of IBM Plex Sans JP, KR, SC and TC point to `.otf`
  files.
- A word in Latin letters in a line of Chinese or Japanese is no longer cut at
  the end of the line: it moves whole to the next one. Text with no such word
  is drawn as it was.
- Java: `Barcode.getLocation`, added so that a barcode in a table cell goes back
  exactly where it was: 7.13 came back as 7.130005.
- An SVG draws with solid lines, butt caps and miter joins unless it says
  otherwise, whatever the dash, cap and join of the page, which are back after
  it. A relative `font-size`, or `bolder` and `lighter`, is of the parent, also
  when an element gives it twice: 2em in an attribute and a style was 64 of 16.
  `inherit` for `font-size` and `font-weight` is the parent's value, not one
  the element gave before it. The size of SVG text keeps a small value, also in
  a font and a size of text drawn before it, and the `text-anchor` of a `tspan`
  after spaces counts.
- PDFs read: `/DecodeParms` in an object of its own, a dictionary or an array
  of them, is read, where a predictor was dropped. A copied image with a
  `/Filter` or `/DecodeParms` in an object of its own keeps them, where a
  `/DecodeParms` was refused; one in an object that cannot be read is refused,
  where the image was written with no filter. A new entry of the resources of a page read goes in the page's own
  dictionary, not in one of a pattern among them.
- A negative value of `SetReferenceLine` in `SimpleBarChart` draws no line,
  and takes no room in the chart or its description.

### Added
- Go: `XMLNode.Content()` in the package xmlparser returns the text and the
  child elements of a node in the order of the document, a string for each
  piece of text and an `*XMLNode` for each element. The SVG reader draws
  text with it; Java, C# and Swift have the same, inside the library.
- SimpleBarChart, all four ports, three additions, each off unless set, so
  that a chart drawn before draws the same (checked against 9.1.5, byte for
  byte but for the date and the document ID):
  - `setHighlightLowest()` and `setHighlightHighest()`: the chart
    highlights the bar of the lowest or the highest value itself, the first
    of them on a tie, values that are NaN or infinite left out; bars added
    later count. `setHighlight(index)` and these take each other's place.
  - `setReferenceLine(value, label)`: a thin dashed line across the bars at
    a value, a target or an average, labeled under them ("Average 1,234"),
    the bars scaled so that it fits; it leaves out the rows where it would
    cross a bar's value, and the PDF/UA description ends with it.
  - `setRoundedBars(true)`: bars with slightly rounded ends.
  Example_20's chart by model year uses all three.
- SimpleScatterChart, all four ports: `addLinkedDot(name, x, y, uri)` (Go
  and C# `AddLinkedDot`), a point drawn as an ordinary dot, in its series if
  any, not highlighted and with no name beside it, that is a link to the
  URI. Its name is its description, what a hover or a screen reader gets:
  the alternative text of the annotation, and in PDF/UA that of a figure of
  its own in the Link that holds it, as with a linked point. The link is at
  least 8 points square around the dot, however small the dot is, and inside
  the page. The point counts in the description of the chart as a plain
  point does, unnamed. Example_26 uses it: every one of its 217 countries is
  now a link, to its row of a table on pdfjet.com, with its life expectancy
  and children per woman (`https://pdfjet.com/countries.html#CA`), by its
  two-letter code, a new last field of the data file, the seven named ones
  as well and the rest described by their figures ("Albania: 79.6 years,
  1.35 children per woman"), which takes its PDF from 53 KB to 268 KB.
- SimpleScatterChart, SimpleLineChart and the line series of BarChart, all
  four ports, say how much of their data a range leaves out. With a range
  set, `setXAxisRange`, `setYAxisRange` or `setValueAxisRange`, the scatter
  chart did not draw a point outside it and the lines were cut at the edge
  of the plot, without a word, so that an outlier in a report could vanish.
  The chart now prints "1 point outside the range" or "2 points outside the
  range", in SimpleLineChart and BarChart "1 value" or "2 values", small and
  in the gray of its numbers, on a row of its own inside the chart, under
  the plot at its right end. A point outside both ranges is one point; a
  value that is NaN or infinite is not outside, nor is a bar of BarChart.
  The same words end the alternate description, and follow a description
  set with `setAltDescription`, for a screen reader to have what the chart
  prints; in a tagged document the note is text of the chart's figure. A
  chart never loses its plot to the note: one that would be left no room to
  draw it keeps the plot as it was, without the note, and its description
  still says the number. With nothing outside the output is the same, byte
  for byte but for the date and the document ID.
- Behavior change: a chart with a value outside its range has a plot shorter
  by 1.4 times its small size, for the row of the note. A scatter chart of
  12-point numbers with 3 of its 100 points past `setYAxisRange(0f, 10f)`,
  described as "T: 97 points." before, has a plot 13.44 points shorter, the
  note under it, and is described as "T: 97 points; 3 points outside the
  range."
- SVGImage, all four ports, draws the charts of D3 and the like as a
  browser does:
  - `text` and `tspan` elements: x, y, dx and dy (in em too), font-size,
    font-family, font-weight, font-style and the `font` shorthand,
    text-anchor for each chunk, dominant-baseline, and a stroke drawn under
    the text with `paint-order: stroke`, the white halo of a label. The
    text is drawn in the fonts PDFjet carries (below), embedded, so that a
    PDF/A or PDF/UA document needs nothing set: IBM Plex Sans for
    sans-serif, Helvetica, Arial and the like, IBM Plex Serif for serif,
    Times and the like, Cascadia Mono for monospace, Courier and the like,
    in the weight and the style the text asks for; monospace text of weight
    400 is drawn in Cascadia Mono SemiLight, whose strokes match IBM Plex
    Sans Regular. A font of one's own, for Chinese for instance, is set
    with `setFont()` and `setBoldFont()`. A stroke drawn under text is a
    second copy of its characters in the content, which copying the text
    from the PDF gives twice.
- The fonts PDFjet carries, all four ports, so that it works out of the
  box: PDFjet includes every European language (Latin, Greek, Cyrillic) in
  IBM Plex Sans and Serif (Thin to Bold, and Text) and Cascadia Mono (Light
  to Bold), each upright and italic. For other scripts, one package adds
  the fonts for Chinese, Japanese, Korean, Arabic, Hebrew and Thai: IBM
  Plex Sans Arabic, Hebrew and Thai (Thin to Bold) and IBM Plex Sans JP,
  KR, SC and TC, Regular, SemiBold and Bold, as .otf. 71 faces, under the
  SIL Open Font License, each family with its license in `resources/fonts`,
  those of the add-on in `resources/fonts/world` (THIRD-PARTIES.TXT). A
  font path, such as the constant `IBMPlexSans.Regular`, is read from the
  file of the path, else from the folder `resources/fonts`, else from the
  library, with the same API in every case; a font of the add-on found in
  none of those places says what to add, the package and the exact line:
  - Java: the jar of Maven Central, `com.pdfjet:pdfjet`, carries the
    European fonts, about 5 MB; `com.pdfjet:pdfjet-fonts-world`, the same
    version, the others, a jar of about 41 MB. The `PDFjet.jar` of the
    release packages on GitHub, and the one built from the repository,
    carries none, 0.7 MB, its package having `resources/fonts`.
  - .NET: the package of NuGet, `PDFjet`, carries the European fonts in
    `PDFjet.dll`, about 12 MB, a package of about 10 MB with the DLLs for
    .NET 8 and .NET Framework 4.8; the package `PDFjet.Fonts.World`, the
    others, one assembly for .NET Standard 2.0 that serves both, a package
    of about 41 MB. The `PDFjet.dll` of the release packages on GitHub
    carries none, 0.9 MB.
  - Go: a program built with PDFjet carries the European fonts, 11 MB, a
    small program about 15 MB in all; `import _
    "github.com/edragoev1/pdfjet/v9/resources/fonts/world"` adds the
    others, 52 MB more. The build tag `pdfjet_nofonts` leaves the 11 MB
    out, for a program that draws with font files of its own, as one
    built to WebAssembly: a font PDFjet carries is then read from
    `resources/fonts` or is an error that names the tag, and the text of an
    SVG image needs `SetFont`.
  - Swift: the product `PDFjet` carries the European fonts, about 11 MB,
    in the bundle of its target `PDFjetFonts`; the product
    `PDFjetFontsWorld` adds the others, about 52 MB. `PDFjetFonts` is
    still a product, so that a `Package.swift` that names it builds; it
    adds nothing to `PDFjet`.
  New: `IBMPlexSerif` and `CascadiaMono` constants, and `Font(objects,
  path)`, a font added to an existing PDF by its path. A font PDFjet does
  not carry throws, saying so. Every face carried has a constant, and every
  face for Latin text has all of Greek and of the Cyrillic of Russian,
  Ukrainian, Belarusian, Bulgarian, Serbian and Macedonian, which tests
  check.
  - `use` elements, of symbols too, and `marker-start`, `marker-mid` and
    `marker-end`, the arrowheads of a graph. A file that draws more than a
    million elements again through them throws.
  - `stroke-dasharray` and `stroke-dashoffset`, and `clip-path`.
  - What is drawn outside the size of the image is cut off.
  - A gradient is drawn in one color, the mean of its stops.
- SimpleScatterChart, all four ports: `addSeries(name)`. The points added
  after it are its points, drawn as the outlines of its shape in its color,
  circle, square, triangle, star, diamond and cross in turn, with a legend
  under the title; a highlighted point of a series is its shape filled.
  Points added before the first series are gray dots, as before.

### Deprecated
- `NotoSans`, `IBMPlexMono` (no Greek) and `JetBrainsMono` (no Ѐ Ѝ ѐ ѝ),
  and the ExtraLight and Black weights and, of IBM Plex Sans JP, KR, SC and
  TC, Thin, Light, Text and Medium: PDFjet does not carry them. Their
  constants read the font file when it is there; the release packages
  before 9.1.7 have them.
- `SourceSerif4`, all four ports: PDFjet does not carry Source Serif 4 from
  9.1.7, and carries IBM Plex Serif in its place. Its constants read the
  font file when it is there; the release packages before 9.1.7 have it.
- `IBMPlexMath`, all four ports: PDFjet does not carry IBM Plex Math from
  9.1.7. It has no formula layout, and the math signs of business
  documents, such as ± × ÷ ≤ ≥ ≠ and √, are in IBM Plex Sans and Serif. Its
  constant reads the font file when it is there; the release packages
  before 9.1.7 have it.
- The CJK constants Regular, SemiBold and Bold name the .otf of the font,
  where they named the .ttf; the same font, with smaller subsets.

### Changed
- Java: PDFjet.jar names its module in its manifest, `Automatic-Module-Name:
  com.pdfjet`, the jar of the Core zip, of Maven and of PDFjet Pro alike, so
  that a program on the module path `requires com.pdfjet;` by a name that
  stays, not one Java makes of the jar's file name. Java 8 leaves it alone;
  the jar of the fonts of the other scripts was `com.pdfjet.fonts.world`
  already.
- PDFjet no longer carries Source Serif 4: IBM Plex Serif, which it carried
  already, is its serif font, so that the fonts it carries are the IBM Plex
  families and Cascadia Mono, 72 faces (71 without IBM Plex Math, below).
  The fonts are 2.7 MB smaller: the
  `PDFjet.dll` of NuGet, a Go program and the Swift product `PDFjetFonts`
  by 2.7 MB, the jar of Maven Central by about 1 MB. The examples (07, 10,
  16, 17), the snippets of the booklet and the text benchmark use IBM Plex
  Serif; Example_17 sets the novel on 694 pages kerned, 696 not. Like the
  ExtraLight faces above, `SourceSerif4` is deprecated, not removed.
- Behavior change: a Source Serif 4 constant finds the font only if the
  program supplies its file, in the folder `resources/fonts` or at its path;
  PDFjet no longer reads it from the library. Example:
  `pdfjet.NewFontFromFile(pdf, SourceSerif4.Regular)` panics in Go, and
  `new Font(pdf, SourceSerif4.Regular)` in Java and C# and `try Font(pdf,
  SourceSerif4.Regular)` in Swift throw, saying PDFjet does not carry the
  font, where 9.1.5 read it from the folder `fonts` of its package; use
  `IBMPlexSerif.Regular` instead.
- Behavior change: the fonts PDFjet carries for the scripts but the
  European ones, Chinese, Japanese, Korean, Arabic, Hebrew and Thai, are in
  one package of their own in every port, which a program that draws in
  them adds; they are in `resources/fonts/world`, where the small
  `PDFjet.jar` and `PDFjet.dll` of the release packages read them. A folder
  `resources/fonts` kept next to a program as in 9.1.5 moves these families
  into `resources/fonts/world`: `resources/fonts/IBMPlexSansJP` is no longer
  found.
  Examples: a Java program that draws `new Font(pdf,
  IBMPlexSansArabic.Regular)` or `new Font(pdf, IBMPlexSansJP.Regular)` with
  the jar of Maven Central adds next to `com.pdfjet:pdfjet`
  `<dependency><groupId>com.pdfjet</groupId><artifactId>pdfjet-fonts-world</artifactId><version>9.1.7</version></dependency>`
  (Gradle: `implementation("com.pdfjet:pdfjet-fonts-world:9.1.7")`);
  without it, the constructor throws a `FileNotFoundException` that names
  that line. In C#, `new Font(pdf, IBMPlexSansHebrew.Regular)` needs
  `dotnet add package PDFjet.Fonts.World`; in Go,
  `pdfjet.NewFontFromFile(pdf, IBMPlexSansThai.Regular)` needs `import _
  "github.com/edragoev1/pdfjet/v9/resources/fonts/world"`, and panics
  without it, naming the line; in Swift, `.product(name: "PDFjetFontsWorld", package: "pdfjet")`
  in `Package.swift`, where an app that named `PDFjetFonts` for its fonts
  keeps the European ones.
- Behavior change: PDFjet no longer carries IBM Plex Math, as Source Serif
  4 above. Example: `new Font(pdf, IBMPlexMath.Regular)` in Java and C#,
  `try Font(pdf, IBMPlexMath.Regular)` in Swift and
  `pdfjet.NewFontFromFile(pdf, IBMPlexMath.Regular)` in Go read the font
  only from the program's own file, at that path or as
  `resources/fonts/IBMPlexMath/IBMPlexMath-Regular.ttf`, and throw or
  panic without it, saying PDFjet does not carry the font. Its file is at
  `tests/fonts/IBMPlexMath-Regular.ttf` of the repository, test data with
  its license, and in the release packages before 9.1.7.
- Behavior change: BarChart and DonutChart draw their series and slices in
  the Tableau 10 palette, the colors of D3's charts: blue #4E79A7, orange
  #F28E2C, red #E15759, teal #76B7B2, green #59A14F, yellow #EDC949, purple
  #AF7AA1, pink #FF9DA7, brown #9C755F and gray #BAB0AB. A chart that sets
  no colors looks different from 9.1.5: its first series was navy #1F3A5F,
  and is blue.
- Bars and slices label their values in white or ink, whichever contrasts
  more, as before, and in a near black, #111111, where neither contrasts
  4.5:1, as WCAG asks: on the red, the purple and the brown of the palette,
  and on a color as pure red.
- Behavior change: in SVGImage, a fill or a stroke of `url(#id)` that names
  no gradient, with no color after it, is none, as a browser draws it; it
  was the inherited color, black unless set. Example: `fill="url(#missing)"`
  drew a black shape and now draws nothing.
- Swift: less memory for every document with fonts. The font program and
  the ToUnicode map of each font were compressed with Deflate tables of
  their own, about 450 KB a stream, made again for each: 1.8 MB for a
  document in two fonts. They now use the tables the PDF keeps for the
  content of its pages, one stream after another. And
  `Content.getFromStream` keeps the pieces of a stream as they are read and
  joins them once, instead of an array copied each time it grew: 0.8 MB
  less for a font of the size of Noto Sans. An invoice of one page in IBM
  Plex Sans allocates 4.0 MB instead of 5.9, the same in Noto Sans 6.9
  instead of 10.3. The PDFs are the same, byte for byte, but for their date
  and document ID. The other three ports compress with the Deflate of
  their platform, and were not changed.
- The repository needs nothing fetched to build, test and run the examples.
  The fonts PDFjet carries are in `resources/fonts`, read from the library,
  and the data files the examples and the tests read, those of the
  repository pdfjet-data, are in `resources/data`: the examples read
  `resources/data/the-idiot.txt` where they read `data/the-idiot.txt`.
  `get-fonts-and-data.sh`, `get-fonts-and-data.cmd` and
  `fonts-and-data.txt` are gone, and the scripts no longer call them.
  `resources/data` has a `go.mod` of its own, so that the Go module, which
  `go get` downloads, leaves the data files out. The Java and .NET zips
  have them in `resources/data` too.
- The example images are in `resources/images`, where they were in
  `images`, and the PNG test suite, PngSuite, is in `tests/data/PngSuite`,
  where it was in `PngSuite`, so that the root of the repository has no data
  folders. The examples, the tests, the scripts and the Java and .NET zips
  read them there: Example_32 reads `resources/images/gr-map.jpg` and
  `tests/data/PngSuite/BASN2C08.PNG`.
  `resources/images` keeps its `go.mod`, now the module
  `github.com/edragoev1/pdfjet/v9/resources/images`, so that the Go module
  leaves the images out as before.
- Example_24, the four ports, draws the 10-page sample,
  `resources/data/Electric_Vehicle_Population_10_Pages.csv`, 12 pages, by
  default, and the CSV file given as its first argument, such as the full
  Electric Vehicle Population Data, 2,546 pages, for performance testing.
  The commented-out line that chose the sample is gone.
- Behavior change: Example_24 run with no argument draws 12 pages, where it
  drew 2,546. Example: `go run ./src/examples/example24
  path/to/Electric_Vehicle_Population_Data.csv` draws the 2,546 pages as
  before.
- Example_24's sample is now a PDF/UA document, its table tagged for screen
  readers. A file given as the argument is drawn as before, without PDF/UA,
  so that the benchmark stays comparable with earlier releases.
- Example_25, the four ports, reads its counts from
  `resources/data/Electric_Vehicles_by_Model_Year.csv`, the vehicles of the
  Washington State Electric Vehicle Population Data by model year and by
  kind, written once from the full data by `util/make-ev-by-model-year.py`,
  where they were written into the example. The chart is the same, with the
  same numbers; its text names the summary, not the full data file.
- The full data file, `resources/data/Electric_Vehicle_Population_Data.csv`,
  30 MB, is no longer in the repository or the packages.
  `benchmarks/run.sh table` reads it from
  `../pdfjet-test/Electric_Vehicle_Population_Data.csv`, or from the path in
  `EV_CSV`, and says what to do when it is missing.

### Fixed
- Table, all four ports: an image in a cell goes back exactly where the
  caller had it. It was found as its corner less its size, so 7.13, 8.29 came
  back as 7.130005, 8.290001. Two measurements a draw fewer too.
- Swift: a stream of a page's `/Contents` array that cannot be decoded adds
  nothing to the joined content, as in the other ports; it added a
  newline.
- The four ports: the `/F` of an embedded file's file specification is a
  string of bytes, as ISO 32000-2, 7.11.3, Table 43, asks of a file
  specification string; it was the name in UTF-16, as `/UF` is. Each
  character from space to tilde is written as it is, and each other one, a
  Unicode code point, as an underscore: `résumé.txt` is `r_sum_.txt` in
  `/F`. `/UF` keeps the full name in UTF-16, the one readers of PDF 1.7 and
  later use, and the name tree of `/EmbeddedFiles` is the same. Example:
  for `notes.txt`, `/F` is `<6e6f7465732e747874>`, where it was
  `<feff006e006f007400650073002e007400780074>`.
- C#, on .NET 10: a stream of no bytes, such as the content of an empty
  page, is the zlib stream of no bytes, 8 bytes, as on .NET 8. .NET 10's
  ZLibStream writes nothing for no bytes, so such a `/FlateDecode` stream
  had length 0, which is no zlib stream. On .NET 8 nothing changes.
- The four ports: the `/F` of an embedded file follows ISO 32000-2, 7.11.2,
  on file specification strings. The name is one component, the file name:
  a solidus in it is preceded by a reverse solidus, which tells it from the
  separator of components, as 7.11.2 asks, and a reverse solidus in it is an
  underscore, as a reader removes each reverse solidus and 7.11.2 gives no
  way to write one that stays. `/UF` keeps the full name.
- Behavior change: a solidus or a reverse solidus in the name of an
  embedded file is written differently in `/F`. Example: for `in/out.txt`,
  `/F` is the bytes `in\/out.txt`, where it was `in/out.txt`, a folder `in`
  and a file `out.txt` to a reader; for `C:\temp\a.txt` it is
  `C:_temp_a.txt`, where it was `C:\temp\a.txt`, which a reader reads as
  `C:tempa.txt`.
- Markup, the four ports: a hard line break at the very end of a text, two
  spaces and a line break, is no break, as in CommonMark, and the spaces
  are no longer in the last text line. `paragraphs` strips the whitespace
  at the end of each paragraph, as CommonMark strips a paragraph's final
  spaces and as Markdown did already.
- Behavior change: `paragraph("0  \n")` is the one text line `0`, with no
  line break after it, where it was `0  ` and a line break, and
  `paragraphs("0  \n")` is `0`, where it was `0  `. Example:
  `paragraphs("Total \n\nNext")` gives the text lines `Total` and `Next`,
  where the first was `Total `.
- Behavior change: Markup, the four ports: the spaces before a hard line
  break in the middle of a text are not in the text line before it, as in
  CommonMark. Example: `paragraph("one  \ntwo")` is the text line `one`, a
  line break and `two`, where the first was `one  `.
- Behavior change: Markup, the four ports: a backslash at the very end of a
  text is a backslash, and no hard line break, as in CommonMark. Example:
  `paragraph("0\\\n")` is the one text line `0\`, with no line break after
  it, where it was `0` and a line break. A backslash before a line break in
  the middle of a text is a hard line break, as before.
- Behavior change: Markup, the four ports: the spaces and tabs at the start
  of the line after a line break, hard or not, are not in the text, as in
  CommonMark. Example: `paragraph("one  \n  two")` is the text line `one`,
  a line break and `two`, where the second was `  two`, and
  `paragraph("one\n  two")` is `one two`, where it was `one   two`. A space
  written `&#32;` is text, and so are the spaces after a `<br>`, as before.
- Behavior change: Markup, the four ports: a `\r\n` that is no hard line
  break is one line ending, so one space, where it was two. Example:
  `paragraph("one\r\ntwo")` is `one two`, where it was `one  two`.
- The code review of 30 October 2026, in all four ports unless a port is
  named:
  - Read pages: a drawing on a read page survives `Merge`, where the page
    lost its content and the PDF was invalid; graphics states, stamps and
    optional content get their resources; a page with no `/Resources` gets
    one, where its text was lost.
  - Reading: indirect `/Kids`, leaf pages with no `/Type`, `/EarlyChange 0`,
    a missing Adler-32, an indirect `/Filter`, a `/Crypt` filter and a
    `/Length` that is real or null; `/Contents []` (Go).
  - Scales keep five decimals; `\r` in a title passes PDF/A-1B.
  - SVG: a depth limit of 48 and a limit of 4,000,000 path operations drawn
    again, where a small file crashed the process or used gigabytes;
    gradients are read in linear time.
  - SVG: `use` in a `clipPath`, `clip-rule`, shapes that overlap in a clip;
    the alpha of a color (`rgba()`, `#rgba`, `#rrggbbaa`), `hsl()`, keywords
    in any case; `visibility`, `switch`, the size of a `use` of a `symbol`,
    a nested `svg`, `stroke-miterlimit`, `paint-order` on shapes; dash
    offsets below zero; huge dashes and clip paths skip that path.
  - PNG: 16-bit gray with alpha and RGBA, which `ReadImageSize` accepted and
    `NewImage` refused.
  - Swift: a program with no font bundle gets an error, not a crash. Java:
    `pdfjet-fonts-world` is also found through the context class loader.
    .NET: `PDFjet.Fonts.World` survives trimming and NativeAOT.
  - Markup: balanced parentheses in link URLs; `&#32;` kept before a break;
    a line ending is `\n`, `\r\n` or `\r`, in code spans too.
  - TextFrame: wrapped lines keep their destinations and alt text, inline
    code keeps its spaces, and large texts draw in linear time.
  - Bidi: presentation forms and every right-to-left block. Kinsoku: no line
    starts with a combining mark. Java: Unicode 15.0 categories on any
    runtime.
  - Charts: an axis end is never inside the values, so a point at 59.1 is
    drawn. Table: a width set before `SetTableData` is kept. BigTable: "of N"
    always matches the pages drawn. Barcode and PDF417: solid bars on a page
    with a dash pattern. Markdown: a tall wrapped header starts a new page.
  - NaN and absurd sizes in TextFrame and the charts, and wrong table
    indexes, are errors, not hangs or crashes.
- SVG: `switch` honors `systemLanguage`, by the language of the PDF, or `en`
  when none is set; `symbol` and nested `svg` clip to their viewports, unless
  overflow is visible or auto; `text` in a `clipPath` clips, with text
  rendering mode 7. A clip path with several shapes keeps no `evenodd`, as
  a PDF clip has one rule for its path.
- SVG: `marker` clips to its viewport, unless overflow is visible or auto,
  as `symbol` and nested `svg` do; its viewBox is fitted as theirs is, with
  the alignment and `slice` of its preserveAspectRatio.
- SVG: `overflow="inherit"` takes the value of the parent, a group's being
  visible unless given, where it read as hidden.
- SVG: `systemLanguage` is honored on any element, a `tspan` too, not only on
  the children of a `switch`: an element that does not match is not drawn, by
  the same rule, the primary subtag of the language of the PDF, or `en` when
  none is set. What a `tspan` left out would have started at goes to the next
  text drawn, and spaces collapse among what is drawn. The children of a
  `clipPath` are read with no language, as a clip path is one path.
- Markdown: code in a table cell is on the baseline of its row, where the
  smaller font sat higher.
- Build: the package scripts take the POM, nuspec and README from the tagged
  commit and run `util/check-version.sh`, which also checks that every
  install line of README.md (Maven, Gradle, NuGet, SwiftPM) names the
  version being released; the POM and the nuspec say
  `MIT AND OFL-1.1`; the CI checks fail when nothing was checked;
  `check-api.sh` and `test-go.sh` cover the font packages; actions are pinned
  by commit. Two photos of cars in `resources/images` were replaced with
  images of our own drawing, `car.png` (a navy hatchback, drawn from
  `util/car.svg` by `util/make-car-png.mjs`) and `dusk.png`, and 69 files nothing
  used left `resources/images`.
- Behavior change: a Table sum reads each cell once, and a number has to be
  the whole cell. Example: 1,234,567.89 wrapped in a narrow column counts
  once, and `boxes 12` adds nothing, where it added 12.
- Behavior change: a header or footer row that runs off the page is an
  error, as a body row is. Example: a Table with a header at y 780 on Letter.
- Behavior change: bottom-aligned cell text rises by its descent. Example:
  about 2.7 pt at 12 pt.
- Behavior change: Markup: the spaces and tabs before a soft line break are
  not in the text, and a line ending after `<br>` or a hard break starts no
  space. Example: `one \ntwo` is `one two`, and `one<br>\ntwo` starts `two`.
- Behavior change: Markup: `[a](b(c)` is no link, and `[a]([b](c))` links to
  `[b](c)`.
- Behavior change: a destination name used twice goes to the first, where it
  went to the last. A 48 pt word after 12 pt text lowers its row in a
  TextFrame, where it rose above the frame.
- Behavior change: the charts, the four ports: a SimpleLineChart,
  SimpleScatterChart or BarChart too small for its plot, and a SimpleBarChart
  with no room for its bars or for a name, are an error, where they drew
  nothing and said nothing: Java and C# throw `IllegalArgumentException` and
  `ArgumentException` from `drawOn`, and in Go and Swift the document is not
  completed, `Complete()` and `complete()` failing with the message. The
  message names the chart and its size, "A SimpleLineChart of 40 by 30
  points has no room for its plot: make it larger, or its title, names or
  numbers shorter." A chart with room draws as before. Example: a
  SimpleBarChart 90 points wide with "A long name" and 1,234,567 is an
  error, where it drew the value with no bar.
- Behavior change: TextFrame, the four ports: a row is spaced from the row
  before it by that row's tallest text, so that rows of text with smaller
  inline code in it are evenly apart wherever the code falls. A row that
  started with code was lowered for the text after it, and a row after one
  that ended in code was closer, spaced by the code's height. Example: in
  12 pt text with 10.8 pt code, every row is 13.87 pt below the one before,
  where some were 13.6 pt; the CHANGELOG through md2pdf is 108 pages of even
  rows, where 9.1.5's 106 had rows closer after code.
- Behavior change: SVG nested past 48 levels, or over 4,000,000 reused path
  operations, is an error. Example: 47 nested `g` elements are refused. A
  negative viewBox and a color like `#abcz` are errors.
- Behavior change: SVG strokes get a miter limit of 4, as SVG says, where it
  was PDF's 10, so sharp corners bevel. A size in a unit with no viewBox
  scales the content: `width="100pt"` with a rectangle of 100 fills 75.
- Behavior change: SVG: `<switch><rect systemLanguage="de"/><rect/></switch>`
  in an English PDF draws the second, where it drew the first. A nested
  `<svg width="9" height="9">` clips a larger rectangle. The children of a
  `switch` that are not drawn are read, so bad data in them is an error.
- Behavior change: SVG: a `marker` cuts off what is outside its viewport.
  Example: a rectangle of 20 in `<marker markerWidth="4" markerHeight="4">`
  draws 4 by 4 of it; `overflow="visible"` keeps all of it. A `marker` of
  `markerWidth="0"` draws nothing, where it drew its content without a
  viewBox.
- Behavior change: SVG: `overflow="inherit"` no longer clips under a parent
  that is visible. Example: `<g><svg width="9" height="9" overflow="inherit">`
  draws all of a larger rectangle, where it clipped it.
- Behavior change: SVG: an element whose `systemLanguage` does not match is
  not drawn, outside a `switch` too. Example: `<rect systemLanguage="de"/>`
  draws nothing in an English PDF, where it drew the rectangle.
- Behavior change: the folders `fonts` and `data` of the repository are
  `resources/fonts` and `resources/data`, and PDFjet carries IBM Plex Sans as
  `.ttf` only. Example: a program of 9.1.5 that opens
  `fonts/IBMPlexSans/IBMPlexSans-Regular.ttf` itself, or an `.otf` of the
  family, keeps that folder beside it or changes the path.
- Behavior change: `SetLanguage` writes `/Lang` on a plain PDF too. Example:
  `fr-CA`; unset writes none.
- Behavior change: the name of an embedded file is cut at a backslash on every
  system. Example: `C:\Users\alice\x.xml` is `x.xml`, and `a\b.xml` on Linux
  is `b.xml`.
- Behavior change: Read takes what it refused. Example: a Flate stream with no
  Adler-32, or `/Length null`.
- Behavior change: `SetFractionDigits` above 100 is an error.
- Behavior change: the package scripts refuse a HEAD that is not the tag of
  the version. Example: `package-nuget.sh 9.1.7` on main stops; with
  `PDFJET_REF` or `PDFJET_UNSIGNED` the version says so, as in
  `PDFjet.9.1.7-draft-unsigned.nupkg`.

## v9.1.5 — 2026-10-28

There is no 9.1.3: what was done for it is in 9.1.5 (the owner, 26 October
2026).

### Added
- All four ports: kerning of TrueType and OpenType fonts, with
  `Font.SetKernPairs(true)`, as the 14 standard fonts kerned already. The
  pairs come from the kern feature of the font's GPOS table, of each
  script's default language (pairs of glyphs and pairs of classes), read
  once, under a lock, when the kerning is turned on, so that measuring text
  does not change the font. The kern table of an older TrueType font with
  no GPOS table is not read, and such a font draws its text unkerned. Text
  is measured as it is drawn: StringWidth, GetFitChars, and so the
  wrapping, alignment and justification of TextLine, TextBlock, TextColumn,
  TextFrame and the table cells, count the same pairs. Marks and right to
  left text are not kerned. Off by default, and a document that does not
  ask for it is as fast as before and draws the same PDF. In IBM Plex Sans
  at 10 points, "AVATAR To Wally" is 75.14 points wide kerned, 78.16 not;
  the four ports measure and draw it the same. Kerned, 500 pages of Latin,
  Greek and Cyrillic text in IBM Plex Sans take 96 ms in Go (57 not
  kerned), 118 in Java (69), 103 in C# (63) and 155 in Swift (98), and the
  document is 11 to 17% larger, for the moves written between the glyphs.

- All four ports: `setModuleColor(color)` on Barcode, the linear codes, and
  on PDF417, as QRCode and DataMatrix have it (Go `SetModuleColor`): the
  color of the bars, and of a linear code's text under them, black unless
  set. The documentation of the four asks for a dark color on a light
  background, as most scanners read with red light, in which red, orange
  and yellow bars look white.

- Markdown and Markup, the four ports, four small additions:
  - The headings of a Markdown text are the bookmarks of the document, the
    outline a reader shows, in a document that is not tagged too; a tagged
    one had them already. A document with bookmarks of its own keeps them
    alone, as before.
  - Hard line breaks, as GitHub's Markdown has them: a line that ends in two
    spaces or in a backslash, and `<br>`, `<br/>` or `<br />`, end the line
    there, for an address, a signature or a verse. TextFrame draws the text
    after a break on the next row, the row before it not justified, and the
    paragraph is still one paragraph, and one P in a PDF/UA document.
  - `<br>` in a Markdown table cell breaks its line, the column as wide as
    its widest line.
  - The entities `&amp; &lt; &gt; &quot; &apos; &nbsp; &copy; &reg; &trade;
    &mdash; &ndash; &hellip;`, the curly quotes, `&laquo; &raquo; &bull;
    &middot; &deg; &times; &divide; &plusmn; &sect; &para; &euro; &pound;
    &yen; &cent; &shy;`, and the numbers `&#8212;` and `&#x2014;`, are the
    characters they name; in code they are the text they are, and any other
    `&` is text, as it was.
  Behavior change: a Markdown text in a document that is not tagged gives
  the document bookmarks of its headings; a Markup or Markdown line ending in
  two spaces, a backslash or a `<br>`, or a text with `&amp;` and the other
  entities above, draws differently: "Fish &amp; Chips" was drawn as it is
  written, and is now "Fish & Chips".

- The charts, the four ports, the last items of their plan:
  - `BarChart.addLineSeries(name, values)`, and with a color (Go
    `AddLineSeries`, `AddLineSeriesWithColor`): a series drawn as a line over
    the bars, in ink, a dot at each category, broken where a value is NaN:
    a target, the average, last year. It shares the value axis with the
    bars, is not stacked, and is in the legend, as a line with a dot, and in
    the description. Example_27's third page draws the units of 2026 under
    the target of each month.
  - `DonutChart.setLegend(true)`: a legend under the circle, a swatch, the
    label and the percentage of each slice, in rows as wide as the circle,
    in place of the leader lines and the labels beside it, for many slices
    or small ones. `DonutChart.setCenterText(text)`: the text in the hole of
    a donut, the total, in the title's font, as large as one and a half
    labels or as fits, and in the description. Example_28's second page
    draws eight kinds of fruit with both. The palette's eight colors repeat
    from a ninth slice on, as the documentation of `DonutChart.add(name,
    value)` says.
  - `SimpleLineChart.setValueLabels(true)`: each value written small by its
    point, above a peak, under a valley, before a point on a rise and after
    one on a fall, where the line leaves it room; the last of a line is in
    its end label. `SimpleLineChart.setAreaFilled(true)`: the area under each
    line, down to 0 or the bottom of the plot, in a tint of the line's
    color, a quarter of it over white, which makes an area chart. Example_25's
    second page draws the plug-in hybrids with both.

- All four ports: `TextFrame.getTextBottom()` (Go `GetTextBottom`), the y
  coordinate of the bottom of the text drawn by the last `drawOn`, or
  measured by it with no page: where what comes under the text goes.
  `drawOn` returns the bottom of the frame when the frame has a height, and
  code placing a photo under the text by it put the photo too low; the text
  could only be found by the last paragraph's `getY2()`. `drawOn` returns
  what it did.

- All four ports: `TextFlow`, which flows headings, paragraphs and images
  onto as many pages as they need, one under the other between the margins:
  a report, a manual, a long letter. Paragraphs break across pages between
  their lines, as a TextFrame breaks them; an image goes whole, to the top
  of the next page when it does not fit, and is made as large as the text
  and the page at most, at the left, in the center or at the right; a
  paragraph of `StructElem.CAPTION` added after an image goes with it; a
  heading, a paragraph of `StructElem.H1` to `H6`, goes to the next page
  with the line after it rather than end a page; `addSpace` puts space
  between two things, and a space at the top of a page is left out. The
  pages are made detached, for footers, from a page the caller has begun or
  not. It is a class of its own over TextFrame, Image and
  `getTextBottom()`, which are unchanged, and the order things are added in
  is the reading order of a PDF/UA document. A report of 4 sections, 120
  paragraphs and 4 photos is about 20 lines of code with it, where placing
  the frames and the photos by hand took 53.
- All four ports: `SimpleBarChart`, a small chart of horizontal bars that
  compares a few values: a name at the left of each bar and its value at
  its end, no axis, grid or legend, on a light panel with a title and a
  subtitle at the left; one bar can be highlighted, navy with its name and
  value bold, the others gray. Each bar is its share of the largest value,
  and the height follows from the fonts and the bars. In a PDF/UA document
  it is one figure, described from its title and values unless a
  description is set. Meant to stand beside a table of the same numbers;
  BarChart stays for grouped, stacked and vertical bars with an axis.
- Example_20 is now a page of results from the electric vehicles file: two
  SimpleBarCharts, the five makes and the model years from 2019 to 2023, a
  table of the same numbers under them, and a table of one car with its
  photo and its VIN as a Code 128 barcode in their cells. It was the first
  10 pages of the file as a table, which Example_24 draws whole.
- All four ports: `SimpleScatterChart`, a chart of points on two axes in the
  look of SimpleBarChart: the points as small gray dots, a little
  transparent so that a cluster shows darker (opaque in PDF/A-1), named
  points navy and labeled beside them, the least squares trend line if
  asked, labeled at its end, a light horizontal grid, the axes from the data
  rounded to steps or set by hand. In PDF/UA it is one figure, described
  from its data. Like SimpleBarChart it needs no other chart: the helpers
  the charts share moved from Chart and BarChart into an internal class.
  A named point can be a link, `add(name, x, y, uri)` (Go `AddLinked`): its
  dot and its name are the link, and in PDF/UA it is a figure of its own,
  described by its name, in the Link that holds its annotation, as Chart's
  linked points are.
- Example_26 is now a SimpleScatterChart of the life expectancy and the
  children per woman of 217 countries and economies in 2023, from the
  World Bank's World Development Indicators (CC BY 4.0), seven of them
  named, each a link to its page of the World Bank's data, with a table of
  the named ones. It was a Chart of cell phones and
  internet use by country from a file of about 2007, which Example_23 still
  draws as a table.
- All four ports: `SimpleLineChart`, a chart of a few lines over the same
  categories, the years or the months, in the look of SimpleBarChart and
  SimpleScatterChart: each line labeled at its right end with its name and
  its last value, so that it needs no legend, the labels moved apart where
  they would meet; one line highlighted in navy, its label bold, the others
  gray; dots at the values if asked; a value that is NaN leaves a gap in its
