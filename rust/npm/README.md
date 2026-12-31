# @pdfjet/core

Accessible PDFs from JSON, for TypeScript and JavaScript, in WebAssembly.
You describe the document, its headings, paragraphs, lists, tables,
images, barcodes and charts, and get back the bytes of a PDF that is
tagged for screen readers (PDF/UA-1) and ready for archiving (PDF/A-3a).
Every PDF, every time: there is nothing to turn on.

- Typed for TypeScript: the types of the whole document come with it, so
  the editor checks a document as you write it.
- One file of WebAssembly, fonts included: about 2.1 MB compressed, no
  dependencies, nothing to install on the server.
- Node (20 or later), Bun, Deno, Cloudflare Workers and browsers, with the
  same code.
- Text and tables that flow over pages, with the table's header on each.
- Embedded fonts: IBM Plex Sans is built in, every weight from thin to
  bold and condensed widths, and Cascadia Mono for code; IBM Plex Serif
  comes with the package, and any TrueType or OpenType font
  of your own works too, Chinese, Japanese and Korean among them.
- Right to left text: Hebrew and Arabic, in a font of your own that has
  them, with numbers and Latin words in it.
- PNG, JPEG, BMP, WebP and SVG images; QR codes, Code 128, EAN-13 and UPC-A barcodes.
- Bar charts that compare a few values, as simple as a chart can be.
- Line charts of a few lines over time, each labeled at its end: no legend to read.
- Donut and pie charts of the shares of a whole, their percentages worked out.
- Markdown, drawn as the rest of the document.

**E-invoices** of ZUGFeRD, Factur-X and XRechnung, the Swiss QR-bill,
hyphenation and **digital signatures** (PAdES, B-B to B-LTA, with WebCrypto
or a key service) are in PDFjet Pro for JavaScript: a module you load in
place of this one, with the same `pdf()` and a `sign()`. See
[pdfjet.com/javascript](https://pdfjet.com/javascript/).

PDFjet has made PDFs since 2001, in Java, C#, Go and Swift. This package is
its engine in Rust, compiled to WebAssembly, with an API of its own: a
document built a step at a time, or written as JSON.

## Install

```bash
npm install @pdfjet/core
```

## A first PDF

```ts
import { DocumentBuilder } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const doc = new DocumentBuilder({ title: "Hello", language: "en-US" });
doc.heading("Hello");
doc.paragraph("A PDF of PDF/UA-1 and PDF/A-3a, built a step at a time.");
await writeFile("hello.pdf", await doc.pdf());
```

The builder adds one element a step: type `doc.` and the editor lists
them. It makes a document of JSON underneath, which `pdf()` takes as it is:

```ts
import { pdf, type Document } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const document: Document = {
  title: "Hello",
  language: "en-US",
  content: [
    { heading: "Hello", level: 1 },
    { paragraph: "A PDF of PDF/UA-1 and PDF/A-3a, from a few lines of JSON." },
  ],
};
await writeFile("hello.pdf", await pdf(document));
```

The two styles mix: `doc.add({ paragraph: "..." })` adds an element as an
object.

`pdf(document, options)` returns a `Promise<Uint8Array>`. The document may
be an object or its JSON text.

Typed as a `Document`, the document is checked as you write it: a missing
`alt`, a misspelled `"justfy"`. The types need TypeScript 5.7 or later.
Node 22.18 and later run a `.ts` file as it is, `node hello.ts`; on
Node 20, `npx tsx hello.ts`.

## An invoice from your data

A program's data, a loop for the rows, an `if` for what is not always
there:

```ts
import { DocumentBuilder, bold, italic, link } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

const order = {
  number: "1042",
  date: "December 1, 2026",
  customer: "Northwind Traders Ltd.\n45 Harbour Road\nHalifax NS B3H 2Y9",
  lines: [
    { name: "Workshop: accessible PDF forms", hours: 6, rate: 120 },
    { name: "Form templates, design and review", hours: 4, rate: 120 },
  ],
  notes: "Thank you for your business!",
  payUrl: "https://acme.example/pay/1042",
};
const money = (n: number) => `$${n.toFixed(2)}`;
const total = order.lines.reduce((sum, line) => sum + line.hours * line.rate, 0);

const doc = new DocumentBuilder({ title: `Invoice ${order.number}`, language: "en-US" });
doc.footer.paragraph("Acme Consulting · Page {page} of {pages}", { align: "center", size: 8 });

const top = doc.columns([3, 2]);
top.column()
  .image(await readFile("logo.svg"), { alt: "Acme Consulting", width: 170 })
  .paragraph("120 King Street West\nToronto ON M5H 1A1");
top.column()
  .heading(`Invoice ${order.number}`, 1, { align: "right" })
  .paragraph([bold("Date: "), order.date], { align: "right" });

doc.heading("Bill to", 2).paragraph(order.customer);

const table = doc.table(["Description", "Hours", "Rate", "Amount"],
  { widths: [6, 1, 2, 2], align: ["left", "right", "right", "right"] });
for (const line of order.lines) {
  table.row(line.name, line.hours, money(line.rate), money(line.hours * line.rate));
}
table.footer("", "", bold("Total"), bold(money(total)));

if (order.notes) {
  doc.paragraph(order.notes, { italic: true });
}
doc.paragraph(["Pay online: ", link("acme.example/pay/1042", order.payUrl), italic(" (card or bank)")]);
doc.barcode(order.payUrl, "qr", { alt: "QR code: link to pay this invoice online", width: 72 });

await writeFile(`invoice-${order.number}.pdf`, await doc.pdf());
```

- **Text** is a string, or strings and runs: `["Date: ", bold("1 May")]`;
  `bold`, `italic`, `link(text, url)`, `color(text, "#c00")` and
  `run(text, { size: 9, font: "Cascadia Mono" })` make the runs.
- **Images, fonts and attached files** are given as bytes where they are
  used: `doc.image(bytes, { alt })`, `doc.font("Brand", bytes)`,
  `doc.attach(bytes, "invoice.xml")`. The same bytes twice are one image
  in the PDF.
- **A cell** is text or a number, written as it is; money is yours to
  format, as only your program knows the currency.
- **Tables** return a part to fill: `row(...cells)`, `footer(...cells)`
  for the totals. **Columns** too: `column()` returns one, with the same
  methods, chained.
- `doc.pdf(options)` takes `pdf()`'s options, such as `sign` with PDFjet
  Pro. `doc.build()` returns `{ document, options }`;
  `JSON.stringify(doc)` is the document, to send to a Worker.

| Method | Adds |
|---|---|
| `heading(text, level?, options?)` | a heading, level 1 unless given |
| `paragraph(text, options?)` | a paragraph: `align`, `maxLines`, `bold`, `size`, `color`... |
| `list(items, options?)` | a list; an array of items is the sub-list of the item before it; `numbered`, `start` |
| `table(header, options?)` | a table: `widths`, `align`, `background` per column; `large`, `rowHeight` |
| `columns(widths?)` | a row of columns, read one after the other |
| `image(bytes, options)` | PNG, JPEG, BMP, WebP or SVG: `alt`, or `decorative: true` |
| `barcode(value, type, options)` | `"qr"`, `"code128"`, `"ean13"` or `"upca"`, with its `alt` |
| `barChart(title, options?)` | a bar chart; `.bar(name, value)` adds each bar: `subtitle`, `highlight`, `reference` |
| `lineChart(title, options?)` | a line chart; `.line(name, values)` adds each line: `categories`, `highlight`, `markers` |
| `donutChart(title, options?)` | a donut or pie chart; `.slice(name, value)` adds each slice: `centerText`, `legend`, `hole` |
| `markdown(text)` | Markdown, drawn as the rest of the document |
| `pageBreak(page?)` | a new page, its size or orientation changed if given |
| `header`, `footer` | on every page: `paragraph`, `image`, `barcode`, `columns` |
| `add(element)` | any element, as an object |

## Drawing on pages

When the page is yours to lay out, `@pdfjet/core/draw` draws on it with
typed classes, as PDFjet does in Java and .NET: a `TextLine` at a point, a
`TextBlock` in a width, a `Table`, a `BigTable` of thousands of rows, a
`CheckBox` or a `RadioButton` to print (not a field to fill in), a barcode, a path, a PNG, JPEG, BMP, WebP or SVG image. You give each place; the PDF is
still tagged for screen readers and PDF/A-3a, so an image or a barcode needs
its alternate description, and is refused without one.

```ts
import { PDF, Font, Page, TextLine, TextBlock, QRCode, Table, Cell, Letter, StructElem } from "@pdfjet/core/draw";
import { writeFile } from "node:fs/promises";

const pdf = await PDF.create({ title: "Order 1042", language: "en-US" });
const regular = new Font(pdf, "Plex Sans", { size: 10 });
const bold = new Font(pdf, "Plex Sans", { weight: 600, size: 10 });
const page = new Page(pdf, Letter.PORTRAIT);

new TextLine(bold, "Order 1042").setStructureType(StructElem.H1).setFontSize(20).setLocation(50, 60).drawOn(page);
const [, y] = new TextBlock(regular, "Thank you for your order. It ships within two business days.")
  .setLocation(50, 80).setWidth(360).drawOn(page);
new QRCode("https://example.com/orders/1042").setLocation(480, 40).setAltDescription("The order's page")
  .drawOn(page);

const rows = [["Item", "Quantity", "Price"], ["Paper, A4", "4", "23.96"], ["Toner", "1", "89.00"]];
new Table()
  .setTableData(rows.map((row) => row.map((text) => new Cell(regular, text))))
  .setHeaderRowStyle(bold, "white", "navy")
  .autoAdjustColumnWidths()
  .rightAlignNumbers()
  .setLocation(50, 50)
  .setFirstPageTopMargin(y + 20)
  .drawOn(page);

await writeFile("order.pdf", pdf.complete());
```

`drawOn` returns where the drawing ended, `[x, y]`, so the next one can
start below it. Each page is written to the PDF when the next one is
added, so draw on a page before you add the next. The classes run in Node
and in Cloudflare Workers.

Text longer than a page goes in a `TextFrame` of `Paragraph`s: each
`drawOn` draws as much as fits its height, and the next, on a new page,
goes on from there while `hasMoreText()`. A page's footer is a `TextLine`
marked `StructElem.ARTIFACT`, which a screen reader skips. A `Table` that
runs over pages writes its own footer, as a `BigTable` does, with
`setFooter`:

```ts
import { PDF, Font, Page, TextLine, Paragraph, TextFrame, Table, Cell, Border, StructElem } from "@pdfjet/core/draw";
import { writeFile } from "node:fs/promises";

const pdf = await PDF.create({ title: "Terms of service", language: "en-US" });
const text = new Font(pdf, "Plex Sans", { size: 10 });
const bold = new Font(pdf, "Plex Sans", { weight: 600, size: 16 });

const paragraphs = [new Paragraph(new TextLine(bold, "Terms of service")).setStructureType(StructElem.H1)];
const words = "The terms of this section, in plain words. ".repeat(8);
for (let i = 1; i <= 40; i++) {
  paragraphs.push(new Paragraph(new TextLine(text, `${i}. ${words}`)));
}
const frame = new TextFrame(paragraphs).setWidth(512).setParagraphGap(6);
let n = 0;
while (frame.hasMoreText()) {
  const page = new Page(pdf);
  frame.setLocation(50, 50).setHeight(692).drawOn(page);
  const footer = new TextLine(text, `Page ${++n}`).setStructureType(StructElem.ARTIFACT);
  footer.setLocation((612 - footer.getWidth()) / 2, 762).drawOn(page);
}

const cell = (s: string) => new Cell(text, s).setBorders(false).setBorder(Border.BOTTOM, true).setBorderWidth(0.5);
const rows = Array.from({ length: 200 }, (_, i) => [cell(`Clause ${i + 1}`), cell("Agreed")]);
new Table()
  .setTableData([[cell("Clause"), cell("State")], ...rows])
  .setColumnWidth(0, 300).setColumnWidth(1, 212)
  .setLocation(50, 50).setBottomMargin(50)
  .setFooter("Page {page} of {pages}").setFooterOffset(30)
  .drawOn(new Page(pdf));

await writeFile("terms.pdf", pdf.complete());
```

`setWordProcessorLayout(true)` lays a `TextFrame` out as a word processor does:
a paragraph on the next line, an empty line above a heading, which stays with
its text. `setListLabel(new TextLine(text, "1."), 20)` makes a `Paragraph` an
item of a list, and `addJoined` goes on from the text before it with no space.

A `Table`'s cells set alike share their style, which goes into the PDF
engine once, so a table of thousands of cells is quick to draw.

The builder and the JSON document lay the pages out for you; the classes let
you place each thing yourself. Use whichever suits the document.

## Editing PDFs

`PDF.edit()` makes a PDF of the pages of PDFs you already have: stamp them,
turn them, leave some out, put them in another order, merge several PDFs
into one, and add pages of your own between them.

```ts
import { PDF, Font, Page, TextLine, Letter } from "@pdfjet/core/draw";
import { readFile, writeFile } from "node:fs/promises";

const pdf = await PDF.edit();
const invoice = pdf.read(await readFile("invoice.pdf"));
const stamp = new Font(pdf, "Plex Sans", { weight: 700, size: 36 });

const pages = pdf.mergeExcept(invoice, 2);     // Every page but page 2
pages[0].setRotation(pages[0].getRotation() + 90);
new TextLine(stamp, "PAID").setTextColor("red").setLocation(400, 120).drawOn(pages[0]);
new TextLine(stamp, "Notes").setLocation(50, 80).drawOn(new Page(pdf, Letter.PORTRAIT));

await writeFile("paid.pdf", pdf.complete());
```

`pdf.merge(document)` takes every page, and `pdf.merge(document, 3, 1, 2)`
those pages in that order; each returns the pages, to draw on. A
`new Page(pdf, size)` between two merges is a page between them. What you
draw goes over the page, and the PDF keeps the title of the first PDF
merged unless you set one.

The PDF written is PDF 1.7, not PDF/UA or PDF/A: the pages you read were
not made for them. Their bookmarks, form fields and tags are left out. Text
already on a page is not changed.

## Cloudflare Workers

The package has a build for Workers: Wrangler bundles its WebAssembly with
the Worker, which is ready before the first request.

```ts
import { pdf, PdfjetError, type Document } from "@pdfjet/core";

export default {
  async fetch(request: Request): Promise<Response> {
    const document = (await request.json()) as Document;
    try {
      const bytes = await pdf(document);
      return new Response(bytes, { headers: { "content-type": "application/pdf" } });
    } catch (e) {
      if (e instanceof PdfjetError) return new Response(e.message, { status: 400 });
      throw e;
    }
  },
};
```

A PNG is read a row at a time, never all its pixels at once, so that a large
one fits the 128 MB of an isolate.

## Browsers

With a bundler such as Vite, import it as in Node: the bundler copies
`pdfjet.wasm` beside your code, and the first `pdf()` loads it. Vite says
`Module "node:fs/promises" has been externalized for browser
compatibility`: that is the package's code for Node, which a browser never
runs, and the warning can be ignored. To load the module from elsewhere,
call `init()` first:

```ts
import { init, pdf } from "@pdfjet/core";

await init("/assets/pdfjet.wasm"); // a URL, a Response, bytes or a WebAssembly.Module
const invoice = await (await fetch("/invoices/1042.json")).json();
const bytes = await pdf(invoice);
const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
```

## The document

```json
{
  "title": "Invoice 1042",
  "language": "en-US",
  "page": { "size": "Letter", "orientation": "portrait", "margins": [54, 54, 54, 54] },
  "styles": { "heading1": { "size": 22, "color": "#1f3a5f" } },
  "header": [],
  "footer": [{ "paragraph": "Page {page} of {pages}", "align": "center", "size": 8 }],
  "content": []
}
```

- **`title` and `language` are required.** A screen reader reads the title
  first and speaks the text in the language, a tag such as `"en-US"`,
  `"fr-CA"` or `"he"`.
- **`ligatures`:** `true` draws the standard ligatures of every font, fi,
  fl, ffi and the others its designer drew, as one glyph each; they are
  copied and searched as their letters. Off unless asked for. Latin, Greek
  and Cyrillic text is drawn with them, other scripts as they were.

  ```ts
  const bytes = await pdf({
    title: "Office hours",
    language: "en-US",
    ligatures: true,
    content: [{ paragraph: "The office is open five days a week: the first floor, the fifth door." }],
  });
  ```
- **`kerning`:** `true` sets the space between pairs of letters, such as
  AV and To, as the font's designer set it. Off unless asked for: a report
  or an invoice reads as well without, and is drawn faster.
- **`page`:** `Letter` (the default), `Legal`, `Tabloid`, `A3`, `A4` or
  `A5`, or a size of its own in points, `[288, 432]` for a 4 x 6 inch
  label; `portrait` or `landscape`; margins in points, top, right, bottom,
  left (72 points to the inch). A page break may change the size or
  orientation of the pages after it:
  `{ "pageBreak": true, "page": { "orientation": "landscape" } }`.
- **`header` and `footer`:** drawn on every page and skipped by screen
  readers; `{page}` and `{pages}` are filled in.
- **`content`:** the elements, one after another, over as many pages as
  they take.

### Elements

| Element | Example |
|---|---|
| Heading | `{ "heading": "Results", "level": 2 }` |
| Paragraph | `{ "paragraph": "Text.\nA new line.", "align": "justify" }` |
| List | `{ "list": ["One", "Two", ["Two a", "Two b"]], "numbered": true }` |
| Table | `{ "table": { "header": ["Item", "Price"], "rows": [["Tea", "$3"]], "footer": [["Total", "$3"]] } }` |
| Image | `{ "image": "logo", "alt": "Acme Consulting", "width": 170 }` |
| Barcode | `{ "barcode": "https://acme.example/pay", "type": "qr", "alt": "Link to pay online" }` |
| Bar chart | `{ "barChart": "Sales", "bars": [{ "name": "North", "value": 23507 }], "highlight": "highest" }` |
| Line chart | `{ "lineChart": "Sales", "categories": ["Q1", "Q2"], "lines": [{ "name": "North", "values": [12, 18] }] }` |
| Donut chart | `{ "donutChart": "Sales", "slices": [{ "name": "North", "value": 12 }, { "name": "South", "value": 18 }] }` |
| Markdown | `{ "markdown": "Some **bold** and a [link](https://pdfjet.com)." }` |
| Columns | `{ "columns": [{ "width": 2, "content": [] }, { "width": 1, "content": [] }] }` |
| Page break | `{ "pageBreak": true }` |

- **Text** is a string, or a list of runs, each of its own look:
  `[{ "text": "Total: ", "bold": true }, { "text": "$1,706.87" }]`. A run
  takes `bold`, `weight` (100 to 900), `width` (percent, Plex Sans 85 to
  100), `italic`, `strikethrough`, `font`, `size`, `color`
  (`"#1a2b3c"`), `link` (underlined) and `language`; a paragraph or a heading takes the same, for all its runs,
  and `align` (`left`, `center`, `right`, `justify`). A paragraph's
  `maxLines` cuts its text with "…" to that many lines (a label, a caption).
- **A list** after an item, in the list, is that item's own list. A
  numbered list starts at 1, or at its `start`; `itemSpace` sets the points
  between its items, or `styles.list.itemSpace` those of every list.
- **Tables:** the header is required, for screen readers. The column
  widths are shares, `[{ "width": 6 }, { "width": 1, "align": "right" }]`,
  or fitted to the text when none is given; a column's `background`
  shades its rows (a calendar's weekend). The footer rows hold the
  totals; a long table goes on over pages, its header repeated.
  `"rowHeight"` sets the least height of the rows in points, or `"fill"`
  shares the rest of the page among them (room to write in).
- **Large tables,** `"large": true`, for thousands of rows: each cell one
  line of plain text, numbers aligned right, the columns fitted to their
  text and the table set smaller (down to 8 points) to fit the page, its
  last columns and any field too wide cut with "…". Several times faster
  and smaller than a table of wrapped cells; no footer rows, runs or
  column alignment.
- **Images and barcodes** need `alt`, what they show or hold, or, for an
  image that only decorates, `"decorative": true`. `"fit": "page"` makes
  an image as large as the rest of the page allows, in the middle of it;
  with `"turnPage": true` its page is turned to landscape for a wide image
  (a photo album, scans).
- **Barcodes:** `qr`, `code128`, `ean13` and `upca`. An EAN-13 or UPC-A
  takes its digits with or without the check digit, which is checked. A
  QR code's `errorCorrection` is `"L"`, `"M"` (the default), `"Q"` or `"H"`.
- **Bar charts** compare a few values, 1 to 50: horizontal bars on a light
  panel, a name at the left of each bar and its value at its end, no axis,
  grid or legend; each bar as long as its share of the largest value. The
  title is the `barChart`; `subtitle` goes under it (the unit). `highlight`
  draws one bar navy, its name and value bold: `"lowest"`, `"highest"` or
  its index. `reference: { "value": 50, "label": "Target" }` draws a dashed
  line across the bars. `fractionDigits` writes every value with as many
  digits after the point. A screen reader hears its title and values, or
  its `alt`. Not in a header or a footer; put a table of the same numbers
  beside it, for the record.
- **Line charts** draw 1 to 10 lines over the `categories` (years,
  months), left to right, on a light panel with a light grid; each line
  labeled at its right end with its name and its last value, so there is
  no legend. The title is the `lineChart`; each line is `{ "name", "values" }`,
  a value for each category, `null` for a gap. `highlight` draws one line
  navy, over the others, its label bold; `markers` puts a dot at each
  value, `valueLabels` writes each value by its point, `areaFilled` fills
  under the lines. `xAxisTitle` and `yAxisTitle` name the axes;
  `yAxisRange: [0, 100]` sets the vertical axis, else it is the values'
  range rounded to steps, and a value outside it is cut at the edge and
  counted under the plot. `height` is three quarters of the width unless
  given. A screen reader hears each line's first, last and highest value,
  or its `alt`. Not in a header or a footer.
- **Donut charts** show the shares of a whole, 1 to 20 slices clockwise
  from the top. The title is the `donutChart`; each slice is
  `{ "name", "value" }`, its value in any unit: the chart works out the
  percentages, and they add up to 100. A slice takes the next of the
  chart's own colors unless it has a `color`. Its name is beside the
  circle; `"legend": true` puts the names and the percentages under it, for
  many slices or small ones. `centerText` is written in the hole (the
  total); `hole` is its share of the circle, 0.6 unless given, and 0 makes
  a pie chart. `diameter` is the circle's, half the width it is in unless
  given, and less where the names have no room beside it. A screen reader
  hears each slice's name and percentage, or its `alt`. Not in a header or
  a footer.
- **Columns** put elements side by side, as a letterhead or an address
  beside the dates, or small tables (a year's months); a row of columns
  stays on one page.

### Styles

`styles` sets the look of the whole document: `body`, `heading1` to
`heading6`, `list`, `table`, `link`, `header` and `footer`, each with
`font`, `size`, `color`, `bold`, `weight`, `width`, `italic`, and `lineHeight` (a multiple of
the size) and `spaceAfter` (points). A table's style also takes
`headerBackground`, `lines` and `stripe` colors, and the header row's own
`headerSize` and `headerAlign`; `columns` takes the `spaceAfter` of every
row of columns. An element's own properties win over its style.

### Images and fonts

Images and your own fonts are given beside the document, by the names it
uses:

```ts
const bytes = await pdf(document, {
  images: { logo: await readFile("logo.svg") },
  fonts: {
    brand: { regular: await readFile("Brand-Regular.otf"), bold: await readFile("Brand-Bold.otf") },
    jp: await readFile("IBMPlexSansJP-Regular.otf"),
  },
});
```

A font is used by its name, `"font": "brand"`; `bold` and `italic` pick
its faces, `regular`, `bold`, `italic` and `boldItalic`. Fonts are
embedded as a subset of the characters drawn.

Built into the module are `"Plex Sans"` (the default), upright and italic,
and `"Cascadia Mono"` upright, which Markdown's code is drawn in, as
variable fonts: `"weight"` is any weight from 100 to 700 (Cascadia Mono
from 200), `"width"` any width of Plex Sans from 85 (condensed) to 100,
and `bold` is 700. A weight or width past a font's own is its nearest.
`"Plex Serif"` and Cascadia Mono's italics come with the package as files,
to give as any font: the module stays smaller for the many documents that
never use them. A font you give has the faces you give: its `bold` face is
used from weight 600.

```ts
const serif = (face: string) => readFile(new URL(import.meta.resolve(`@pdfjet/core/fonts/IBMPlexSerif-${face}.otf`)));
const bytes = await pdf(document, {
  fonts: { "Plex Serif": { regular: await serif("Regular"), bold: await serif("Bold"),
                           italic: await serif("Italic"), boldItalic: await serif("BoldItalic") } },
});
```

A font given by the name of a built-in one is used in its place.

**Variable fonts,** a .ttf with fvar and gvar tables or a .otf of CFF2
outlines, such as Source Serif 4, are drawn at any weight between their
named ones: a face is `{ variable: bytes, axes: { wght: 350 } }`, and PDFjet
makes the static font a PDF can hold. An axis not given keeps its default;
a value outside an axis's range is taken as its nearest end. The instances
are kept for the next documents, up to 4 MB of them, or the size
`setVariableFontCacheSize(bytes)` sets; give the same bytes each time.

```ts
const serif = await readFile("SourceSerif4-Variable.otf");
const bytes = await pdf(document, {
  fonts: { book: { regular: { variable: serif, axes: { wght: 375 } },
                   bold: { variable: serif, axes: { wght: 600 } } } },
});
```

**Which fonts draw which text.** Plex Sans, Plex Serif and Cascadia Mono
draw Latin, Greek and Cyrillic. Hebrew, Arabic, Chinese, Japanese, Korean
and other scripts need a font of your own that has them, such as IBM Plex
Sans Hebrew, IBM Plex Sans Arabic or IBM Plex Sans JP (the .otf files of
github.com/IBM/plex), or a Noto font. A character the font does not have
is drawn as an empty box, and `pdf()` does not say so: look at the first
PDF of a new language. Give the font for the whole document in `styles`,
or for a paragraph or a run as its `font`:

```ts
const hebrew = { regular: await readFile("IBMPlexSansHebrew-Regular.otf"),
                 bold: await readFile("IBMPlexSansHebrew-Bold.otf") };
const bytes = await pdf({
  title: "דוח שנתי",
  language: "he",
  styles: { body: { font: "hebrew" }, heading1: { font: "hebrew" }, table: { font: "hebrew" } },
  content: [{ heading: "דוח שנתי", level: 1 }, { paragraph: "המכירות גדלו ב-12% בשנת 2026." }],
}, { fonts: { hebrew } });
```

A font has the letters it was made for: Plex Sans Hebrew has Latin and
Hebrew, but no Greek, so a Greek paragraph in that document takes
`"font": "Plex Sans"`.

Images are SVG, PNG of every kind, JPEG in gray or RGB of up to 250
million pixels, BMP that is not compressed, and WebP: lossy, lossless, with
alpha, and the first frame of an animation. A CMYK JPEG is refused, since the
PDFs are PDF/A in sRGB: save it as RGB. A lossy WebP is embedded without loss,
so a photo makes a smaller PDF as a JPEG.

The pictures inside an SVG are drawn when they are in the file itself, as
`data:` URLs: PNG, BMP and WebP of up to 5 million pixels in all, JPEG in gray or
RGB, and another SVG; a JPEG in CMYK is left out. PDFjet does not open the files
and addresses an SVG names.

The shadows and blurs of an SVG, a `<filter>` or the `drop-shadow()` and
`blur()` of a `filter` property, are drawn as small pictures, once in the PDF
for all that are the same; the shapes stay sharp. The text of a `<textPath>`
follows its path, and stays text.

The changes of color of an SVG, the `grayscale()`, `sepia()`, `saturate()`,
`invert()`, `brightness()`, `contrast()` and `hue-rotate()` of a `filter`
property and the `<feColorMatrix>` and `<feComponentTransfer>` of a `<filter>`,
change the colors of its shapes, texts and pictures: the shapes stay shapes, the
text stays text, and a JPEG stays in the PDF as it is.

The other steps of a `<filter>`, such as `<feTurbulence>`,
`<feDiffuseLighting>` and `<feDisplacementMap>`, make a picture of what the
element draws, of 72 to 360 pixels to the inch. A JPEG is not drawn in such a
picture: an element that needs one there is drawn without its filter.

The blend modes of an SVG, the `mix-blend-mode` of a style and the `mode` of an
`<feBlend>`, mix an element with what is under it in the image, not with what
is on the page under the image. `plus-lighter` is not drawn.

**Many documents with the same fonts and images,** a server's invoices or
a batch of letters: prepare them once, and give what `prepareFont` and
`prepareImage` return in place of the bytes. A prepared font is copied
into the engine and parsed once, not for each document; a prepared PNG,
JPEG, BMP or WebP is decoded and compressed once, at the first document that
draws it (an SVG is still read by each). Each PDF is the same as with the
bytes, and still embeds only the characters it draws. On a one-page
invoice with a PNG logo this makes the PDF about twice as fast.

```ts
import { readFile, writeFile } from "node:fs/promises";
import { type Document, pdf, prepareFont, prepareImage } from "@pdfjet/core";

const logo = prepareImage(await readFile("logo.png"));
const brand = { regular: prepareFont(await readFile("Brand-Regular.otf")),
                bold: prepareFont(await readFile("Brand-Bold.otf")) };
const invoices = [{ number: "1042", total: "4,859.00" }, { number: "1043", total: "312.50" }];
for (const invoice of invoices) {
  const document: Document = {
    title: `Invoice ${invoice.number}`, language: "en-US", styles: { body: { font: "brand" } },
    content: [{ image: "logo", alt: "Brand", width: 112 }, { paragraph: `Total: ${invoice.total}` }],
  };
  await writeFile(`invoice-${invoice.number}.pdf`, await pdf(document, { images: { logo }, fonts: { brand } }));
}
```

The bytes are copied when prepared, so a change to them after does not
show; what was prepared is let go when nothing uses it any more.

### Attached files

A PDF/A-3 document can carry files: the data behind a table, the XML of an
invoice. Give their bytes beside the document, as images:

```ts
const bytes = await pdf({
  title: "Sales, first quarter",
  language: "en-CA",
  attachments: [{ file: "csv", name: "sales.csv", relationship: "Data", description: "The figures, as CSV" }],
  content: [{ paragraph: "The figures are attached as sales.csv." }],
}, { files: { csv: await readFile("sales.csv") } });
```

`relationship` is `Source`, `Data`, `Alternative`, `Supplement` or
`Unspecified` (the default); `mediaType` is found from the name unless
given.

### Right to left

A paragraph, heading, list item or table cell whose first letter is Hebrew
or Arabic, drawn in a font that has them (see "Which fonts draw which
text"), is right to left: aligned to the right, its numbers and Latin
words left to right in it. A document whose `language` is Hebrew, Arabic,
Persian, Urdu or Yiddish also puts the first column of its tables, and of
its rows of columns, on the right. Screen readers and copies get the text
in the order it was written.

An invoice in Arabic, in IBM Plex Sans Arabic (`IBMPlexSansArabic-Regular.otf`
and `-Bold.otf` of github.com/IBM/plex), its table's first column on the
right, its amounts and the Latin name in the lines left to right. In
Arabic text, numbers are joined by a slash, a comma or a point, as
2026/12/01: by the Unicode rules of right to left text, which every viewer
follows, a hyphen between numbers after Arabic letters parts them, and
2026-12-01 reads 01-12-2026.

```ts
import { pdf, type Document } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

const arabic = {
  regular: await readFile("IBMPlexSansArabic-Regular.otf"),
  bold: await readFile("IBMPlexSansArabic-Bold.otf"),
};

const document: Document = {
  title: "فاتورة رقم 2026/17",
  language: "ar",
  page: { size: "A4" },
  styles: {
    body: { font: "arabic" },
    heading1: { font: "arabic" },
    table: { font: "arabic" },
    footer: { font: "arabic" },
  },
  footer: [{ paragraph: "صفحة {page} من {pages}", align: "center", size: 8 }],
  content: [
    { heading: "فاتورة رقم 2026/17", level: 1 },
    { paragraph: "التاريخ: 2026/12/01\nالعميل: شركة النور للتجارة، دبي" },
    { table: {
      columns: [{ width: 5 }, { width: 1 }, { width: 2 }],
      header: ["البند", "الكمية", "المبلغ (درهم)"],
      rows: [
        ["تصميم نماذج PDFjet Forms", "2", "1,500.00"],
        ["تدريب الموظفين", "6", "900.00"],
      ],
      footer: [["", [{ text: "المجموع", bold: true }], [{ text: "2,400.00", bold: true }]]],
    } },
    { paragraph: "يرجى الدفع خلال 30 يوما. شكرا لتعاملكم معنا." },
  ],
};

await writeFile("invoice-ar.pdf", await pdf(document, { fonts: { arabic } }));
```

### Many pages from data: certificates

One document, a page for each person of a list: the pages are the same
elements, made by a function, a page break between them. Here in
landscape, in Plex Serif, which comes with the package as files, each
certificate with a QR code that leads to its record:

```ts
import { pdf, type Document, type Element } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

const serif = (face: string) => readFile(new URL(import.meta.resolve(`@pdfjet/core/fonts/IBMPlexSerif-${face}.otf`)));

const course = { name: "Accessible PDF Forms, a Workshop", date: "December 3, 2026", hours: 6 };
const people = [
  { id: "C-2026-0141", name: "Amélie Fournier" },
  { id: "C-2026-0142", name: "Daniel Okafor" },
  { id: "C-2026-0143", name: "Sofía Hernández" },
];

const certificate = (person: { id: string; name: string }): Element[] => [
  { paragraph: "Certificate of Completion", align: "center", size: 14, color: "#2b5ea7" },
  { heading: person.name, level: 1, align: "center", size: 36 },
  { paragraph: [
      { text: "has completed " },
      { text: course.name, italic: true },
      { text: `, ${course.hours} hours, on ${course.date}.` },
    ], align: "center", size: 14 },
  { columns: [
    { width: 3, content: [
      { paragraph: "Jane Smith\nInstructor, Acme Training", size: 10 },
    ] },
    { width: 1, content: [
      { barcode: `https://acme.example/certificates/${person.id}`, type: "qr", width: 64, align: "right",
        alt: `Link to the record of certificate ${person.id}` },
      { paragraph: person.id, align: "right", size: 8 },
    ] },
  ] },
];

const document: Document = {
  title: `Certificates: ${course.name}`,
  language: "en-US",
  page: { size: "Letter", orientation: "landscape", margins: [150, 108, 72, 108] },
  styles: {
    body: { font: "Plex Serif", spaceAfter: 40 },
    heading1: { font: "Plex Serif", spaceAfter: 28 },
  },
  content: people.flatMap((person, i): Element[] =>
    i === 0 ? certificate(person) : [{ pageBreak: true }, ...certificate(person)]),
};

const bytes = await pdf(document, {
  fonts: { "Plex Serif": { regular: await serif("Regular"), bold: await serif("Bold"),
                           italic: await serif("Italic"), boldItalic: await serif("BoldItalic") } },
});
await writeFile("certificates.pdf", bytes);
```

A list of a thousand people is a document of a thousand pages, made the
same way; or a document for each, in a loop of `pdf()`.

## When a document is wrong

`pdf()` throws a `PdfjetError` that says what to change and where:

```
content[2].table.rows[1]: 3 cells, and a header of 4
content[0].columns[0].content[0]: an image needs its alt, or "decorative": true
content[5]: the check digit of 4006381333932 is 1, not 2
```

Should the engine itself stop on something given, a fault of PDFjet's
(a WebAssembly trap), `pdf()` throws a `PdfjetError` that says so and
asks for the input at support@pdfjet.com; the engine is started again, and
the next `pdf()` works.

The JSON Schema of the document, for editors and validators, comes with
the package as `@pdfjet/core/pdfjet.schema.json`, and so do its TypeScript
types.

Please note: text that needs a shaping engine, such as Hindi, Bengali,
Tamil and Khmer, is not drawn yet; `pdf()` says so. All other languages
work. A right to left paragraph is not justified: `"justify"` aligns it
to the right.

## Examples

The samples of this README, and those of `llms.txt` beside it (an invoice,
a report with a logo, Markdown and a table, and a refusal read), are whole
programs to start from.

## License

MIT, in LICENSE. The fonts inside pdfjet.wasm are under the SIL Open Font
License 1.1, in FONTS.txt; the Rust crates built into it are under their
own licenses (MIT, Apache-2.0 and Zlib), whose texts and notices are in
THIRD-PARTY-NOTICES.txt.
