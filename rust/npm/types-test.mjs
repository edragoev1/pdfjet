// types-test.mjs: index.d.ts checked by tsc. Each document of
// ../../json-examples typed as a Document, as a user writes it in
// TypeScript, must compile, and so must the options of sign(); each case of
// WRONG and WRONG_SIGN must not.
//
//   node types-test.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const examples = path.join(here, "../json-examples");
const tsc = process.env.TSC ?? path.join(here, "node_modules/.bin/tsc");
if (!fs.existsSync(tsc)) {
    console.error(`no TypeScript at ${tsc}: run npm install in npm/ first, or set TSC`);
    process.exit(1);
}
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-types-"));
fs.copyFileSync(path.join(here, "index.d.ts"), path.join(work, "index.d.ts"));

const head = `import { pdf, type Document } from "./index.js";\n`;
let ts = head;
for (const f of fs.readdirSync(examples).filter((f) => f.endsWith(".json"))) {
    ts += `export const ${f.slice(0, -5).replace(/\W/g, "_")}: Document = ${fs.readFileSync(path.join(examples, f), "utf8")};\n`;
}
// Lists numbered from their start, apart by their itemSpace
ts += `export const calendar: Document = { title: "t", language: "en", styles: { table: { headerSize: 11, headerAlign: "center" }, columns: { spaceAfter: 22 } }, content: [{ columns: [{ content: [{ table: { header: ["a"], rows: [["1"]], columns: [{ width: 1, background: "#f3f5f8" }], rowHeight: 16 } }] }, { content: [{ table: { header: ["b"], rows: [["2"]], rowHeight: 16 } }] }] }, { table: { header: ["c"], rows: [["3"]], rowHeight: "fill" } }, { pageBreak: true, page: { size: "Tabloid", orientation: "landscape" } }, { image: "x", alt: "x", fit: "page", turnPage: true }, { barcode: "x", type: "qr", alt: "x", errorCorrection: "H" }, { paragraph: "x", maxLines: 1 }, { table: { header: ["d"], rows: [["4"]], large: true } }] };\n`;
ts += `export const ligatures: Document = { title: "t", language: "en", ligatures: true, content: [{ paragraph: "fi" }] };\n`;
ts += `import { prepareFont, prepareImage } from "./index.js";\nexport const prepared = pdf({ title: "t", language: "en", content: [] }, { images: { logo: prepareImage(new Uint8Array(1)) }, fonts: { f: prepareFont(new Uint8Array(1)), g: { bold: prepareFont(new Uint8Array(1)) } } });\n`;
ts += `export const kerning: Document = { title: "t", language: "en", kerning: true, content: [{ paragraph: "AV" }] };\n`;
ts += `export const lists: Document = { title: "t", language: "en", styles: { list: { itemSpace: 6 } }, content: [{ list: ["a"], numbered: true, start: 4 }, { list: ["b"], itemSpace: 12 }] };\n`;
ts += `export const p: Promise<Uint8Array<ArrayBuffer>> = pdf("{}", { images: { logo: new Uint8Array(1) }, fonts: { a: new Uint8Array(1), b: { bold: new ArrayBuffer(1) } } });\n`;
// Signing: a key, a signer of a key service, each level, the validation data
ts += `import { sign, type SignOptions } from "./index.js";\n`;
ts += `export const s1: Promise<Uint8Array<ArrayBuffer>> = sign(new Uint8Array(1), { certificates: "pem", key: "pem", reason: "r", location: "l", contactInfo: "c", field: "F", page: 0, position: [72, 600, 200, 50], signingTime: new Date(), digest: "SHA-384" });\n`;
ts += `export const s2: SignOptions = { certificates: [new Uint8Array(1), "pem"], signer: async (data, hash) => new Uint8Array(hash === "SHA-256" ? data.length : 0), rsaPss: true, timeStamp: { url: "https://tsa.example", username: "u", password: "p", timeout: 0 }, level: "B-LTA", validation: { certificates: "pem", ocspResponses: [new Uint8Array(1)], crls: [new ArrayBuffer(1)], fetching: false, timeout: 1000 } };\n`;
ts += `export const s3: Promise<Uint8Array<ArrayBuffer>> = pdf("{}", { sign: { certificates: "pem", key: "pem", timeStamp: async (request) => request, level: "B-T" } });\n`;

const base = `{ title: "t", language: "en", content: [`;
const WRONG = {
    "no-title": `{ language: "en", content: [{ paragraph: "x" }] }`,
    "no-language": `{ title: "t", content: [{ paragraph: "x" }] }`,
    "image-without-alt": `${base}{ image: "logo" }] }`,
    "alt-and-decorative": `${base}{ image: "logo", alt: "a", decorative: true }] }`,
    "barcode-without-alt": `${base}{ barcode: "x", type: "qr" }] }`,
    "barcode-type": `${base}{ barcode: "x", type: "code39", alt: "a" }] }`,
    "table-without-header": `${base}{ table: { rows: [] } }] }`,
    "widths-mixed": `${base}{ table: { columns: [{ width: 1 }, {}], header: ["a", "b"], rows: [] } }] }`,
    "page-break-in-column": `${base}{ columns: [{ content: [{ pageBreak: true }] }, { content: [] }] }] }`,
    "level-7": `${base}{ heading: "h", level: 7 }] }`,
    "ligatures-not-boolean": `{ title: "t", language: "en", ligatures: "yes", content: [{ paragraph: "x" }] }`,
    "kerning-not-boolean": `{ title: "t", language: "en", kerning: "no", content: [{ paragraph: "x" }] }`,
    "page-size": `{ title: "t", language: "en", page: { size: "B5" }, content: [{ paragraph: "x" }] }`,
    "underline": `${base}{ paragraph: [{ text: "x", underline: true }] }] }`,
    "style-name": `{ title: "t", language: "en", styles: { caption: {} }, content: [{ paragraph: "x" }] }`,
    "start-not-numbered": `${base}{ list: ["a"], start: 4 }] }`,
    "start-text": `${base}{ list: ["a"], numbered: true, start: "4" }] }`,
    "item-space-in-body": `{ title: "t", language: "en", styles: { body: { itemSpace: 6 } }, content: [{ paragraph: "x" }] }`,
};
const compiles = (name, source) => {
    fs.writeFileSync(path.join(work, `${name}.ts`), source);
    try {
        execFileSync(tsc, ["--noEmit", "--strict", "--target", "es2022", "--module", "nodenext", "--moduleResolution", "nodenext", path.join(work, `${name}.ts`)], { stdio: "pipe" });
        return [true, ""];
    } catch (e) {
        return [false, String(e.stdout)];
    }
};
let failed = 0;
const [ok, why] = compiles("examples", ts);
ok ? console.log("PASS  the examples compile") : (console.log(`FAIL  the examples:\n${why}`), failed++);
// The types in each place they are used, without skipLibCheck: Node's
// alone (no DOM: no WebAssembly, CryptoKey only a value) and the DOM's;
// and the PDF's bytes taken by a Response and a Blob with no cast, which a
// plain Uint8Array is not since TypeScript 5.7 (1.0.5)
const node = ["--types", "node", "--typeRoots", path.join(here, "node_modules/@types")];
const places = {
    "node-without-dom": [["--lib", "es2023", ...node], "export const r = async () => new Response(await p);\n"],
    "dom": [["--lib", "es2023,dom"], "export const r = async () => [new Response(await p), new Blob([await p])];\n"],
};
for (const [name, [flags, use]] of Object.entries(places)) {
    const file = path.join(work, `${name}.ts`);
    fs.writeFileSync(file, `import { pdf } from "./index.js";\nconst p = pdf("{}");\n${use}`);
    try {
        execFileSync(tsc, ["--noEmit", "--strict", "--target", "es2022", "--module", "nodenext", ...flags, file],
            { stdio: "pipe" });
        console.log(`PASS  ${name}: the types compile, the bytes taken as they are`);
    } catch (e) {
        console.log(`FAIL  ${name}:\n${String(e.stdout)}`);
        failed++;
    }
}
for (const [name, doc] of Object.entries(WRONG)) {
    const [ok] = compiles(name, `${head}export const d: Document = ${doc};\n`);
    ok ? (console.log(`FAIL  ${name}: compiles`), failed++) : console.log(`PASS  ${name}: a type error`);
}
const WRONG_SIGN = {
    "sign-level": `{ certificates: "pem", key: "pem", level: "B-LTV" }`,
    "sign-digest": `{ certificates: "pem", key: "pem", digest: "SHA-1" }`,
    "sign-without-certificates": `{ key: "pem" }`,
    "sign-position": `{ certificates: "pem", key: "pem", page: 0, position: [1, 2, 3] }`,
    "sign-signing-time": `{ certificates: "pem", key: "pem", signingTime: "2026-12-07" }`,
    "sign-validation": `{ certificates: "pem", key: "pem", validation: { ocsp: [] } }`,
};
for (const [name, options] of Object.entries(WRONG_SIGN)) {
    const [ok] = compiles(name, `import type { SignOptions } from "./index.js";\nexport const s: SignOptions = ${options};\n`);
    ok ? (console.log(`FAIL  ${name}: compiles`), failed++) : console.log(`PASS  ${name}: a type error`);
}
// The builder: the invoice of the README compiles; what a Document refuses,
// the builder refuses too, and a header, a footer or a column offers only
// what it may hold
const builderHead = `import { DocumentBuilder, bold, italic, link, color, run, type Document } from "./index.js";
const b = new DocumentBuilder({ title: "t", language: "en" });
const bytes = new Uint8Array(1);
`;
const builder = builderHead + `const money = (n: number) => "$" + n.toFixed(2);
b.header.image(bytes, { alt: "Logo", width: 120 });
b.footer.paragraph("Page {page} of {pages}", { align: "center" }).columns([1, 1]).column().paragraph("x");
b.heading("Invoice").heading(["A ", italic("b")], 2, { color: "#123456" });
b.paragraph(["Date: ", bold("1 May")]).paragraph(color("red", "#c00"), { maxLines: 2 });
const parties = b.columns([1, 1]);
parties.column().heading("From", 2).paragraph("Acme").list(["a", ["b"]]).table(["x"]).row(1);
const t = b.table(["Item", "Qty", "Price"], { widths: [6, 1, 2], align: [undefined, "right", "right"] });
for (const l of [{ name: "x", qty: 1, price: 2 }]) t.row(l.name, l.qty, money(l.price));
t.footer("", bold("Total"), money(2));
b.list(["a", ["b", "c"], [bold("d"), " e"]], { numbered: true, start: 3 });
b.image(bytes, { decorative: true }).barcode("x", "qr", { alt: "Pay", errorCorrection: "H" });
b.markdown("# x").pageBreak({ orientation: "landscape" }).add({ paragraph: "plain" });
const chart = b.barChart("Speed", { subtitle: "seconds", highlight: "lowest", reference: { value: 2, label: "Goal" } });
for (const r of [{ name: "A", time: 1.5 }]) chart.bar(r.name, r.time);
parties.column().barChart("", { fractionDigits: 1, alt: "A and B" }).bar("A", 1).bar("B", 2);
b.add({ barChart: "x", bars: [{ name: "A", value: 1 }], highlight: 0, width: 200, align: "center" });
const sales = b.lineChart("Sales", { subtitle: "k$", categories: ["Q1", "Q2"], highlight: 0, markers: true, yAxisRange: [0, 10] });
for (const r of [{ name: "A", values: [1, null] }]) sales.line(r.name, r.values);
parties.column().lineChart("", { areaFilled: true, valueLabels: true, alt: "A rose" }).line("A", [1, 2]);
b.add({ lineChart: "x", lines: [{ name: "A", values: [1] }], xAxisTitle: "t", yAxisTitle: "v", width: 200, height: 150, align: "center" });
const fruit = b.donutChart("Fruit", { subtitle: "this week", centerText: "100 crates", hole: 0.5, legend: true });
for (const r of [{ name: "A", value: 25 }]) fruit.slice(r.name, r.value);
parties.column().donutChart("", { hole: 0, alt: "Mostly A" }).slice("A", 3).slice("B", 1, "#1a2b3c");
b.add({ donutChart: "x", slices: [{ name: "A", value: 1, color: "#1a2b3c" }], diameter: 200, align: "center" });
b.font("Mine", { regular: bytes, bold: bytes }).attach(bytes, "invoice.xml", { relationship: "Alternative" });
b.paragraph([run("x", { font: "Mine", size: 9 }), link("here", "https://pdfjet.com")]);
export const pdfBytes: Promise<Uint8Array<ArrayBuffer>> = b.pdf();
export const built: { document: Document } = b.build({ images: {} });
export const json: string = JSON.stringify(b);
`;
const [bok, bwhy] = compiles("builder", builder);
bok ? console.log("PASS  the builder compiles") : (console.log(`FAIL  the builder:\n${bwhy}`), failed++);
const WRONG_BUILDER = {
    "builder-no-title": `new DocumentBuilder({ language: "en" });`,
    "builder-image-without-alt": `b.image(bytes, { width: 10 });`,
    "builder-alt-and-decorative": `b.image(bytes, { alt: "a", decorative: true });`,
    "builder-barcode-without-alt": `b.barcode("x", "qr", {});`,
    "builder-level-7": `b.heading("h", 7);`,
    "builder-start-not-numbered": `b.list(["a"], { start: 4 });`,
    "builder-heading-in-header": `b.header.heading("h");`,
    "builder-page-break-in-column": `b.columns().column().pageBreak();`,
    "builder-large-table-in-column": `b.columns().column().table(["a"], { large: true });`,
    "builder-cell-object": `b.table(["a"]).row({ x: 1 });`,
    "builder-bar-chart-in-header": `b.header.barChart("x");`,
    "builder-bar-chart-highlight-word": `b.barChart("x", { highlight: "best" });`,
    "builder-bar-value-string": `b.barChart("x").bar("A", "1");`,
    "builder-bar-chart-without-bars": `b.add({ barChart: "x" });`,
    "builder-line-chart-in-header": `b.header.lineChart("x");`,
    "builder-line-values-strings": `b.lineChart("x").line("A", ["1"]);`,
    "builder-line-chart-highlight-word": `b.lineChart("x", { highlight: "last" });`,
    "builder-line-chart-range-one": `b.lineChart("x", { yAxisRange: [1] });`,
    "builder-line-chart-without-lines": `b.add({ lineChart: "x" });`,
    "builder-donut-chart-in-header": `b.header.donutChart("x");`,
    "builder-slice-value-string": `b.donutChart("x").slice("A", "1");`,
    "builder-donut-chart-legend-word": `b.donutChart("x", { legend: "right" });`,
    "builder-donut-chart-without-slices": `b.add({ donutChart: "x" });`,
};
for (const [name, line] of Object.entries(WRONG_BUILDER)) {
    const [ok] = compiles(name, builderHead + line + "\n");
    ok ? (console.log(`FAIL  ${name}: compiles`), failed++) : console.log(`PASS  ${name}: a type error`);
}
fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? "All pass." : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
