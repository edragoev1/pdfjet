// @pdfjet/core for Cloudflare Workers: the module imported, as Wrangler
// bundles a .wasm, and ready before the first request.
import wasm from "./pdfjet.wasm";
import { PdfjetError, restarted, setModule, sign as signPdf, write } from "./core.js";
import { BaseBuilder } from "./builder.js";

export { PdfjetError };
export { bold, color, italic, link, run } from "./builder.js";
export { prepareFont, prepareImage, PreparedFont, PreparedImage } from "./core.js";

setModule(new WebAssembly.Instance(wasm, {}), wasm);

// Another module in place of the bundled one, as Wrangler imports a .wasm
// (a WebAssembly.Module) or made already: PDFjet Pro's pdfjet_pro.wasm. With
// none, the bundled one stays (until 2 December 2026 the module given was
// ignored, and Pro could not run in a Worker)
export async function init(module) {
    if (module instanceof WebAssembly.Instance) setModule(module);
    else if (module instanceof WebAssembly.Module) setModule(new WebAssembly.Instance(module, {}), module);
    else if (module !== undefined) throw new TypeError("PDFjet: in a Worker, init() takes the WebAssembly.Module of an imported .wasm");
}

export async function pdf(document, options) {
    if (restarted()) await restarted();
    const out = write(document, options);
    return options?.sign ? signPdf(out, options.sign) : out;
}

/** A PDF signed, PAdES B-B or B-T, by an incremental update: PDFjet Pro's module */
export async function sign(pdfBytes, options) {
    if (restarted()) await restarted();
    return signPdf(pdfBytes, options);
}

/** A document built a step at a time: heading, paragraph, table, image... then pdf(). */
export class DocumentBuilder extends BaseBuilder {
    pdf(options) {
        const built = this.build(options);
        return pdf(built.document, built.options);
    }
}
