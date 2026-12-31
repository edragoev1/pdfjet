import { DocumentBuilder, bold, italic, link } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

// The invoice's data, as a program has it: from a database, a form, an order
const invoice = {
  number: "1042",
  date: "December 1, 2026",
  due: "December 31, 2026",
  customer: "Northwind Traders Ltd.\n45 Harbour Road\nHalifax NS B3H 2Y9\naccounts@northwind.example",
  lines: [
    { description: "Workshop: accessible PDF forms", hours: 6, rate: 12000 },
    { description: "Form templates, design and review", hours: 4, rate: 12000 },
  ],
  expenses: [{ description: "Travel to Halifax ", note: "(receipts attached)", amount: 31050 }],
  taxRate: 13,
  payUrl: "https://acme.example/pay/1042",
};

// Amounts are in cents, so that the tax rounds as it should
const money = (cents: number) =>
  (cents / 100).toLocaleString("en-US", { style: "currency", currency: "USD" });

const doc = new DocumentBuilder({
  title: `Invoice ${invoice.number}`,
  language: "en-US",
  page: { size: "Letter", margins: [54, 54, 54, 54] },
  styles: {
    heading1: { size: 22, color: "#1f3a5f" },
    table: { headerBackground: "#eef2f7", lines: "#c8d0da", spaceAfter: 48 },
    columns: { spaceAfter: 48 },
  },
});
doc.footer.paragraph("Acme Consulting · billing@acme.example · Page {page} of {pages}",
  { align: "center", size: 8, color: "#666666" });

const top = doc.columns([3, 2]);
top.column()
  .image(await readFile("logo.svg"), { alt: "Acme Consulting", width: 170 })
  .paragraph("120 King Street West\nToronto ON M5H 1A1\nbilling@acme.example");
top.column()
  .heading(`Invoice ${invoice.number}`, 1, { align: "right" })
  .paragraph([bold("Date: "), `${invoice.date}\n`, bold("Due: "), invoice.due], { align: "right" });

const parties = doc.columns([3, 2]);
parties.column().heading("Bill to", 2).paragraph(invoice.customer);
parties.column()
  .heading("Terms", 2, { align: "right" })
  .paragraph("Net 30, in Canadian dollars\nHST no. 12345 6789 RT0001", { align: "right" });

const table = doc.table(["Description", "Hours", "Rate", "Amount"],
  { widths: [6, 1, 2, 2], align: [undefined, "right", "right", "right"] });
let subtotal = 0;
for (const line of invoice.lines) {
  table.row(line.description, line.hours, money(line.rate), money(line.hours * line.rate));
  subtotal += line.hours * line.rate;
}
for (const expense of invoice.expenses) {
  table.row([expense.description, italic(expense.note)], "", "", money(expense.amount));
  subtotal += expense.amount;
}
const tax = Math.round((subtotal * invoice.taxRate) / 100);
table.footer("", "", "Subtotal", money(subtotal));
table.footer("", "", `HST ${invoice.taxRate}%`, money(tax));
table.footer("", "", bold("Total (CAD)"), bold(money(subtotal + tax)));

const pay = doc.columns([4, 1]);
pay.column().heading("How to pay", 2).list([
  "Bank transfer to Acme Consulting\naccount 1234567, transit 00012, institution 004",
  ["Or pay online: ", link("acme.example/pay/1042", invoice.payUrl)],
]);
pay.column().barcode(invoice.payUrl, "qr",
  { alt: "QR code: link to pay invoice 1042 online", width: 72, align: "right" });

doc.paragraph("Thank you for your business!", { italic: true });

await writeFile("invoice-1042.pdf", await doc.pdf());
