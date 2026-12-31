import { DocumentBuilder, bold } from "@pdfjet/core";
import { readFile, writeFile } from "node:fs/promises";

// The orders and the revenue (in dollars) of each month, by region
const regions = ["Atlantic", "Quebec", "Ontario", "Prairies", "British Columbia", "North"];
const sales: [string, [number, number][]][] = [
  ["Jan 2026", [[135, 6210], [399, 17556], [180, 7740], [252, 12348], [264, 11616], [231, 9702]]],
  ["Feb 2026", [[156, 6864], [129, 5676], [201, 8241], [273, 12831], [285, 11970], [252, 12348]]],
  ["Mar 2026", [[177, 7434], [150, 6300], [222, 10656], [294, 13230], [306, 14994], [273, 12831]]],
  ["Apr 2026", [[198, 9702], [171, 8379], [243, 11178], [315, 13545], [327, 15369], [294, 13230]]],
  ["May 2026", [[219, 10293], [192, 9024], [264, 11616], [336, 13776], [348, 15660], [315, 13545]]],
  ["Jun 2026", [[240, 10800], [213, 9585], [285, 11970], [357, 17136], [369, 15867], [336, 13776]]],
  ["Jul 2026", [[261, 11223], [234, 10062], [306, 14994], [378, 17388], [390, 15990], [357, 17136]]],
  ["Aug 2026", [[282, 11562], [255, 10455], [327, 15369], [399, 17556], [120, 4920], [378, 17388]]],
  ["Sep 2026", [[303, 14544], [276, 13248], [348, 15660], [129, 5676], [141, 6768], [399, 17556]]],
  ["Oct 2026", [[324, 14904], [297, 13662], [369, 15867], [150, 6300], [162, 7452], [129, 5676]]],
  ["Nov 2026", [[345, 15180], [318, 13992], [390, 15990], [171, 8379], [183, 8052], [150, 6300]]],
];

const number = (n: number) => n.toLocaleString("en-US");
const money = (n: number) => n.toLocaleString("en-US", { style: "currency", currency: "USD" });

const doc = new DocumentBuilder({
  title: "Sales report, January to November 2026",
  language: "en-CA",
  page: { size: "Letter", margins: [72, 54, 72, 54] },
  styles: {
    body: { font: "Plex Sans", size: 10.5, lineHeight: 1.45 },
    heading1: { font: "Plex Sans", size: 24, color: "#1f3a5f" },
    heading2: { font: "Plex Sans", color: "#1f3a5f" },
    table: { size: 9, headerBackground: "#eef2f7", lines: "#c8d0da", stripe: "#f7f9fb" },
    header: { size: 8, color: "#666666" },
    footer: { size: 8, color: "#666666" },
  },
});
const header = doc.header.columns();
header.column().paragraph("Acme Consulting · Sales report");
header.column().paragraph("January to November 2026", { align: "right" });
doc.footer.paragraph("Page {page} of {pages}", { align: "center" });

doc.image(await readFile("logo.svg"), { alt: "Acme Consulting", width: 170 });
doc.heading("Sales report, January to November 2026");
doc.paragraph(
  "This report sums up the orders and the revenue of the eleven months by region. The figures are " +
  "invented for this example: they show what PDFjet's JSON draws, a document of headings, " +
  "paragraphs, a list, Markdown and a table that runs over several pages, its header repeated on " +
  "each, tagged for screen readers as PDF/UA-1 and archived as PDF/A-3a.");

doc.heading("Highlights", 2);
doc.list([
  "Ontario led every month, with a third of all orders.",
  ["Revenue grew ", bold("18%"), " over the same months of 2025."],
  "The North doubled its orders after the new courier contract in June:",
  ["Whitehorse and Yellowknife from June", "Iqaluit from September"],
]);

doc.heading("Method", 2);
doc.markdown(`Orders are counted **when paid**, not when placed, so a refund in a later month lowers that
month. Revenue is in *Canadian dollars*, before tax.

> The numbers of November are those of the first 30 days, closed on December 1.

The figures come from the order system's export:

\`\`\`
orders export --from 2026-01-01 --to 2026-11-30 --by region
\`\`\``);

doc.heading("Orders and revenue by month and region", 2);
const table = doc.table(["Month", "Region", "Orders", "Revenue"],
  { widths: [2, 3, 2, 3], align: [undefined, undefined, "right", "right"] });
let orders = 0;
let revenue = 0;
for (const [month, byRegion] of sales) {
  byRegion.forEach(([o, r], i) => {
    table.row(month, regions[i], number(o), money(r));
    orders += o;
    revenue += r;
  });
}
table.footer("Total", "", number(orders), money(revenue));

doc.heading("Next steps", 2);
doc.paragraph(
  "The December figures close on January 4, 2027, with the year's report a week after. Questions go" +
  " to reports@acme.example.");

await writeFile("report.pdf", await doc.pdf());
