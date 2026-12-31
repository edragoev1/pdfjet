import { DocumentBuilder, italic, link, run } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const doc = new DocumentBuilder({ title: "Links in cells", language: "en-US" });
const table = doc.table(["Item", "Where"], { widths: [1, 2] });
table.row("Receipts", ["See ", link("acme.example/receipts", "https://acme.example/receipts"), " for all."]);
table.row("Terms", [
  "A long note that wraps, with ",
  link("a link that goes over the end of the line to the next one", "https://acme.example/terms"),
  " and after it.",
]);
// A phrase in another language: a screen reader changes its voice for it
table.row("French", run(italic("Merci beaucoup"), { language: "fr-CA" }));
table.row("Whole link", link("acme.example", "https://acme.example"));

await writeFile("table-links.pdf", await doc.pdf());
