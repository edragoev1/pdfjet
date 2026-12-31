// @pdfjet/core/pro: the same API, without the core's own module, for PDFjet
// Pro, whose module init() is given and which holds all of the core. In
// Cloudflare Workers the core's .wasm then stays out of the bundle; anywhere
// else it is simply never loaded.
import { PdfjetError, ready, restarted, setModule, sign as signPdf, write } from "./core.js";
import { BaseBuilder } from "./builder.js";

export { PdfjetError };
export { bold, color, italic, link, run } from "./builder.js";
export { prepareFont, prepareImage, PreparedFont, PreparedImage } from "./core.js";

let loading = null;

// An instance, and the module it was made of, kept to make a new instance
// if the engine stops; an instance given is used as it is, with no module
async function instantiate(source) {
    if (source instanceof WebAssembly.Instance) return [source, null];
    if (source instanceof WebAssembly.Module) return [new WebAssembly.Instance(source, {}), source];
    let module = null;
    if (typeof Response !== "undefined" && source instanceof Response) {
        if (!source.ok) throw new Error(`PDFjet: the WebAssembly module was not loaded: ${source.status} ${source.url}`);
        if (WebAssembly.compileStreaming && source.headers.get("content-type")?.startsWith("application/wasm")) {
            module = await WebAssembly.compileStreaming(source);
        } else {
            source = await source.arrayBuffer();
        }
    }
    module ??= await WebAssembly.compile(source);
    return [await WebAssembly.instantiate(module, {}), module];
}

/** PDFjet Pro's module: a WebAssembly.Module (Wrangler's import of a .wasm), its bytes, a URL or a Response */
export function init(source) {
    if (source === undefined) return Promise.reject(new TypeError("PDFjet: @pdfjet/core/pro has no module of its own; give init() PDFjet Pro's pdfjet_pro.wasm"));
    loading = (async () => {
        let s = source;
        if (typeof s === "string" || s instanceof URL) s = await fetch(s);
        const [instance, module] = await instantiate(s);
        setModule(instance, module);
    })();
    loading.catch(() => (loading = null));
    return loading;
}

export async function pdf(document, options) {
    if (restarted()) await restarted();
    if (!ready()) {
        if (!loading) throw new Error("PDFjet: call init() with PDFjet Pro's module before pdf(); @pdfjet/core/pro has no module of its own");
        await loading;
    }
    const out = write(document, options);
    return options?.sign ? signPdf(out, options.sign) : out;
}

/** A PDF signed, PAdES B-B to B-LTA, by an incremental update */
export async function sign(pdfBytes, options) {
    if (restarted()) await restarted();
    if (!ready()) {
        if (!loading) throw new Error("PDFjet: call init() with PDFjet Pro's module before sign(); @pdfjet/core/pro has no module of its own");
        await loading;
    }
    return signPdf(pdfBytes, options);
}

/** A document built a step at a time: heading, paragraph, table, image... then pdf(). */
export class DocumentBuilder extends BaseBuilder {
    pdf(options) {
        const built = this.build(options);
        return pdf(built.document, built.options);
    }
}
