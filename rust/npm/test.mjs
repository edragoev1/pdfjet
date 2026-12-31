// test.mjs: @pdfjet/core in Node. The invoice of ../../json-examples written
// and checked by veraPDF, as PDF/A-3a and PDF/UA-1; the same PDF as the
// native engine's (json_pdf), its date and ID aside; a user's font, given
// as bytes, with its bold face; fonts as their makers ship them (CID-keyed,
// subroutines, TrueType); and what is refused, refused.
//
//   ./build.sh && node test.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import {
    bold, DocumentBuilder, italic as italicRun, link, pdf, PdfjetError, prepareFont, prepareImage,
    setVariableFontCacheSize,
} from "./index.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const examples = path.join(here, "../json-examples");
// Fonts as their makers ship them (IBM Plex Sans JP, IBM Plex Sans), from
// a folder of PDFJET_WORLD_FONTS; without it those cases are left out
const world = process.env.PDFJET_WORLD_FONTS;
// The Hebrew and Arabic faces of the right to left case, in testdata
const testFonts = path.join(here, "../testdata/fonts");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-npm-"));
let failed = 0;
const pass = (name) => console.log(`PASS  ${name}`);
const fail = (name, why) => {
    console.log(`FAIL  ${name}: ${why}`);
    failed++;
};

function verapdf(name, file) {
    for (const flavour of ["3a", "ua1"]) {
        let out = "";
        try {
            out = execFileSync("verapdf", ["--flavour", flavour, "--format", "text", file], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
        } catch (e) {
            out = e.stdout ?? "";
        }
        out.startsWith("PASS") ? pass(`${name}: veraPDF ${flavour}`) : fail(`${name}: veraPDF ${flavour}`, out.split("\n")[0]);
    }
}

// The date and the document ID made the same, as wasm.mjs does
const same = (bytes) =>
    Buffer.from(bytes)
        .toString("latin1")
        .replace(/\/CreationDate <[0-9a-f]+>/, (m) => m.replace(/<[0-9a-f]+>/, (h) => `<${"0".repeat(h.length - 2)}>`))
        .replace(/\/ModDate <[0-9a-f]+>/g, "/ModDate <0>") // Of an attached file
        .replace(/<xmp:CreateDate>[^<]*</, "<xmp:CreateDate>0<")
        .replace(/uuid:[0-9a-f]{32}/g, `uuid:${"0".repeat(32)}`)
        .replace(/\/ID\[<[0-9a-f]{32}><[0-9a-f]{32}>\]/, "/ID[0]");

// 1. The invoice, against the native engine's
const invoice = fs.readFileSync(path.join(examples, "invoice-1042.json"), "utf8");
const logo = fs.readFileSync(path.join(examples, "logo.svg"));
const bytes = await pdf(invoice, { images: { logo } });
const file = path.join(work, "invoice-1042.pdf");
fs.writeFileSync(file, bytes);
verapdf("invoice-1042", file);
const native = path.join(work, "native.pdf");
execFileSync("cargo", ["run", "-q", "--release", "--example", "json_pdf", path.join(examples, "invoice-1042.json"), native], { cwd: path.join(here, "..") });
same(bytes) === same(fs.readFileSync(native)) ? pass("invoice-1042: the native engine's PDF") : fail("invoice-1042", "not the native engine's PDF");

// 2. The document as an object, a user's font with its bold face
const fonts = path.join(here, "../fonts");
const serif = {
    regular: fs.readFileSync(path.join(fonts, "IBMPlexSerif/IBMPlexSerif-Regular.otf")),
    bold: fs.readFileSync(path.join(fonts, "IBMPlexSerif/IBMPlexSerif-Bold.otf")),
};
const doc = {
    title: "A user's font",
    language: "en-CA",
    content: [
        { heading: "Fonts given as bytes", level: 1 },
        { paragraph: [{ text: "In Plex Sans, then " }, { text: "in the user's font", font: "myserif" }, { text: " and " }, { text: "in its bold", font: "myserif", bold: true }, { text: "." }] },
    ],
};
const user = path.join(work, "user-font.pdf");
fs.writeFileSync(user, await pdf(doc, { fonts: { myserif: serif } }));
verapdf("user-font", user);
const fontsUsed = execFileSync("pdffonts", [user], { encoding: "utf8" });
fontsUsed.includes("IBMPlexSerif-Regular") && fontsUsed.includes("IBMPlexSerif-Bold") ? pass("user-font: both faces embedded") : fail("user-font", fontsUsed);
const text = execFileSync("pdftotext", [user, "-"], { encoding: "utf8" });
text.includes("in the user's font and in its bold") ? pass("user-font: the text reads back") : fail("user-font", `text read back: ${text}`);

// 2a. The built-in faces: Plex Sans and Cascadia Mono upright. Plex Serif
// given from the package's fonts folder under its own name; Markdown's
// italic code drawn in Cascadia Mono upright; a font given by the name of a
// built-in one used in its place
const packaged = (name) => fs.readFileSync(path.join(here, "fonts", `${name}.otf`));
const plexSerif = { regular: packaged("IBMPlexSerif-Regular"), bold: packaged("IBMPlexSerif-Bold"), italic: packaged("IBMPlexSerif-Italic"), boldItalic: packaged("IBMPlexSerif-BoldItalic") };
const serifDoc = { title: "Plex Serif", language: "en-US", styles: { body: { font: "Plex Serif" } }, content: [{ heading: "In Plex Serif", level: 1 }, { paragraph: [{ text: "Regular, " }, { text: "italic", italic: true }, { text: ", " }, { text: "bold italic", bold: true, italic: true }] }] };
const serifFile = path.join(work, "plex-serif.pdf");
fs.writeFileSync(serifFile, await pdf(serifDoc, { fonts: { "Plex Serif": plexSerif } }));
verapdf("plex-serif", serifFile);
const serifFonts = execFileSync("pdffonts", [serifFile], { encoding: "utf8" });
["IBMPlexSerif-Regular", "IBMPlexSerif-Bold", "IBMPlexSerif-Italic", "IBMPlexSerif-BoldItalic"].every((f) => serifFonts.includes(f)) && !serifFonts.includes("IBMPlexSans")
    ? pass("plex-serif: given from @pdfjet/core/fonts, its faces embedded") : fail("plex-serif", serifFonts);
const code = path.join(work, "markdown-code.pdf");
fs.writeFileSync(code, await pdf({ title: "Code", language: "en-US", content: [{ markdown: "## Using `sign()`\n\nPlain `code`, *italic `code`*, ***bold italic `code`***.\n\n```\n  indented\n```" }] }));
verapdf("markdown-code", code);
const codeFonts = execFileSync("pdffonts", [code], { encoding: "utf8" });
codeFonts.includes("CascadiaMono-Regular") && codeFonts.includes("CascadiaMonoRoman_700wght") && !codeFonts.includes("CascadiaMono-Italic")
    ? pass("markdown-code: Cascadia Mono regular and bold, italic code upright") : fail("markdown-code", codeFonts);
const own = path.join(work, "own-mono.pdf");
fs.writeFileSync(own, await pdf({ title: "Own", language: "en-US", content: [{ paragraph: [{ text: "italic code", font: "Cascadia Mono", italic: true }] }] }, { fonts: { "Cascadia Mono": { italic: packaged("CascadiaMono-Italic") } } }));
execFileSync("pdffonts", [own], { encoding: "utf8" }).includes("CascadiaMono-Italic") ? pass("own-mono: a font given by a built-in name is used") : fail("own-mono", "not the given italic");

// 2a'. The built-in faces' weights and widths: instances of the variable
// fonts, Plex Sans's and Cascadia Mono's; bold in a body of 350 is 700, and
// 900, past Plex Sans's 700, is the face of 700
const weights = path.join(work, "weights.pdf");
fs.writeFileSync(weights, await pdf({ title: "Weights", language: "en-US", styles: { body: { weight: 350 } }, content: [
    { heading: "Semibold", level: 2, weight: 600 },
    { paragraph: [{ text: "Light, " }, { text: "bold", bold: true }, { text: ", " }, { text: "italic", italic: true }] },
    { paragraph: "Condensed", width: 87.5 },
    { paragraph: "Black", weight: 900 },
    { paragraph: [{ text: "light code", font: "Cascadia Mono", weight: 250 }] },
] }));
verapdf("weights", weights);
const weightFonts = execFileSync("pdffonts", [weights], { encoding: "utf8" }).split("\n").slice(2).filter(Boolean).map((l) => l.split(/\s+/)[0].replace(/^[A-Z]{6}\+/, "")).sort();
isDeepStrictEqual(weightFonts, ["CascadiaMonoRoman_250wght", "IBMPlexSansVar-Bold", "IBMPlexSansVar-SmBld", "IBMPlexSansVarItalic_350wght", "IBMPlexSansVarRoman_350wght", "IBMPlexSansVarRoman_350wght_87.5wdth"])
    ? pass("weights: every weight and width an instance, 900 the face of 700") : fail("weights", weightFonts.join(" "));

// 2b. Fonts as their makers ship them: CID-keyed CFF (Japanese), CFF with
// subroutines (IBM Plex as IBM ships it), TrueType (DejaVu, when the system
// has it); each embedded as a subset, its text read back
const shipped = !world ? [] : [
    ["jp", { regular: fs.readFileSync(path.join(world, "IBMPlexSansJP/IBMPlexSansJP-Regular.otf")), bold: fs.readFileSync(path.join(world, "IBMPlexSansJP/IBMPlexSansJP-Bold.otf")) }, "ja", "日本語のテキストと太字"],
    ["plex", fs.readFileSync(path.join(world, "../IBMPlexSans/IBMPlexSans-Regular.otf")), "en", "IBM Plex Sans as IBM ships it"],
];
const dejavu = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
if (fs.existsSync(dejavu)) shipped.push(["dejavu", fs.readFileSync(dejavu), "en", "DejaVu Sans, TrueType: Ελληνικά, Кириллица"]);
for (const [id, bytes, language, text] of shipped) {
    const file = path.join(work, `shipped-${id}.pdf`);
    const d = { title: `A font as shipped: ${id}`, language: "en-US", content: [{ paragraph: [{ text: "Before. " }, { text, font: id, language }] }] };
    fs.writeFileSync(file, await pdf(d, { fonts: { [id]: bytes } }));
    verapdf(`shipped-${id}`, file);
    const read = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" });
    read.includes(text) ? pass(`shipped-${id}: the text reads back`) : fail(`shipped-${id}`, `text read back: ${read}`);
}

// 2c. Right to left: Hebrew and Arabic paragraphs, a heading, a list, a
// column; veraPDF; and the text as written, in logical order, in the
// ActualText of the pieces of its lines (a copy and a screen reader read
// it), the alef of a lam-alef ligature kept
{
    const he = "טקסט בעברית עם מספרים 1,234.56 ו-PDF/UA (סוגריים).";
    const ar = "نص باللغة العربية مع أرقام ١٢٣ و 456 ولا إله.";
    const d = {
        title: "Right to left", language: "he", styles: { body: { font: "hebrew" } },
        content: [
            { heading: "כותרת בעברית", level: 1 },
            { paragraph: [{ text: he + " " }, { text: "מודגש", bold: true }, { text: " ו" }, { text: "קישור", link: "https://pdfjet.com" }, { text: "." }] },
            { paragraph: ar, font: "arabic", language: "ar" },
            { list: ["פריט ראשון", "פריט שני"] },
            { columns: [{ content: [{ paragraph: "English, left to right.", language: "en" }] }, { content: [{ paragraph: he }] }] },
            { table: { header: ["מספר", "תיאור"], rows: [["1", [{ text: "פריט עם " }, { text: "קישור", link: "https://pdfjet.com" }]], ["2", "English cell"]] } },
            { table: { header: ["FirstColumn", "SecondColumn"], rows: [["a", "b"]] } },
        ],
    };
    const fonts = {
        hebrew: { regular: fs.readFileSync(path.join(testFonts, "IBMPlexSansHebrew/IBMPlexSansHebrew-Regular.otf")), bold: fs.readFileSync(path.join(testFonts, "IBMPlexSansHebrew/IBMPlexSansHebrew-Bold.otf")) },
        arabic: fs.readFileSync(path.join(testFonts, "IBMPlexSansArabic/IBMPlexSansArabic-Regular.otf")),
    };
    const file = path.join(work, "rtl.pdf");
    fs.writeFileSync(file, await pdf(d, { fonts }));
    verapdf("rtl", file);
    execFileSync("qpdf", ["--qdf", "--object-streams=disable", file, `${file}.qdf`]);
    const qdf = fs.readFileSync(`${file}.qdf`, "latin1");
    const actual = [...qdf.matchAll(/\/Span <<\/ActualText <([0-9a-fA-F]+)>>> BDC/g)].map((m) => Buffer.from(m[1], "hex").swap16().toString("utf16le").replace(/^\ufeff/, "")).join("|");
    // A document in Hebrew: its tables run from right to left, the first
    // column on the right
    const words = execFileSync("pdftotext", ["-bbox", file, "-"], { encoding: "utf8" });
    const xOf = (w) => Number(new RegExp(`xMin="([\\d.]+)"[^>]*>${w}<`).exec(words)?.[1]);
    xOf("FirstColumn") > xOf("SecondColumn") ? pass("rtl: the first column on the right") : fail("rtl", `FirstColumn at ${xOf("FirstColumn")}, SecondColumn at ${xOf("SecondColumn")}`);
    for (const want of ["כותרת בעברית", he, "מודגש", "קישור", ar, "תיאור", "פריט עם "]) {
        actual.includes(want) ? pass(`rtl: "${want.slice(0, 24)}" in logical order`) : fail("rtl", `"${want}" not in ${actual.slice(0, 300)}`);
    }
}

// 2d. A variable font at the weights given: the instances PDFjet makes,
// named for their weights in the PDF, made once and kept for the next
// documents; veraPDF
const plexVariable = fs.readFileSync(path.join(testFonts, "IBMPlexSansVariable/IBMPlexSans-Variable.ttf"));
{
    const d = {
        title: "Weights", language: "en-US", styles: { body: { font: "plex" } },
        content: [
            { heading: "Weight 600, the bold face", level: 1 },
            { paragraph: [{ text: "Weight 350, a little lighter than the regular, and " }, { text: "600", bold: true }, { text: "." }] },
            { paragraph: "Weight 550, narrower: wdth 87.5", font: "narrow" },
        ],
    };
    const fonts = {
        plex: { regular: { variable: plexVariable, axes: { wght: 350 } }, bold: { variable: plexVariable, axes: { wght: 600 } } },
        narrow: { variable: plexVariable, axes: { wght: 550, wdth: 87.5 } },
    };
    const file = path.join(work, "variable.pdf");
    let start = performance.now();
    fs.writeFileSync(file, await pdf(d, { fonts }));
    const first = performance.now() - start;
    verapdf("variable", file);
    const names = execFileSync("pdffonts", [file], { encoding: "utf8" });
    for (const name of ["IBMPlexSansRoman_350wght", "IBMPlexSans-SemiBold", "IBMPlexSansRoman_550wght_87.5wdth"]) {
        new RegExp(`\\+${name}\\s`).test(names) ? pass(`variable: the instance ${name} in the PDF`) : fail("variable", `no ${name} in\n${names}`);
    }
    start = performance.now();
    const again = await pdf(d, { fonts });
    const kept = performance.now() - start;
    same(again) === same(fs.readFileSync(file)) && kept < first
        ? pass(`variable: the instances kept, the PDF the same (${first.toFixed(1)} ms, then ${kept.toFixed(1)} ms)`)
        : fail("variable", `kept ${kept.toFixed(1)} ms, first ${first.toFixed(1)} ms`);
    // A cache of 0 keeps none: the instances made again, the PDF the same
    setVariableFontCacheSize(0);
    start = performance.now();
    const none = await pdf(d, { fonts });
    const made = performance.now() - start;
    setVariableFontCacheSize(4 << 20);
    same(none) === same(fs.readFileSync(file)) && made > kept
        ? pass(`variable: a cache of 0 keeps none, the PDF the same (${made.toFixed(1)} ms, not ${kept.toFixed(1)})`)
        : fail("variable", `a cache of 0: ${made.toFixed(1)} ms, kept ${kept.toFixed(1)} ms`);
    let refused = false;
    try {
        setVariableFontCacheSize(-1);
    } catch (e) {
        refused = e instanceof TypeError;
    }
    refused ? pass("variable: a negative cache size refused") : fail("variable", "a negative cache size not refused");
}

// 2d. A variable .otf, of CFF2 outlines, at the weights given: its
// instances, static .otf files of CFF outlines, in the PDF; veraPDF
const sansVariable = fs.readFileSync(path.join(testFonts, "SourceSans3VF/SourceSans3VF-Italic.otf"));
{
    const d = {
        title: "Weights of a variable .otf", language: "en-US", styles: { body: { font: "sans" } },
        content: [
            { heading: "Weight 650, the bold face", level: 1 },
            { paragraph: [{ text: "Weight 300, the named instance Light, and " }, { text: "650", bold: true }] },
        ],
    };
    const fonts = {
        sans: {
            regular: { variable: sansVariable, axes: { wght: 300 } },
            bold: { variable: sansVariable, axes: { wght: 650 } },
        },
    };
    const file = path.join(work, "variable-otf.pdf");
    fs.writeFileSync(file, await pdf(d, { fonts }));
    verapdf("variable-otf", file);
    const names = execFileSync("pdffonts", [file], { encoding: "utf8" });
    for (const name of ["SourceSans3VF-LightItalic", "SourceSans3Italic_650wght"]) {
        new RegExp(`\\+${name}\\s+CID Type 0C`).test(names)
            ? pass(`variable-otf: the instance ${name} in the PDF, of CFF outlines`)
            : fail("variable-otf", `no ${name} in\n${names}`);
    }
}

// 2e. Ligatures, on for the document: "office" drawn with the fi of Plex
// Sans, a glyph fewer than without (the line ends in a space's glyph), and
// copied back as "office"; veraPDF
{
    const glyphs = (file) => {
        execFileSync("qpdf", ["--qdf", "--object-streams=disable", file, `${file}.qdf`]);
        const qdf = fs.readFileSync(`${file}.qdf`, "latin1");
        let n = 0;
        for (const [, text] of qdf.matchAll(/\nBT\n([\s\S]*?)\nET\n/g)) {
            for (const [, hex] of text.matchAll(/<([0-9A-Fa-f]*)>/g)) n += hex.length / 4;
        }
        return n;
    };
    const d = (ligatures) => ({
        title: "Ligatures", language: "en-US", ...(ligatures === undefined ? {} : { ligatures }),
        content: [{ paragraph: "office" }],
    });
    const counts = {};
    for (const ligatures of [undefined, false, true]) {
        const file = path.join(work, `ligatures-${ligatures}.pdf`);
        fs.writeFileSync(file, await pdf(d(ligatures)));
        counts[ligatures] = glyphs(file);
        const text = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" }).trim();
        text === "office"
            ? pass(`ligatures ${ligatures}: copied as "office"`)
            : fail(`ligatures ${ligatures}`, `copied as ${JSON.stringify(text)}`);
        if (ligatures) verapdf("ligatures", file);
    }
    counts[undefined] === counts[false] && counts[true] === counts[false] - 1
        ? pass("ligatures: off by default, and office a glyph fewer with the fi")
        : fail("ligatures", `glyphs: ${JSON.stringify(counts)}`);
    const built = new DocumentBuilder({ title: "Ligatures", language: "en-US", ligatures: true }).paragraph("office");
    const file = path.join(work, "ligatures-builder.pdf");
    fs.writeFileSync(file, await built.pdf());
    const n = glyphs(file);
    n === counts[true] ? pass("ligatures: on through the DocumentBuilder") : fail("ligatures builder", `${n} glyphs`);
}

// 3. Refused, each in its words
async function refused(name, document, options, words) {
    try {
        await pdf(document, options);
        fail(name, "written, not refused");
    } catch (e) {
        if (name === "not-bytes") return e instanceof TypeError ? pass(`${name}: ${e.message}`) : fail(name, `${e}`);
        if (!(e instanceof PdfjetError)) return fail(name, `not a PdfjetError: ${e}`);
        e.message.includes(words) ? pass(`${name}: ${e.message}`) : fail(name, e.message);
    }
}
const italic = { ...doc, content: [{ paragraph: [{ text: "italic", font: "myserif", italic: true }] }] };
await refused("face-missing", italic, { fonts: { myserif: serif } }, 'the font "myserif" was given without its italic face');
await refused("font-not-given", doc, {}, 'the font "myserif" is not one of');
await refused("weight-out-of-range", { ...doc, content: [{ paragraph: "x", weight: 1000 }] }, {}, "a weight is from 100 to 900");
await refused("width-out-of-range", { ...doc, content: [{ paragraph: "x", width: 30 }] }, {}, "a width is from 50 to 200 percent");
await refused("serif-not-built-in", serifDoc, {}, 'the font "Plex Serif" is not built into this module: give it in the fonts of the options, { "Plex Serif": { regular, bold, italic, boldItalic } }, from @pdfjet/core/fonts/IBMPlexSerif-*.otf');
await refused("not-a-font", doc, { fonts: { myserif: new TextEncoder().encode("not a font at all") } }, "The font file is not one PDFjet can read");
await refused("variable-axis-unknown", doc, { fonts: { myserif: { variable: plexVariable, axes: { wdht: 90 } } } }, "fonts.myserif: The font has no axis wdht: its axes are wght, wdth.");
await refused("variable-otf-as-bytes", doc, { fonts: { myserif: sansVariable } },
    "a variable .otf, of CFF2 outlines, is loaded with VariableFont, or in JavaScript as { variable, axes }");
await refused("variable-not-variable", doc, { fonts: { myserif: { variable: serif.regular, axes: { wght: 350 } } } }, "fonts.myserif: The font is not a variable font");
// 2d. A file attached, through the files of the options: read back whole
{
    const csv = new TextEncoder().encode("month,orders\n2026-01,135\n");
    const file = path.join(work, "attached.pdf");
    fs.writeFileSync(file, await pdf({ title: "Attached", language: "en", attachments: [{ file: "csv", name: "sales.csv", relationship: "Data" }], content: [{ paragraph: "With a CSV." }] }, { files: { csv } }));
    verapdf("attached", file);
    execFileSync("pdfdetach", ["-save", "1", "-o", `${file}.csv`, file]);
    Buffer.compare(fs.readFileSync(`${file}.csv`), Buffer.from(csv)) === 0 ? pass("attached: the file read back whole") : fail("attached", "not the same bytes");
}
await refused("ligatures-not-boolean",
    { title: "t", language: "en", ligatures: "yes", content: [{ paragraph: "x" }] }, {}, "ligatures: true or false");
await refused("needs-shaping", { title: "t", language: "hi", content: [{ paragraph: "हिन्दी में पाठ" }] }, {}, "needs shaping");
// The third trial's mistakes (7 December 2026), each told what to write
await refused("content-an-object", { title: "t", language: "en", content: { paragraph: "x" } }, {},
    'content: an array of elements, [{ "paragraph": "..." }], not one element');
await refused("two-elements", { title: "t", language: "en", content: [{ heading: "H", paragraph: "p" }] }, {},
    "content[0]: one element to an object, and this has heading and paragraph");
await refused("image-a-path", { title: "t", language: "en", content: [{ image: "./logo.svg", alt: "Logo" }] }, {},
    'no image "./logo.svg" was given: the element names the image');
await refused("columns-for-some", {
    title: "t", language: "en",
    content: [{ table: { columns: [{ width: 1 }], header: ["a", "b"], rows: [["1", "2"]] } }],
}, {}, "content[0].columns: 1 column, and a header of 2: give one for each column of the header, or none");
// A list of Markdown: each sub-list numbered or not as written, not as its list
{
    const file = path.join(work, "markdown-sub-lists.pdf");
    const md = "1. First\n   - bullet a\n2. Second\n\n- Top\n  1. number a\n";
    fs.writeFileSync(file, await pdf({ title: "Sub-lists", language: "en", content: [{ markdown: md }] }));
    verapdf("markdown-sub-lists", file);
    const read = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" }).replace(/\s+/g, " ");
    read.includes("1. First • bullet a 2. Second • Top 1. number a")
        ? pass("markdown-sub-lists: a bulleted sub-list of a numbered list, and a numbered one of a bulleted")
        : fail("markdown-sub-lists", read);
}
// "page": "A4" was ignored, and the page made Letter (a customer's trial, 7 December 2026)
await refused("page-a-string", { title: "t", language: "en", page: "A4", content: [{ paragraph: "x" }] }, {},
    'page: "A4" is not an object; the size goes in it: "page": { "size": "A4" }');
await refused("no-title", { language: "en", content: [{ paragraph: "x" }] }, {}, "needs its title");
await refused("image-not-given", invoice, {}, 'no image "logo" was given');
await refused("not-json", "{", {}, "not JSON");

// 4. The images and fonts of a document are not kept for the next, written
// or not (not-bytes gave the logo, then a font that is not bytes)
await refused("not-bytes", invoice, { images: { logo }, fonts: { myserif: "IBMPlexSerif-Regular.otf" } }, "");
await refused("images-let-go", invoice, {}, 'no image "logo" was given');

// 5. The engine stopped (a WebAssembly trap, as a panic of Rust is): the
// caller gets a PdfjetError that says it is PDFjet's fault, the instance is
// made anew of the same module, and the next pdf() works
{
    const { setModule, restarted } = await import("./core.js");
    const module = await WebAssembly.compile(fs.readFileSync(path.join(here, "pdfjet.wasm")));
    const real = await WebAssembly.instantiate(module, {});
    // The instance's exports, frozen, copied, with write_document trapping
    const trapping = {
        ...real.exports,
        write_document: () => {
            throw new WebAssembly.RuntimeError("unreachable");
        },
    };
    setModule({ exports: trapping }, module);
    const plain = { title: "After", language: "en", content: [{ paragraph: "Written after the engine stopped." }] };
    try {
        await pdf(plain);
        fail("engine-stopped", "written, not refused");
    } catch (e) {
        e instanceof PdfjetError && e.message.includes("PDFjet's engine stopped (unreachable)")
            && e.message.includes("The engine was started again, and the next pdf() works")
            ? pass(`engine-stopped: ${e.message}`)
            : fail("engine-stopped", `${e?.constructor?.name}: ${e?.message}`);
    }
    restarted() !== null ? pass("engine-stopped: a new instance is being made") : fail("engine-stopped", "none made");
    const after = await pdf(plain);
    const file = path.join(work, "after-stopped.pdf");
    fs.writeFileSync(file, after);
    verapdf("after-stopped", file);
}

// The builder: invoice-1042 built a step at a time is the same document as
// its JSON (the logo's id aside, which the builder gives), and its PDF passes
{
    const logo = fs.readFileSync(path.join(examples, "logo.svg"));
    const doc = new DocumentBuilder({
        title: "Invoice 1042",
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
    top.column().image(logo, { alt: "Acme Consulting", width: 170 })
        .paragraph("120 King Street West\nToronto ON M5H 1A1\nbilling@acme.example");
    top.column().heading("Invoice 1042", 1, { align: "right" })
        .paragraph([bold("Date: "), "December 1, 2026\n", bold("Due: "), "December 31, 2026"], { align: "right" });
    const parties = doc.columns([3, 2]);
    parties.column().heading("Bill to", 2)
        .paragraph("Northwind Traders Ltd.\n45 Harbour Road\nHalifax NS B3H 2Y9\naccounts@northwind.example");
    parties.column().heading("Terms", 2, { align: "right" })
        .paragraph("Net 30, in Canadian dollars\nHST no. 12345 6789 RT0001", { align: "right" });
    const table = doc.table(["Description", "Hours", "Rate", "Amount"],
        { widths: [6, 1, 2, 2], align: [undefined, "right", "right", "right"] });
    table.row("Workshop: accessible PDF forms", 6, "$120.00", "$720.00");
    table.row("Form templates, design and review", 4, "$120.00", "$480.00");
    table.row(["Travel to Halifax ", italicRun("(receipts attached)")], "", "", "$310.50");
    table.footer("", "", "Subtotal", "$1,510.50");
    table.footer("", "", "HST 13%", "$196.37");
    table.footer("", "", bold("Total (CAD)"), bold("$1,706.87"));
    const pay = doc.columns([4, 1]);
    pay.column().heading("How to pay", 2).list([
        "Bank transfer to Acme Consulting\naccount 1234567, transit 00012, institution 004",
        ["Or pay online: ", link("acme.example/pay/1042", "https://acme.example/pay/1042")],
    ]);
    pay.column().barcode("https://acme.example/pay/1042", "qr",
        { alt: "QR code: link to pay invoice 1042 online", width: 72, align: "right" });
    doc.paragraph("Thank you for your business!", { italic: true });

    const json = JSON.parse(fs.readFileSync(path.join(examples, "invoice-1042.json"), "utf8"));
    json.content[0].columns[0].content[0].image = "image-1";
    const built = doc.build();
    isDeepStrictEqual(built.document, json)
        ? pass("builder: invoice-1042 the same document as its JSON")
        : fail("builder", `differs:\n${JSON.stringify(built.document)}\n${JSON.stringify(json)}`);
    built.options.images?.["image-1"] === logo ? pass("builder: the logo's bytes given by its id") : fail("builder", "no logo");
    const file = path.join(work, "builder-invoice.pdf");
    fs.writeFileSync(file, await doc.pdf());
    verapdf("builder-invoice", file);

    // The same bytes, one image; fonts and files given with the options passed
    const b = new DocumentBuilder({ title: "t", language: "en" });
    b.header.image(logo, { decorative: true });
    b.image(logo, { alt: "Logo" }).paragraph("x");
    const plex = fs.readFileSync(path.join(here, "fonts", fs.readdirSync(path.join(here, "fonts"))
        .find((f) => f.endsWith(".otf"))));
    b.font("Mine", plex).attach(new TextEncoder().encode("<x/>"), "data.xml", { relationship: "Data" });
    const o = b.build({ images: { other: logo } }).options;
    Object.keys(o.images).join() === "other,image-1" && o.fonts.Mine === plex && o.files["file-1"]
        && b.toJSON().attachments[0].file === "file-1"
        ? pass("builder: one id for the same bytes; fonts and files given")
        : fail("builder: ids", JSON.stringify(Object.keys(o.images)));
    const file2 = path.join(work, "builder-attach.pdf");
    fs.writeFileSync(file2, await b.pdf());
    verapdf("builder-attach", file2);

    // What the engine refuses, refused the same: a row longer than the header
    try {
        const r = new DocumentBuilder({ title: "t", language: "en" });
        r.table(["a"]).row("1", "2");
        await r.pdf();
        fail("builder: long row", "made");
    } catch (e) {
        e instanceof PdfjetError ? pass(`builder: long row refused: ${e.message}`) : fail("builder: long row", e.message);
    }
}

// A bar chart: built a step at a time, the same document as its JSON; its PDF
// passes veraPDF, in the flow and in a column; what it refuses, refused
{
    const json = {
        title: "Speed", language: "en",
        content: [
            { barChart: "Time to make 1,000 invoices", subtitle: "seconds, lower is better", highlight: "lowest",
              reference: { value: 5, label: "Goal" },
              bars: [{ name: "PDFjet", value: 1.24 }, { name: "B", value: 3.9 }, { name: "C", value: 12.6 }] },
            { columns: [{ content: [{ barChart: "", fractionDigits: 1, bars: [{ name: "Yes", value: 2 }, { name: "No", value: 0 }] }] },
                { content: [{ paragraph: "Two said yes." }] }] },
        ],
    };
    const b = new DocumentBuilder({ title: "Speed", language: "en" });
    const chart = b.barChart("Time to make 1,000 invoices", { subtitle: "seconds, lower is better", highlight: "lowest", reference: { value: 5, label: "Goal" } });
    for (const [name, value] of [["PDFjet", 1.24], ["B", 3.9], ["C", 12.6]]) chart.bar(name, value);
    const row = b.columns();
    row.column().barChart("", { fractionDigits: 1 }).bar("Yes", 2).bar("No", 0);
    row.column().paragraph("Two said yes.");
    isDeepStrictEqual(b.toJSON(), json) ? pass("bar chart: the builder's document is its JSON") : fail("bar chart: builder", JSON.stringify(b.toJSON()));
    const file = path.join(work, "bar-chart.pdf");
    fs.writeFileSync(file, await b.pdf());
    verapdf("bar-chart", file);
    const doc = (chart) => ({ title: "t", language: "en", content: [{ barChart: "x", bars: [{ name: "A", value: 1 }], ...chart }] });
    await refused("bar-chart-in-header", { ...doc({}), header: [{ barChart: "x", bars: [{ name: "A", value: 1 }] }] }, {},
        "a bar chart is not drawn in a header or a footer");
    await refused("bar-chart-highlight", doc({ highlight: 1 }), {}, 'highlight: "lowest", "highest", or the index of a bar, from 0 to 0');
    await refused("bar-chart-many-bars", doc({ bars: Array.from({ length: 51 }, (_, i) => ({ name: `${i}`, value: i })) }), {},
        "51 bars, and a bar chart has 50 at most");
    await refused("bar-chart-no-room", doc({ width: 20 }), {}, "has no room for its bars");
    await refused("bar-chart-no-bars", doc({ bars: [] }), {}, "bars: the bars, a list of");
}

// A line chart: built a step at a time, the same document as its JSON; its
// PDF passes veraPDF, in the flow and in a column; what it refuses, refused
{
    const json = {
        title: "Sales", language: "en",
        content: [
            { lineChart: "Sales by month", subtitle: "thousands of dollars", categories: ["Jan", "Feb", "Mar", "Apr"],
              highlight: 0, markers: true, yAxisTitle: "Sales", xAxisTitle: "2026", yAxisRange: [0, 30],
              lines: [{ name: "Online", values: [12.5, 18, null, 31] }, { name: "Stores", values: [21, 20.5, 22, 21.5] }] },
            { columns: [{ content: [{ lineChart: "", areaFilled: true, valueLabels: true, lines: [{ name: "A", values: [1, 3, 2] }] }] },
                { content: [{ paragraph: "A rose, then fell." }] }] },
        ],
    };
    const b = new DocumentBuilder({ title: "Sales", language: "en" });
    b.lineChart("Sales by month", { subtitle: "thousands of dollars", categories: ["Jan", "Feb", "Mar", "Apr"], highlight: 0,
        markers: true, yAxisTitle: "Sales", xAxisTitle: "2026", yAxisRange: [0, 30] })
        .line("Online", [12.5, 18, null, 31]).line("Stores", [21, 20.5, 22, 21.5]);
    const row = b.columns();
    row.column().lineChart("", { areaFilled: true, valueLabels: true }).line("A", [1, 3, 2]);
    row.column().paragraph("A rose, then fell.");
    isDeepStrictEqual(b.toJSON(), json) ? pass("line chart: the builder's document is its JSON") : fail("line chart: builder", JSON.stringify(b.toJSON()));
    const file = path.join(work, "line-chart.pdf");
    fs.writeFileSync(file, await b.pdf());
    verapdf("line-chart", file);
    const line = { name: "A", values: [1, 2] };
    const doc = (chart) => ({ title: "t", language: "en", content: [{ lineChart: "x", lines: [line], ...chart }] });
    await refused("line-chart-in-header", { ...doc({}), header: [{ lineChart: "x", lines: [line] }] }, {},
        "a line chart is not drawn in a header or a footer");
    await refused("line-chart-highlight", doc({ highlight: 1 }), {}, "highlight: the index of a line, from 0 to 0");
    await refused("line-chart-many-lines", doc({ lines: Array.from({ length: 11 }, () => line) }), {},
        "11 lines, and a line chart has 10 at most");
    await refused("line-chart-no-values", doc({ lines: [{ name: "A", values: [null] }] }), {}, "no values");
    await refused("line-chart-more-values", doc({ categories: ["a"] }), {}, "2 values, and 1 categories");
    await refused("line-chart-range", doc({ yAxisRange: [5, 5] }), {}, "yAxisRange: [from, to]");
    await refused("line-chart-no-room", doc({ width: 40, height: 30 }), {}, "has no room for its plot");
    await refused("line-chart-no-lines", doc({ lines: [] }), {}, "lines: the lines, a list of");
}

// A donut chart, as the line chart above
{
    const json = {
        title: "Fruit", language: "en",
        content: [
            { donutChart: "Fruit sold", subtitle: "this week", centerText: "100 crates",
              slices: [{ name: "Apples", value: 25 }, { name: "Plums", value: 0 }, { name: "Bananas", value: 75, color: "#edc949" }] },
            { columns: [{ content: [{ donutChart: "", hole: 0, legend: true, slices: [{ name: "Yes", value: 2 }, { name: "No", value: 1 }] }] },
                { content: [{ paragraph: "Two of three said yes." }] }] },
        ],
    };
    const b = new DocumentBuilder({ title: "Fruit", language: "en" });
    b.donutChart("Fruit sold", { subtitle: "this week", centerText: "100 crates" })
        .slice("Apples", 25).slice("Plums", 0).slice("Bananas", 75, "#edc949");
    const row = b.columns();
    row.column().donutChart("", { hole: 0, legend: true }).slice("Yes", 2).slice("No", 1);
    row.column().paragraph("Two of three said yes.");
    isDeepStrictEqual(b.toJSON(), json) ? pass("donut chart: the builder's document is its JSON") : fail("donut chart: builder", JSON.stringify(b.toJSON()));
    const file = path.join(work, "donut-chart.pdf");
    fs.writeFileSync(file, await b.pdf());
    verapdf("donut-chart", file);
    const slice = { name: "A", value: 1 };
    const doc = (chart) => ({ title: "t", language: "en", content: [{ donutChart: "x", slices: [slice], ...chart }] });
    await refused("donut-chart-in-header", { ...doc({}), header: [{ donutChart: "x", slices: [slice] }] }, {},
        "a donut chart is not drawn in a header or a footer");
    await refused("donut-chart-many-slices", doc({ slices: Array.from({ length: 21 }, () => slice) }), {},
        "21 slices, and a donut chart has 20 at most");
    await refused("donut-chart-no-slices", doc({ slices: [] }), {}, "slices: the slices, a list of");
    await refused("donut-chart-negative", doc({ slices: [{ name: "A", value: -1 }] }), {}, "value: a number from 0");
    await refused("donut-chart-all-zero", doc({ slices: [{ name: "A", value: 0 }] }), {}, "no value above 0");
    await refused("donut-chart-color", doc({ slices: [{ name: "A", value: 1, color: "red" }] }), {}, "slices[0].color");
    await refused("donut-chart-hole", doc({ hole: 1 }), {}, "hole: its share of the circle");
    await refused("donut-chart-diameter", doc({ diameter: 0 }), {}, "diameter: points, more than 0");
}

// 2f. Prepared fonts and images: the same PDF as their bytes give, at the
// first pdf() and at the next; their bytes copied, so a change after does not
// show; an image that cannot be read refused when a document draws it
{
    const { default: zlib } = await import("node:zlib");
    const chunk = (type, data) => {
        const t = Buffer.concat([Buffer.from(type, "latin1"), data]);
        const n = Buffer.alloc(4);
        n.writeUInt32BE(data.length);
        const c = Buffer.alloc(4);
        c.writeUInt32BE(zlib.crc32(t));
        return Buffer.concat([n, t, c]);
    };
    // A PNG of 8 by 8 pixels, RGB with alpha, made here
    const ihdr = Buffer.from([0, 0, 0, 8, 0, 0, 0, 8, 8, 6, 0, 0, 0]);
    const rows = Buffer.alloc(8 * 33);
    for (let y = 0; y < 8; y++) {
        for (let x = 0; x < 8; x++) rows.set([x * 30, y * 30, 200, 128 + x * 10], y * 33 + 1 + x * 4);
    }
    const png = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr),
        chunk("IDAT", zlib.deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
    const serif = fs.readFileSync(path.join(here, "fonts/IBMPlexSerif-Regular.otf"));
    const d = {
        title: "Prepared", language: "en-US", styles: { body: { font: "serif" } },
        content: [{ paragraph: "A logo, in the serif of the document." }, { image: "logo", alt: "A square" }],
    };
    const plain = same(await pdf(d, { images: { logo: png }, fonts: { serif } }));
    const pngCopy = Buffer.from(png);
    const logo = prepareImage(pngCopy);
    const font = prepareFont(serif);
    const first = same(await pdf(d, { images: { logo }, fonts: { serif: font } }));
    pngCopy.fill(0);
    const next = same(await pdf(d, { images: { logo }, fonts: { serif: { regular: font } } }));
    first === plain && next === plain
        ? pass("prepared: the same PDF as the bytes give, the first time and the next")
        : fail("prepared", "not the same PDF as the bytes give");
    let refused = "";
    try {
        await pdf(d, { images: { logo: prepareImage(Buffer.from("not an image")) }, fonts: { serif: font } });
    } catch (e) {
        refused = e.message;
    }
    refused.startsWith("images.logo:")
        ? pass(`prepared: an image that cannot be read refused (${refused})`)
        : fail("prepared refused", refused || "made a PDF");
}

// The examples written with the builder (../json-examples/*.ts, the website's):
// each run as a user runs it, and its PDF the same as its JSON's
{
    const run = path.join(work, "builder-examples");
    fs.mkdirSync(path.join(run, "node_modules/@pdfjet"), { recursive: true });
    fs.symlinkSync(here, path.join(run, "node_modules/@pdfjet/core"));
    fs.writeFileSync(path.join(run, "package.json"), '{ "type": "module" }\n');
    for (const f of ["logo.svg", "sales-2026.csv"]) fs.copyFileSync(path.join(examples, f), path.join(run, f));
    const logo = fs.readFileSync(path.join(examples, "logo.svg"));
    const csv = fs.readFileSync(path.join(examples, "sales-2026.csv"));
    const needs = { "invoice-1042": { images: { logo } }, report: { images: { logo } },
        markdown: { images: { logo } }, attachments: { files: { "sales-2026.csv": csv } } };
    for (const ts of fs.readdirSync(examples).filter((f) => f.endsWith(".ts"))) {
        const name = ts.slice(0, -3);
        fs.copyFileSync(path.join(examples, ts), path.join(run, ts));
        try {
            execFileSync("node", [ts], { cwd: run, stdio: ["ignore", "ignore", "pipe"] });
            const json = fs.readFileSync(path.join(examples, `${name}.json`), "utf8");
            same(fs.readFileSync(path.join(run, `${name}.pdf`))) === same(await pdf(json, needs[name]))
                ? pass(`builder example ${name}: the same PDF as ${name}.json`)
                : fail(`builder example ${name}`, "not the same PDF as its JSON");
        } catch (e) {
            fail(`builder example ${name}`, String(e.stderr ?? e.message).trim().split("\n")[0]);
        }
    }
}

// The drawing API, @pdfjet/core/draw: Example_01 of PDFjet for Java drawn
// with its classes, the same PDF as the engine's objects draw natively
// (examples/example_01.rs), and checked by veraPDF; the other classes
// drawn and measured; what is refused, refused in its words
{
    const draw = await import("./draw.js");
    const { PDF, Font, Page, TextLine, TextBlock, Rect, Line, Image, Color, Letter, Compliance, StructElem } = draw;
    const languages = path.join(here, "../testdata/languages");
    const text = (name) => fs.readFileSync(path.join(languages, `${name}.txt`), "utf8");
    const pdf = await PDF.create({
        compliance: Compliance.PDF_A_3A_UA_1,
        title: "Document containing English, Greek and Bulgarian text blocks.",
    });
    const font = new Font(pdf, "Plex Sans", { size: 12 });
    const page = new Page(pdf, Letter.PORTRAIT);
    new TextLine(font, "English, Greek and Bulgarian Text")
        .setStructureType(StructElem.H1)
        .setFontSize(18)
        .setLocation(50, 36)
        .drawOn(page);
    const english = new TextBlock(font, text("english"))
        .setLocation(50, 50)
        .setWidth(473)
        .setPadding(10)
        .setBorderColor(Color.blue)
        .setHighlightColors({ Everyone: Color.darkred, Pay: Color.darkgreen, Freedom: Color.blue });
    const height = english.getHeight();
    let [x, y] = english.drawOn(page);
    y - 50 === height
        ? pass("draw: getHeight, the height drawOn draws")
        : fail("draw: getHeight", `${height}, and drawn ${y - 50}`);
    new Rect(x, y, 30, 30).setBorderColor(Color.blue).drawOn(page);
    const greek = { language: "el", x: 50, y: y + 30, width: 473, padding: 10 };
    [x, y] = new TextBlock(font, text("greek"), greek).drawOn(page);
    new TextBlock(font, text("bulgarian"))
        .setLanguage("bg")
        .setLocation(50, y + 30)
        .setWidth(473)
        .setPadding(10)
        .setBorderColor(Color.blue)
        .setCornerRadius(10)
        .setUnderline(true)
        .drawOn(page);
    const file = path.join(work, "Example_01.pdf");
    fs.writeFileSync(file, pdf.complete());
    const native = path.join(work, "Example_01-native.pdf");
    const texts = ["english", "greek", "bulgarian"].map((n) => path.join(languages, `${n}.txt`));
    execFileSync("cargo", ["run", "-q", "--release", "--example", "example_01", ...texts, native], {
        cwd: path.join(here, ".."),
    });
    same(fs.readFileSync(file)) === same(fs.readFileSync(native))
        ? pass("draw: Example_01, the native engine's PDF")
        : fail("draw: Example_01", "not the native engine's PDF");
    verapdf("draw: Example_01", file);

    // Lines, an image drawn twice, fonts of every kind, measured
    const other = await PDF.create({ title: "Lines and images", language: "en-CA" });
    const p = new Page(other, draw.A4.LANDSCAPE);
    const light = new Font(other, "Plex Sans", { weight: 300, width: 87.5, size: 10, kerning: true });
    const mono = new Font(other, "Cascadia Mono", { weight: 600 });
    const own = new Font(other, fs.readFileSync(path.join(here, "../fonts/IBMPlexSerif/IBMPlexSerif-Regular.otf")));
    const [endX] = new TextLine(light, "AVATAR", { x: 40, y: 40 }).drawOn(p);
    Math.abs(endX - 40 - light.stringWidth("AVATAR")) < 1e-3
        ? pass("draw: a text line ends at its width")
        : fail("draw: a text line's end", `${endX}`);
    new TextLine(mono, "let x = 1;", { x: 40, y: 60, textColor: "#336699", underline: true }).drawOn(p);
    new TextLine(own, "Serif, a font of bytes", { x: 40, y: 80, URIAction: "https://pdfjet.com" }).drawOn(p);
    new Line(40, 90, 400, 90).setColor("navy").setWidth(1).drawOn(p);
    const png = new Image(other, fs.readFileSync(path.join(here, "../tests/testdata/images/plain-oddg5x7.png")));
    png.setAltDescription("A test pattern").setLocation(40, 100).scaleBy(4).drawOn(p);
    png.setLocation(100, 100).setAltDescription("The test pattern again").drawOn(p);
    new Rect(40, 200, 100, 50).setFillColor(Color.lightgray).setCornerRadius(8).drawOn(p);
    const lines = path.join(work, "lines.pdf");
    const bytes = other.complete();
    fs.writeFileSync(lines, bytes);
    const images = (Buffer.from(bytes).toString("latin1").match(/\/Subtype \/Image/g) ?? []).length;
    images === 1
        ? pass("draw: an image drawn twice, in the PDF once")
        : fail("draw: an image drawn twice", `${images} images`);
    verapdf("draw: lines, images and fonts", lines);

    // Refused in their words
    const refusedDraw = (name, fn, words) => {
        try {
            fn();
            fail(`draw refuses ${name}`, "not refused");
        } catch (e) {
            String(e.message).includes(words) ? pass(`draw refuses ${name}`) : fail(`draw refuses ${name}`, e.message);
        }
    };
    const q = await PDF.create({ title: "t" });
    const untitledBig = await PDF.create({ title: "t" });
    const plex = () => new Font(q, "Plex Sans");
    refusedDraw("a weight out of range", () => new Font(q, "Plex Sans", { weight: 1000 }), "a weight is from 100");
    refusedDraw("a family not built in", () => new Font(q, "Plex Serif"), "is not built in: give its bytes");
    refusedDraw("Cascadia Mono italic", () => new Font(q, "Cascadia Mono", { italic: true }), "is not built in");
    const blurple = () => new Rect(0, 0, 1, 1).setFillColor("blurple").drawOn(new Page(q));
    refusedDraw("a color that is not one", blurple, "fillColor: a color");
    refusedDraw("a setting that is not one", () => new TextLine(plex(), "x", { colour: 1 }), "no setting colour");
    const justified = () => new TextBlock(plex(), "x").setTextAlignment("justify").drawOn(new Page(q));
    refusedDraw("an alignment that is not one", justified, "alignment: left, center or right");
    refusedDraw("a PDF made with new", () => new PDF(), "PDF: made by await PDF.create");
    q.complete();
    refusedDraw("a PDF completed twice", () => q.complete(), "this PDF was completed or closed");
    refusedDraw("a drawing on a completed PDF", () => new Page(q), "this PDF was completed or closed");
    // A BigTable of 600 rows, as Example_51 of PDFjet for Java sets it, with
    // shading, numbers on the right, a title page to start on and a footer:
    // the same PDF as the engine's BigTable draws natively, its columns as
    // wide as their widest fields, and again in narrow columns, its long
    // fields wrapped onto the pages its footer counts
    let seed = 7;
    const next = (n) => (seed = (seed * 1103515245 + 12345) % 2 ** 31) % n;
    const pick = (list) => list[next(list.length)];
    const makes = ["Tesla", "Nissan", "Chevrolet", "Kia", "BMW", "Ford", "Hyundai", "Volvo", "Rivian", "Audi"];
    const models = ["Model 3", "Leaf", "Bolt EV", "Niro", "i3", "Mustang Mach-E", "Ioniq 5", "XC40 Recharge", "R1T"];
    const cities = ["Seattle", "Bellevue", "Redmond", "Kirkland", "Tacoma", "Olympia", "Spokane", "Everett"];
    const types = ["Battery Electric Vehicle (BEV)", "Plug-in Hybrid Electric Vehicle (PHEV)"];
    const header = ["VIN", "County", "City", "Year", "Make", "Model", "Type", "Range", "Price"];
    const rows = Array.from({ length: 600 }, () => [
        `5YJ${1000000 + next(9000000)}`, "King", pick(cities), String(2012 + next(15)), pick(makes), pick(models),
        pick(types), String(20 + next(320)), (25000 + next(65000)).toLocaleString("en-US"),
    ]);
    const data = path.join(work, "ev.json");
    fs.writeFileSync(data, JSON.stringify({ header, rows }));
    for (const narrow of [false, true]) {
        const name = `draw: a BigTable${narrow ? " in narrow columns" : ""}`;
        const doc = await PDF.create({ title: "Electric vehicles" });
        const f1 = new Font(doc, "Plex Sans", { weight: 600, size: 9 });
        const f2 = new Font(doc, "Plex Sans", { size: 8 });
        const first = new Page(doc, Letter.PORTRAIT);
        new TextLine(f1, "Electric vehicles").setStructureType("H1").setFontSize(16).setLocation(20, 40).drawOn(first);
        const table = new draw.BigTable(doc, f1, f2, Letter.PORTRAIT)
            .setTableData(header, rows)
            .setVerticalPadding(2)
            .setLocation(20, 20)
            .setBottomMargin(30)
            .setFirstPage(first, 60)
            .setFooter("Page {page} of {pages}", f2)
            .setFooterFontSize(8);
        if (narrow) table.setColumnWidthsInPercent(12, 6, 10, 5, 8, 6, 12, 6, 8);
        table.complete();
        const pages = table.getPages();
        pages[0] === first && pages.length > 1
            ? pass(`${name}: its pages, the first set`)
            : fail(`${name}: its pages`, `${pages.length}`);
        const file = path.join(work, `bigtable${narrow ? "-narrow" : ""}.pdf`);
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, `bigtable${narrow ? "-narrow" : ""}-native.pdf`);
        const example = ["run", "-q", "--release", "--example", "big_table_draw", data, native];
        execFileSync("cargo", [...example, ...(narrow ? ["narrow"] : [])], { cwd: path.join(here, "..") });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        const n = String(pages.length);
        const last = execFileSync("pdftotext", ["-f", n, "-l", n, file, "-"], { encoding: "utf8" });
        last.includes(`Page ${n} of ${n}`)
            ? pass(`${name}: its footer counts its ${n} pages`)
            : fail(`${name}: its footer`, "not the count");
        verapdf(name, file);
    }
    {
        const doc = await PDF.create({ title: "No footer" });
        const font = new Font(doc, "Plex Sans", { size: 8 });
        new draw.BigTable(doc, font, font).setTableData(["a", "b"], [["1", "2"]]).setFooter(null).complete();
        const bytes = doc.complete();
        const text = path.join(work, "nofooter.pdf");
        fs.writeFileSync(text, bytes);
        execFileSync("pdftotext", [text, "-"], { encoding: "utf8" }).includes("Page 1 of 1")
            ? fail("draw: a BigTable without its footer", "a footer drawn")
            : pass("draw: a BigTable without its footer");
    }
    {
        // A TextFrame drawn over pages, its heading an H2, and a Table whose
        // footer is on each of its pages, an artifact (22 December 2026: a
        // footer drawn on a Table's pages after drawOn found them written)
        const doc = await PDF.create({ title: "Frames and footers", language: "en" });
        const font = new Font(doc, "Plex Sans", { size: 10 });
        const heading = new draw.Paragraph(new TextLine(font, "A heading", { fontSize: 16 }))
            .setStructureType(StructElem.H2);
        const body = Array.from({ length: 40 }, (_, i) =>
            new draw.Paragraph(new TextLine(font, `Paragraph ${i + 1}: ${"words that wrap in the frame. ".repeat(6)}`)),
        );
        const frame = new draw.TextFrame([heading, ...body]).setWidth(300).setParagraphGap(6);
        let framePages = 0;
        while (frame.hasMoreText()) {
            const page = new Page(doc);
            frame.setLocation(50, 50).setHeight(600).drawOn(page);
            framePages++;
        }
        const cell = (text) => new draw.Cell(font, text).setBorders(false).setBorder(draw.Border.BOTTOM, true)
            .setBorderWidth(0.5).setBorderColor(0x000000);
        const rows = Array.from({ length: 120 }, (_, i) => [cell(`Row ${i + 1}`), cell("a field")]);
        const table = new draw.Table().setTableData([[cell("Name"), cell("Field")], ...rows])
            .setColumnWidth(0, 200).setColumnWidth(1, 200).setLocation(50, 50).setBottomMargin(50)
            .setFooter("Page {page} of {pages}", font).setFooterFontSize(8).setFooterOffset(30);
        table.drawOn(new Page(doc));
        const n = table.getPages().length;
        const file = path.join(work, "frames.pdf");
        fs.writeFileSync(file, doc.complete());
        const name = "draw: a TextFrame over pages and a Table's footer";
        const last = String(framePages + n);
        const text = execFileSync("pdftotext", ["-f", last, "-l", last, file, "-"], { encoding: "utf8" });
        framePages > 1 && n > 1 && text.includes(`Page ${n} of ${n}`) && text.includes("Row 120")
            ? pass(`${name}: ${framePages} pages of text, ${n} of the table`)
            : fail(name, `${framePages} pages of text, ${n} of the table`);
        verapdf(name, file);
    }
    {
        // The review of 23 December 2026: a Table's footer with no font
        // given is in its header's font, and keeps the font set before; a
        // TextFrame reads its paragraphs at its first drawOn, with the lines
        // they have then
        const doc = await PDF.create({ title: "Reviewed 23 December", language: "en" });
        const font = new Font(doc, "Plex Sans", { size: 10 });
        const rows = Array.from({ length: 100 }, (_, i) => [new draw.Cell(font, `Row ${i + 1}`)]);
        const table = new draw.Table().setTableData([[new draw.Cell(font, "Name")], ...rows])
            .setLocation(50, 50).setBottomMargin(50).setFooter("Page {page} of {pages}");
        table.setFooter("Sheet {page} of {pages}");
        table.drawOn(new Page(doc));
        const late = new draw.Paragraph();
        const frame = new draw.TextFrame([late]).setWidth(300).setLocation(50, 50);
        late.add(new TextLine(font, "Added after the frame was made."));
        const more = frame.hasMoreText();
        frame.drawOn(new Page(doc));
        const file = path.join(work, "reviewed-23.pdf");
        fs.writeFileSync(file, doc.complete());
        const pages = table.getPages().length;
        const text = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" });
        const name = "draw: a Table's footer in its header's font, a frame's lines added late";
        more && text.includes(`Sheet 1 of ${pages}`) && text.includes("Added after the frame was made.")
            ? pass(name)
            : fail(name, `more ${more}, the text: ${text.slice(0, 200)}`);
        verapdf(name, file);
    }
    {
        // The word processor's layout: paragraphs with no empty line between,
        // a list tagged as numbered, a word of joined lines whole, and two
        // frames side by side level from the first row
        const doc = await PDF.create({ title: "Word processor layout", language: "en" });
        const font = new Font(doc, "Plex Sans", { size: 12 });
        const line = (text, fontSize = 12) => new TextLine(font, text, { fontSize });
        const make = (...paragraphs) => new draw.TextFrame(paragraphs).setWidth(200).setWordProcessorLayout(true);
        const item = (label) => new draw.Paragraph(line("an item")).setListLabel(line(label), 20);
        const page = new Page(doc);
        const large = make(new draw.Paragraph(line("Large", 30)), item("1."), item("2."));
        const before = large.getFirstRowAscent();
        large.setLocation(50, 50).drawOn(page);
        const prefix = () => new draw.Paragraph(line("pre")).addJoined(line("fix"));
        const small = () => make(prefix(), new draw.Paragraph(line("next")));
        const ascent = large.getFirstRowAscent();
        const alone = small().setLocation(300, 400);
        alone.drawOn(page);
        const level = small().setLocation(300, 50).setFirstRowAscent(ascent);
        level.drawOn(page);
        const spaced = new draw.TextFrame([new draw.Paragraph(line("one")), new draw.Paragraph(line("two"))])
            .setWidth(200).setLocation(50, 400);
        spaced.drawOn(page);
        const file = path.join(work, "word-processor.pdf");
        fs.writeFileSync(file, doc.complete());
        const text = execFileSync("pdftotext", [file, "-"], { encoding: "utf8" });
        const lower = level.getTextBottom() - 50 - (alone.getTextBottom() - 400);
        const wrong = [
            before === 0 || "an ascent before it is drawn",
            ascent > level.getFirstRowAscent() || "the ascent of the large text",
            Math.abs(lower - (ascent - level.getFirstRowAscent())) < 0.01 || `lower by ${lower}`,
            alone.getTextBottom() < spaced.getTextBottom() || "an empty line between paragraphs",
            text.includes("prefix") || "the joined word",
            (text.includes("1.") && text.includes("2.")) || "the labels",
        ].filter((w) => w !== true);
        const name = "draw: a TextFrame in the word processor's layout";
        wrong.length === 0 ? pass(name) : fail(name, wrong.join(", "));
        verapdf(name, file);
    }
    {
        // Barcodes, as examples/barcodes_draw.rs draws them with the engine's
        // own functions: the same PDF
        const name = "draw: barcodes and a QR code";
        const doc = await PDF.create({ title: "Barcodes" });
        const font = new Font(doc, "Plex Sans");
        const page = new Page(doc, Letter.PORTRAIT);
        const codes = [
            [draw.Barcode.EAN_13, "012345678901", 50, 50, 0.75, 50, true, 0],
            [draw.Barcode.UPC_A, "01234567890", 250, 50, 1, 50, true, 0],
            [draw.Barcode.CODE_128, "PDFjet 9.2.7", 50, 200, 1, 40, true, 0],
            [draw.Barcode.CODE_128, "Hello, World!", 300, 200, 0.75, 80, false, "navy"],
        ];
        let ends = [];
        for (const [type, text, x, y, module, factor, digits, color] of codes) {
            const code = new draw.Barcode(type, text).setLocation(x, y).setModuleLength(module)
                .setBarHeightFactor(factor).setModuleColor(color).setAltDescription(text);
            if (digits) code.setFont(font);
            ends.push(code.drawOn(page));
        }
        ends.push(new draw.QRCode("https://pdfjet.com", draw.ErrorCorrectionLevel.H).setLocation(50, 350)
            .setModuleLength(3).setModuleColor(0x000080).setAltDescription("pdfjet.com").drawOn(page));
        const [qx, qy] = ends[4];
        qx > 50 && qx - 50 === qy - 350 && ends[3][1] === 260
            ? pass(`${name}: their bottom right corners`)
            : fail(`${name}: their corners`, JSON.stringify(ends));
        const file = path.join(work, "barcodes.pdf");
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, "barcodes-native.pdf");
        execFileSync("cargo", ["run", "-q", "--release", "--example", "barcodes_draw", native], {
            cwd: path.join(here, ".."),
        });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        verapdf(name, file);
    }
    {
        // Check boxes and radio buttons, as examples/buttons_draw.rs draws
        // them with the engine's own: the same PDF
        const name = "draw: check boxes and radio buttons";
        const { CheckBox, RadioButton, Mark } = draw;
        const doc = await PDF.create({ title: "Buttons" });
        const font = new Font(doc, "Plex Sans", { size: 11 });
        const page = new Page(doc, Letter.PORTRAIT);
        const boxes = [
            new CheckBox(font, "Java").setLocation(50, 50).check(Mark.CHECK).setCheckmarkColor("blue"),
            new CheckBox(font, "Go").setLocation(50, 75).check(Mark.X).setBorderColor(0x4d4d4d).setFontSize(18),
            new CheckBox(font, "pdfjet.com").setLocation(50, 110).setURIAction("https://pdfjet.com")
                .setAltDescription("The site").setActualText("The site"),
            new CheckBox(font).setLocation(50, 135),
            new RadioButton(font, "Yes").setLocation(50, 160).select(),
            new RadioButton(font, "No").setLocation(50, 185),
        ];
        const measured = boxes.map((box) => box.drawOn(null));
        const drawn = boxes.map((box) => box.drawOn(page));
        JSON.stringify(measured) === JSON.stringify(drawn) && drawn.every(([x, y]) => x > 50 && y > 50)
            ? pass(`${name}: drawOn(null) measures them`)
            : fail(`${name}: measured`, JSON.stringify([measured, drawn]));
        const file = path.join(work, "buttons.pdf");
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, "buttons-native.pdf");
        execFileSync("cargo", ["run", "-q", "--release", "--example", "buttons_draw", native], {
            cwd: path.join(here, ".."),
        });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        verapdf(name, file);
    }
    const qb = await PDF.create({ title: "t" });
    {
        // Paths, as examples/path_draw.rs draws them with the engine's Path:
        // the same PDF. The square's first point is in it twice, and
        // scaleBy scales it once, as Java's
        const name = "draw: paths";
        const { Path, Point, CapStyle, JoinStyle } = draw;
        const doc = await PDF.create({ title: "Paths" });
        const page = new Page(doc, Letter.PORTRAIT);
        const shape = (...points) => {
            const p = new Path();
            for (const [x, y, c] of points) p.add(new Point(x, y, c));
            return p;
        };
        const C = Point.CONTROL_POINT_C;
        const ends = [
            shape([0, 100], [50, 0], [100, 100]).setStrokeColor(0x006400).setFillShape(true).setLocation(50, 50),
            shape([0, 0], [80, 60], [160, 0], [240, 60]).setStrokeColor("blue").setStrokeWidth(4)
                .setStrokeDashPattern("[8 6] 0").setLineCapStyle(CapStyle.ROUND).setLineJoinStyle(JoinStyle.ROUND)
                .setLocation(250, 70),
            shape([50, 20], [50, -10, C], [0, -10, C], [0, 30], [0, 60, C], [40, 70, C], [50, 100], [60, 70, C],
                [100, 60, C], [100, 30], [100, -10, C], [50, -10, C], [50, 20])
                .setStrokeColor("#8b0000").setStrokeWidth(2).setClosed(true).setLocation(50, 250),
            shape([0, 0], [60, 80, Point.CONTROL_POINT_V], [120, 0], [180, 80, Point.CONTROL_POINT_Y], [240, 0])
                .setStrokeWidth(1).setLocation(250, 260),
        ].map((p) => p.drawOn(page));
        const corner = new Point(0, 0);
        const square = new Path().add(corner).add(new Point(40, 0)).add(new Point(40, 30)).add(new Point(0, 30))
            .add(corner).scaleBy(2).setStrokeColor(0x800080).setStrokeWidth(1.5).setLineJoinStyle(JoinStyle.BEVEL)
            .setLocation(50, 450);
        ends.push(square.drawOn(page));
        JSON.stringify(ends) === JSON.stringify([[150, 150], [490, 130], [150, 350], [490, 340], [130, 510]])
            ? pass(`${name}: the largest x and y of their points`)
            : fail(`${name}: their ends`, JSON.stringify(ends));
        const file = path.join(work, "paths.pdf");
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, "paths-native.pdf");
        execFileSync("cargo", ["run", "-q", "--release", "--example", "path_draw", native], {
            cwd: path.join(here, ".."),
        });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        verapdf(name, file);
    }
    {
        // SVGs, as examples/svg_draw.rs draws them with the engine's
        // SvgImage: the same PDF. The shapes read once, drawn twice
        const name = "draw: SVG images";
        const images = path.join(here, "..", "testdata", "markdown-images");
        const files = [path.join(images, "chart.svg"), path.join(here, "..", "json-examples", "logo.svg"),
            path.join(images, "shapes.svg")];
        const doc = await PDF.create({ title: "SVG images" });
        const page = new Page(doc, Letter.PORTRAIT);
        const chart = new draw.SVGImage(doc, fs.readFileSync(files[0], "utf8"));
        const logo = new draw.SVGImage(doc, fs.readFileSync(files[1]));
        const shapes = new draw.SVGImage(doc, fs.readFileSync(files[2]));
        const ends = [
            chart.setLocation(50, 50).setAltDescription("A bar chart").drawOn(page),
            logo.scaleBy(2).setLocation(50, 400).setAltDescription("Acme Consulting").drawOn(page),
            shapes.setLocation(350, 400).setAltDescription("Shapes").drawOn(page),
            shapes.scaleBy(0.5).setLocation(350, 600).setAltDescription("Shapes, smaller").drawOn(page),
        ];
        const [x, y] = ends[3];
        x === 350 + shapes.getWidth() && y === 600 + shapes.getHeight()
            ? pass(`${name}: their bottom right corners`)
            : fail(`${name}: their corners`, JSON.stringify(ends));
        const file = path.join(work, "svgs.pdf");
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, "svgs-native.pdf");
        execFileSync("cargo", ["run", "-q", "--release", "--example", "svg_draw", ...files, native], {
            cwd: path.join(here, ".."),
        });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        verapdf(name, file);
    }
    {
        // A table, as examples/table_draw.rs draws it with the engine's
        // Table: the same PDF, over the pages it takes, a line under it
        const name = "draw: a Table";
        const { Table, Cell } = draw;
        const words = ["Bolts", "Washers, steel", "Hinges", "Brackets, angled", "Screws, wood", "Rivets"];
        const money = (cents) => `${Math.floor(cents / 100)}.${String(cents % 100).padStart(2, "0")}`;
        const rows = [["Item", "Description", "Quantity", "Price"]];
        let total = 0;
        for (let i = 0; i < 90; i++) {
            const [quantity, cents] = [((i * 7) % 13) + 1, (((i * 37) % 900) + 100) * 10 + (i % 10)];
            total += quantity * cents;
            const description = i === 4
                ? "Brackets, angled, galvanized, for shelves and frames, in boxes of fifty"
                : words[i % words.length];
            rows.push([`Item ${i + 1}`, description, String(quantity), money(cents)]);
        }
        rows.push(["Total", "", "", money(total)]);
        const doc = await PDF.create({ title: "Items" });
        const regular = new Font(doc, "Plex Sans", { size: 9 });
        const semibold = new Font(doc, "Plex Sans", { weight: 600, size: 9 });
        const page = new Page(doc, Letter.PORTRAIT);
        new TextLine(semibold, "Items").setStructureType("H1").setFontSize(16).setLocation(50, 60).drawOn(page);
        const last = rows.length - 1;
        const data = rows.map((row, r) => row.map((text) => {
            const cell = new Cell(r === last ? semibold : regular, text);
            return r > 0 && r % 2 === 0 ? cell.setBackgroundColor(0xf0f0f0) : cell;
        }));
        const table = new Table().setTableData(data).setNumberOfFooterRows(1)
            .setHeaderRowStyle(semibold, "white", "navy").autoAdjustColumnWidths().setColumnWidth(1, 200)
            .rightAlignNumbers().setCellBorderColor(0xc0c0c0).setLocation(50, 50).setFirstPageTopMargin(90)
            .setBottomMargin(50);
        const [, endY] = table.drawOn(page);
        const pages = table.getPages();
        pages.length === 3 && pages[0] === page
            ? pass(`${name}: its 3 pages, the first the page given`)
            : fail(`${name}: its pages`, `${pages.length}`);
        new TextLine(regular, "Prices in dollars, before tax.").setLocation(50, endY + 20).drawOn(pages.at(-1));
        const file = path.join(work, "table.pdf");
        fs.writeFileSync(file, doc.complete());
        const native = path.join(work, "table-native.pdf");
        execFileSync("cargo", ["run", "-q", "--release", "--example", "table_draw", native], {
            cwd: path.join(here, ".."),
        });
        same(fs.readFileSync(file)) === same(fs.readFileSync(native))
            ? pass(`${name}: the native engine's PDF`)
            : fail(name, "not the native engine's PDF");
        verapdf(name, file);
    }
    const qp = await PDF.create({ title: "t" });
    const line = () => new draw.Path().add(new draw.Point(0, 0)).add(new draw.Point(9, 9));
    refusedDraw("a dash pattern that is not one", () => {
        line().setStrokeDashPattern("[3 3] 0 d 1 0 0 RG").drawOn(new Page(qp));
    }, "a dash pattern is");
    refusedDraw("a curve without the point it ends at", () => {
        line().add(new draw.Point(5, 5, draw.Point.CONTROL_POINT_V)).drawOn(new Page(qp));
    }, "cannot end on a control point");
    refusedDraw("an SVG that is not one", () => new draw.SVGImage(qp, "<svg><g></svg>"), "parsing SVG: The element g");
    const tiny = '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>';
    refusedDraw("an SVG without its alt description", () => {
        new draw.SVGImage(qp, tiny).drawOn(new Page(qp));
    }, "altDescription: an SVG needs one");
    refusedDraw("an image without its alt description", () => {
        const bytes = fs.readFileSync(path.join(here, "../tests/testdata/images/plain-oddg5x7.png"));
        new Image(qp, bytes).setAltDescription(" ").drawOn(new Page(qp));
    }, "altDescription: an image needs one");
    refusedDraw("an SVG scaled by nothing", () => {
        new draw.SVGImage(qp, tiny).scaleBy(0).setAltDescription("x").drawOn(new Page(qp));
    }, "scale: more than 0");
    refusedDraw("a table on a page already written", () => {
        const before = new Page(qp);
        new Page(qp);
        new draw.Table().setTableData([[new draw.Cell(new Font(qp, "Plex Sans"), "a")]]).drawOn(before);
    }, "The page was already written");
    refusedDraw("a table's footer rows that are not there", () => {
        const c = new draw.Cell(new Font(qp, "Plex Sans"), "a");
        new draw.Table().setTableData([[c]]).setNumberOfFooterRows(2).drawOn(new Page(qp));
    }, "footerRows: a number of rows after the header");
    // The review of 13 December 2026: each of these trapped the module, drew
    // a wrong PDF, or drew in another PDF's font; the module goes on after
    {
        const r = await PDF.create({ title: "Reviewed" });
        const font = new Font(r, "Plex Sans", { size: 10 });
        const page = new Page(r);
        // Cells set alike share a style, sent once: a cell set with a value
        // that is not one is still refused, not given another cell's style
        refusedDraw("a cell's color \"255\" beside cells of 255", () => {
            const c = (color) => new draw.Cell(font, "A").setTextColor(color);
            new draw.Table().setTableData([[c(255)], [c(255)], [c("255")]]).drawOn(page);
        }, "color");
        refusedDraw("a cell's border shown \"yes\" beside cells shown true", () => {
            const c = (visible) => new draw.Cell(font, "A").setBorder(draw.Border.TOP, visible);
            new draw.Table().setTableData([[c(true)], [c("yes")]]).drawOn(page);
        }, "borders");
        refusedDraw("a TextFrame's paragraph as an Artifact", () => {
            new draw.TextFrame([new draw.Paragraph(new TextLine(font, "Page 1")).setStructureType(StructElem.ARTIFACT)])
                .drawOn(page);
        }, "not an Artifact");
        refusedDraw("a table with an empty row", () => {
            new draw.Table().setTableData([[new draw.Cell(font, "A")], []]).drawOn(page);
        }, "each row as many cells as the header");
        refusedDraw("a BigTable of more widths than columns", () => {
            new draw.BigTable(r, font, font).setTableData(["A", "B"], [["1", "2"]]).setColumnWidths(100, 100, 100)
                .setFirstPage(page, 50).complete();
        }, "2 columns and 3 widths");
        refusedDraw("a BigTable's alignment of a column past any", () => {
            new draw.BigTable(r, font, font).setTableData(["A"], [["1"]]).setTextAlignment(4294967295, "right")
                .setFirstPage(page, 50).complete();
        }, "no column 4294967295");
        refusedDraw("a line of a color that is not one", () => {
            new Line(0, 0, 100, 0).setColor("#12345").drawOn(page);
        }, "color");
        refusedDraw("NaN", () => new TextLine(font, "x").setLocation(10, undefined + 10).drawOn(page), "y: a number");
        refusedDraw("Infinity", () => new Rect(0, 0, 1 / 0, 20).drawOn(page), "width: a number, not Infinity");
        const end = new draw.Path().drawOn(page);
        JSON.stringify(end) === "[0,0]" ? pass("draw: an empty path draws nothing") : fail("empty path", `${end}`);
        const other = await PDF.create({ title: "Other" });
        const theirs = new Font(other, "Plex Sans");
        refusedDraw("a font of another PDF", () => new TextLine(theirs, "x").drawOn(page), "of another PDF");
        refusedDraw("an image of another PDF", () => {
            const png = fs.readFileSync(path.join(here, "../tests/testdata/images/plain-oddg5x7.png"));
            new Image(other, png).setAltDescription("x").drawOn(page);
        }, "of another PDF");
        refusedDraw("a BigTable's first page of another PDF", () => {
            new draw.BigTable(r, font, font).setFirstPage(new Page(other), 50);
        }, "of another PDF");
        other.close();
        // A font set after the line is made is drawn at its own size
        const big = new Font(r, "Plex Sans", { size: 20 });
        const line = new TextLine(font, "Total").setFont(big);
        line.getWidth() === big.stringWidth("Total")
            ? pass("draw: a TextLine's new font at its own size")
            : fail("setFont's size", `${line.getWidth()}`);
        // Two Fonts of one face: the kerning of one is not the other's
        const kerned = new Font(r, "Plex Sans", { size: 40, kerning: true });
        const plain = new Font(r, "Plex Sans", { size: 40 });
        kerned.stringWidth("AVATAR") < plain.stringWidth("AVATAR")
            ? pass("draw: two Fonts of one face, kerned and not")
            : fail("fonts of one face", "one kerning");
        new TextLine(font, "The module goes on.").setLocation(50, 50).drawOn(page);
        const done = path.join(work, "reviewed.pdf");
        fs.writeFileSync(done, r.complete());
        verapdf("draw: a PDF after every refusal", done);
    }
    refusedDraw("a cap style that is not one", () => {
        line().setLineCapStyle("flat").drawOn(new Page(qp));
    }, "lineCapStyle: butt, round or square");
    const bars = (type, text) => new draw.Barcode(type, text).setAltDescription("a code");
    refusedDraw("a barcode without its alt description", () => {
        new draw.Barcode(draw.Barcode.CODE_128, "x").drawOn(new Page(qb));
    }, "a barcode needs one, what it shows");
    refusedDraw("an EAN-13 of a wrong check digit", () => {
        bars(draw.Barcode.EAN_13, "0123456789019").drawOn(new Page(qb));
    }, "the check digit of 0123456789019 is 2");
    refusedDraw("a UPC-A of letters", () => bars(draw.Barcode.UPC_A, "abc").drawOn(new Page(qb)), "11 digits");
    refusedDraw("a check box's mark that is not one", () => {
        new draw.CheckBox(new Font(qb, "Plex Sans"), "x").check("y").drawOn(new Page(qb));
    }, "mark: check or x");
    refusedDraw("a QR code's error correction that is not one", () => {
        new draw.QRCode("x", "X").setAltDescription("x").drawOn(new Page(qb));
    }, "errorCorrection: L, M, Q or H");
    try {
        new draw.Barcode("ean8", "1234567");
        fail("draw refuses a barcode type that is not one", "drawn");
    } catch (e) {
        e instanceof TypeError ? pass("draw refuses a barcode type that is not one") : fail("barcode type", e.message);
    }
    {
        // Two Fonts of one face at two sizes are two fonts, as Java's: a
        // BigTable takes them (refused before 13 December 2026, as one font)
        const header = new Font(untitledBig, "Plex Sans", { size: 9 });
        const smaller = new Font(untitledBig, "Plex Sans", { size: 8 });
        new draw.BigTable(untitledBig, header, smaller).setTableData(["a"], [["1"]]).complete();
        pass("draw: a BigTable's header and rows in two Fonts of one face, at two sizes");
    }

    const untitled = await PDF.create({ title: " " });
    new Page(untitled);
    refusedDraw("a PDF with no title", () => untitled.complete(), "title");

    // A load of another module under way, not awaited: PDF.create waits for
    // it, as pdf() does, and the PDF is the new module's (13 December 2026:
    // it was the old one's, gone at its next call). The core's own bytes
    // stand for another module
    {
        const loading = draw.init(fs.readFileSync(path.join(here, "pdfjet.wasm")));
        const late = await PDF.create({ title: "After a load" });
        await loading;
        try {
            new TextLine(new Font(late, "Plex Sans"), "x").setLocation(9, 9).drawOn(new Page(late));
            late.complete();
            pass("draw: PDF.create waits for a module being loaded");
        } catch (e) {
            fail("draw: PDF.create during a load", e.message);
        }
    }
}

// Editing PDFs, PDF.edit(): the pages of a PDF read left out, reordered,
// turned and drawn on, a new page between them, and the title kept
{
    const { PDF, Font, Page, TextLine, Letter, BigTable } = await import("./draw.js");
    const source = await PDF.create({ title: "Three pages" });
    const font = new Font(source, "Plex Sans", { size: 20 });
    for (const text of ["One", "Two", "Three"]) {
        new TextLine(font, text).setLocation(50, 100).drawOn(new Page(source, Letter.PORTRAIT));
    }
    const bytes = source.complete();

    const pdf = await PDF.edit();
    const doc = pdf.read(bytes);
    const stamp = new Font(pdf, "Plex Sans", { weight: 700, size: 30 });
    const [three, one] = pdf.merge(doc, 3, 1);
    new TextLine(stamp, "PAID").setLocation(300, 100).drawOn(three);
    new TextLine(stamp, "Inserted").setLocation(50, 100).drawOn(new Page(pdf, Letter.PORTRAIT));
    pdf.mergeExcept(doc, 1, 3);
    one.setRotation(one.getRotation() + 90);
    one.setRotation(45); // Ignored
    pdf.setAuthor("Reviewer");
    const rotation = one.getRotation();
    const file = path.join(work, "edited.pdf");
    fs.writeFileSync(file, pdf.complete());
    const pages = execFileSync("pdftotext", ["-layout", file, "-"], { encoding: "utf8" })
        .split("\f")
        .slice(0, 4)
        .map((p) => p.replace(/\s+/g, " ").trim());
    const info = execFileSync("pdfinfo", [file], { encoding: "utf8" });
    const expected = ["Three PAID", "One", "Inserted", "Two"];
    isDeepStrictEqual(pages, expected) && rotation === 90 && /Title:\s+Three pages/.test(info)
            && /Author:\s+Reviewer/.test(info) && /Page rot:\s+0/.test(info)
        ? pass("edit: pages reordered, deleted, inserted, turned and stamped, the title kept")
        : fail("edit", `${JSON.stringify(pages)}, rotation ${rotation}\n${info}`);

    const refused = (name, fn, words) => {
        try {
            fn();
            fail(`edit refuses ${name}`, "not refused");
        } catch (e) {
            String(e.message).includes(words) ? pass(`edit refuses ${name}`) : fail(`edit refuses ${name}`, e.message);
        }
    };
    const other = await PDF.edit();
    const read = other.read(bytes);
    refused("a page the PDF does not have", () => other.mergeExcept(read, 4), "no page 4");
    refused("a page listed twice", () => other.merge(read, 1, 1), "listed twice");
    refused("a PDF that is not one", () => other.read(new Uint8Array([1, 2, 3])), "");
    const plex = new Font(other, "Plex Sans");
    refused("a BigTable", () => new BigTable(other, plex, plex).setTableData(["a"], [["1"]]).complete(), "BigTable");
    other.close();
    const made = await PDF.create({ title: "t" });
    refused("read by a PDF made with create", () => made.read(bytes), "PDF.edit()");
    made.close();
}

fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? "All pass." : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
