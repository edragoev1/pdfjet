import { DocumentBuilder } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const sales = [
  { region: "North", amount: 23507 },
  { region: "South", amount: 18250 },
  { region: "East", amount: 9800 },
  { region: "West", amount: 31020 },
];
const dollars = (n: number) => "$" + n.toLocaleString("en-US");

const doc = new DocumentBuilder({ title: "Sales by region, third quarter 2026", language: "en-US" });
doc.heading("Sales by region");
doc.paragraph("The third quarter of 2026. West sold the most; East is below the target of $20,000.");

const chart = doc.barChart("Sales by region", {
  subtitle: "third quarter 2026, dollars",
  highlight: "highest",
  reference: { value: 20000, label: "Target" },
});
for (const s of sales) chart.bar(s.region, s.amount);

const table = doc.table(["Region", "Sales"], { widths: [3, 1], align: [undefined, "right"] });
for (const s of sales) table.row(s.region, dollars(s.amount));
table.footer("Total", dollars(sales.reduce((sum, s) => sum + s.amount, 0)));

await writeFile("bar-chart.pdf", await doc.pdf());
