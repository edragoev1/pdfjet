import { DocumentBuilder } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

const csv = await readFile("sales-2026.csv");

const doc = new DocumentBuilder({ title: "Sales, first quarter of 2026", language: "en-CA" });
doc.attach(csv, "sales-2026.csv", { relationship: "Data", description: "The figures of the table, as CSV" });
doc.heading("Sales, first quarter of 2026");
doc.paragraph(
  "The figures of this table are attached to the PDF as a CSV file, sales-2026.csv, for a spreadsheet " +
  "to open: the PDF/A-3 way of carrying data with a document.");

const table = doc.table(["Month", "Orders", "Revenue"], { widths: [2, 1, 2], align: [undefined, "right", "right"] });
table.row("January", 135, "$6,210.00");
table.row("February", 129, "$5,676.00");
table.row("March", 177, "$7,434.00");

await writeFile("attachments.pdf", await doc.pdf());
