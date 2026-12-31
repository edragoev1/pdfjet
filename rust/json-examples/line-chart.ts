import { DocumentBuilder } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const online = [12.5, 13.1, 14.8, 15.2, 17.9, 18.4, 19.6, 22.3, 23.1, 24.8, 29.5, 34.2];
const stores = [21.4, 20.8, 22.1, 21.7, 22.5, 23.0, 21.2, 20.9, 21.8, 22.4, 25.1, 28.7];

const doc = new DocumentBuilder({ title: "Sales by month, 2026", language: "en-US" });
doc.heading("Sales by month");
doc.paragraph("Online sales passed the stores' in August, and kept growing to the end of the year.");

doc
  .lineChart("Sales by month, 2026", {
    subtitle: "thousands of dollars",
    categories: months,
    highlight: 0,
    markers: true,
    yAxisTitle: "Sales",
  })
  .line("Online", online)
  .line("Stores", stores);

await writeFile("line-chart.pdf", await doc.pdf());
