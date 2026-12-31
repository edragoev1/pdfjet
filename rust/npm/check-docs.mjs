// check-docs.mjs: the samples of llms.txt and README.md run against this
// package, as check-llms.sh runs those of the other ports. Every ```ts block
// is first checked by tsc against index.d.ts, as a user's editor checks it (a
// block that is a part of a program has the imports and the document it
// needs declared before it); then each that imports "@pdfjet/core" and makes
// a PDF is run by node as a .ts file, in a folder of its own with the logo of
// ../../json-examples, and each PDF it writes checked by veraPDF as PDF/A-3a
// and PDF/UA-1. A block that needs files of your own (fonts, images other
// than the logo) is not run: its name says so.
//
//   ./build.sh && node check-docs.mjs   # Node 22.18 or later
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const work = fs.mkdtempSync(path.join(os.tmpdir(), "pdfjet-docs-"));
// @pdfjet/core as npm installs it, once for all the samples, so that what
// a sample reads of the package, @pdfjet/core/fonts/..., is found as a
// user's program finds it
fs.mkdirSync(path.join(work, "node_modules/@pdfjet"), { recursive: true });
fs.symlinkSync(here, path.join(work, "node_modules/@pdfjet/core"));
fs.writeFileSync(path.join(work, "package.json"), '{ "type": "module" }\n');
let failed = 0;
let ran = 0;
const docs = ["llms.txt", "README.md"].map((file) => {
    const text = fs.readFileSync(path.join(here, file), "utf8");
    return { file, blocks: [...text.matchAll(/```ts\n([\s\S]*?)```/g)].map((m) => m[1]) };
});

// The types: every block a module of its own, compiled together
const tsc = path.join(here, "node_modules/.bin/tsc");
const typed = path.join(work, "types");
fs.mkdirSync(typed);
const given = [
    'import { pdf, type Document } from "@pdfjet/core";',
    'import { readFile } from "node:fs/promises";',
    "declare const document: Document;",
    "declare const invoice: Document;",
    "",
].join("\n");
const names = [];
for (const { file, blocks } of docs) {
    for (const [i, block] of blocks.entries()) {
        const name = `${file.replace(".", "-")}-${i + 1}.ts`;
        // A whole program imports the package or its classes, @pdfjet/core/draw
        const whole = /^import .* from "@pdfjet\/core(\/draw)?";$/m.test(block);
        fs.writeFileSync(path.join(typed, name), (whole ? "" : given) + block);
        names.push(name);
    }
}
try {
    const flags = ["--noEmit", "--strict", "--module", "nodenext", "--target", "es2022", "--lib", "es2023,dom"];
    const types = ["--types", "node", "--typeRoots", path.join(here, "node_modules/@types")];
    execFileSync(tsc, [...flags, ...types, ...names], { cwd: typed, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    console.log(`PASS  types: ${names.length} blocks`);
} catch (e) {
    failed++;
    console.log(`FAIL  types:\n${String(e.stdout).trim()}`);
}

for (const { file, blocks } of docs) {
    for (const [i, block] of blocks.entries()) {
        const name = `${file}#${i + 1}`;
        // Run: a block that imports the package and writes a PDF, or shows a
        // refusal; not those of a Worker, a browser, or files of your own
        const runnable = block.includes('from "@pdfjet/core"') && /writeFile\(|PdfjetError\)\) throw/.test(block) && !/Brand-|IBMPlexSansJP|export default|init\(/.test(block);
        if (!runnable) {
            console.log(`SKIP  ${name}: a Worker, a browser, or files of your own`);
            continue;
        }
        ran++;
        const dir = path.join(work, `${file}-${i + 1}`);
        fs.mkdirSync(dir);
        fs.copyFileSync(path.join(here, "../json-examples/logo.svg"), path.join(dir, "logo.svg"));
        // The fonts of the samples in Hebrew and Arabic, as a user downloads them
        for (const family of ["IBMPlexSansArabic", "IBMPlexSansHebrew"]) {
            const folder = path.join(here, "../testdata/fonts", family);
            for (const otf of fs.readdirSync(folder).filter((f) => f.endsWith(".otf"))) {
                fs.copyFileSync(path.join(folder, otf), path.join(dir, otf));
            }
        }
        fs.writeFileSync(path.join(dir, "sample.ts"), block);
        let out;
        try {
            out = execFileSync("node", ["sample.ts"], { cwd: dir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
        } catch (e) {
            failed++;
            console.log(`FAIL  ${name}: ${String(e.stderr).trim().split("\n").slice(-3).join(" ")}`);
            continue;
        }
        const pdfs = fs.readdirSync(dir).filter((f) => f.endsWith(".pdf"));
        if (pdfs.length === 0) {
            // A refusal: its message printed, as the comment of the block has it
            const said = [...block.matchAll(/\/\/ (.+)$/gm)].at(-1)?.[1];
            if (said && out.trim() === said.trim()) {
                console.log(`PASS  ${name}: ${out.trim()}`);
            } else {
                failed++;
                console.log(`FAIL  ${name}: printed "${out.trim()}", the comment says "${said}"`);
            }
            continue;
        }
        for (const p of pdfs) {
            for (const flavour of ["3a", "ua1"]) {
                let v = "";
                try {
                    v = execFileSync("verapdf", ["--flavour", flavour, "--format", "text", path.join(dir, p)], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
                } catch (e) {
                    v = e.stdout ?? "";
                }
                if (v.startsWith("PASS")) {
                    console.log(`PASS  ${name}: ${p}, veraPDF ${flavour}`);
                } else {
                    failed++;
                    console.log(`FAIL  ${name}: ${p}, veraPDF ${flavour}: ${v.split("\n")[0]}`);
                }
            }
        }
    }
}
fs.rmSync(work, { recursive: true });
console.log(failed === 0 ? `All pass (${ran} samples run).` : `${failed} failed.`);
process.exit(failed === 0 ? 0 : 1);
