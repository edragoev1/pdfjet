import { DocumentBuilder } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const doc = new DocumentBuilder({ title: "Barcodes", language: "en-US" });
doc.heading("Barcodes");

doc.paragraph("EAN-13, 12 digits:");
doc.barcode("400638133393", "ean13", { alt: "EAN-13 barcode 4006381333931" });

doc.paragraph("UPC-A, 12 digits with the check digit:");
doc.barcode("036000291452", "upca", { alt: "UPC-A barcode 036000291452" });

doc.paragraph("Code 128, letters and digits:");
doc.barcode("PDFjet-1042/2026", "code128", { alt: "Code 128 barcode PDFjet-1042/2026" });

doc.paragraph("Code 128, digits (code set C), 200 points wide, aligned right:");
doc.barcode("0123456789012345", "code128",
  { alt: "Code 128 barcode 0123456789012345", width: 200, align: "right" });

const row = doc.columns();
row.column().paragraph("In a column, centered:");
row.column().barcode("Ünïcödé Latin-1", "code128", { alt: "Code 128 barcode", align: "center" });

await writeFile("barcodes.pdf", await doc.pdf());
