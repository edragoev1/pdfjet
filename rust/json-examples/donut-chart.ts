import { DocumentBuilder } from "@pdfjet/core";
import { writeFile } from "node:fs/promises";

const week = { Apples: 25, Oranges: 20, Bananas: 30, Grapes: 15, Lemons: 10 };
const month = { Apples: 130, Bananas: 101, Oranges: 71, Grapes: 42, Lemons: 29, Pears: 21, Plums: 17, Cherries: 9 };

const doc = new DocumentBuilder({ title: "Fruit sold, 2026", language: "en-US" });
doc.heading("Fruit sold");
doc.paragraph("Bananas and apples were more than half of the crates sold this week.");

const thisWeek = doc.donutChart("Fruit sold this week", { subtitle: "share of 100 crates", centerText: "100 crates" });
for (const [name, crates] of Object.entries(week)) thisWeek.slice(name, crates);

doc.paragraph(
  "Over the month more kinds were sold, some of them a few crates only: a legend under the circle has their names.",
);

const thisMonth = doc.donutChart("Fruit sold this month", {
  subtitle: "share of 420 crates",
  centerText: "420 crates",
  legend: true,
});
for (const [name, crates] of Object.entries(month)) thisMonth.slice(name, crates);

await writeFile("donut-chart.pdf", await doc.pdf());
