import { DocumentBuilder } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

const doc = new DocumentBuilder({ title: "Markdown", language: "en-US" });
doc.paragraph("Before the Markdown.");
doc.markdown(`# Release notes

PDFjet's JSON takes **Markdown** too: *emphasis*, \`code\`, and [links](https://pdfjet.com).
A hard line break\\
after a backslash.

## What changed

1. Barcodes: EAN-13, UPC-A and Code 128
2. Links in table cells
   - with their own language
   - and wrapped over lines
3. Spacing styles

- [x] Done
- [ ] Not yet

> A quote, set in, tagged as a block quote.
> It has **two** lines.

---

| Item | Qty | Price |
|:-----|:---:|------:|
| Widget | 2 | $10.00 |
| *Gadget* | 1 | $5.50 |

\`\`\`
fn main() {
    println!("indented");
}
\`\`\`

![The Acme logo](logo)
`);
doc.paragraph("After it.");

// An image of the Markdown is named in it, ![...](logo): its bytes are given by that name
await writeFile("markdown.pdf", await doc.pdf({ images: { logo: await readFile("logo.svg") } }));
