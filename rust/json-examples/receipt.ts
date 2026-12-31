import { DocumentBuilder, bold, italic, link } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const receipt = {
  number: "2026-1201-0042",
  time: "December 1, 2026, 8:42 a.m. · Till 2",
  items: [
    { name: "Oat latte, large", qty: 2, amount: 1150 },
    { name: "Blueberry scone", qty: 1, amount: 425 },
    { name: "Sourdough loaf ", note: "(day-old, 30% off)", qty: 1, amount: 560 },
  ],
  taxRate: 15,
  paid: "Paid by Visa ending 4421 · Approval 083517",
};

const money = (cents: number) =>
  (cents / 100).toLocaleString("en-US", { style: "currency", currency: "USD" });

const doc = new DocumentBuilder({
  title: `Receipt ${receipt.number}`,
  language: "en-CA",
  page: { size: "A5", margins: [36, 36, 36, 36] },
  styles: {
    body: { size: 9.5 },
    heading1: { size: 16 },
    table: { size: 9.5, headerBackground: "#f2f2f2", lines: "#d0d0d0", spaceAfter: 14 },
  },
});
doc.footer.paragraph("Northern Lights Café · 18 Water Street, Halifax NS · Thank you!",
  { align: "center", size: 7.5, color: "#666666" });

doc.heading("Northern Lights Café", 1, { align: "center" });
doc.paragraph(`Receipt ${receipt.number}\n${receipt.time}`, { align: "center" });

const table = doc.table(["Item", "Qty", "Amount"], { widths: [6, 1, 2], align: [undefined, "right", "right"] });
let subtotal = 0;
for (const item of receipt.items) {
  table.row(item.note ? [item.name, italic(item.note)] : item.name, item.qty, money(item.amount));
  subtotal += item.amount;
}
const tax = Math.round((subtotal * receipt.taxRate) / 100);
table.footer("Subtotal", "", money(subtotal));
table.footer(`HST ${receipt.taxRate}%`, "", money(tax));
table.footer(bold("Total"), "", bold(money(subtotal + tax)));

doc.paragraph(receipt.paid);
doc.barcode(receipt.number, "code128",
  { alt: `Barcode of the receipt number, ${receipt.number}`, align: "center" });
doc.paragraph(["Returns within 30 days with this receipt. ",
  link("northernlights.example/returns", "https://northernlights.example/returns")],
  { align: "center", size: 8 });

await writeFile("receipt.pdf", await doc.pdf());
