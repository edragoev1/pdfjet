// @pdfjet/core: accessible PDFs from JSON. In Node, Deno and the browser the
// module is loaded at the first pdf(); init() loads it sooner, or from
// elsewhere (a URL, a Response, bytes, a WebAssembly.Module).
import { PdfjetError, ready, restarted, setModule, sign as signPdf, write } from "./core.js";
export { prepareFont, prepareImage, PreparedFont, PreparedImage, setVariableFontCacheSize } from "./core.js";
import { BaseBuilder } from "./builder.js";

export { PdfjetError };
export { bold, color, italic, link, run } from "./builder.js";

let loading = null;

// The module compiled, and an instance of it: the module is kept, to make a
// new instance if the engine stops
async function instantiate(source) {
    let module = source instanceof WebAssembly.Module ? source : null;
    // Bytes are compiled as they are, Response not looked at: in Node the
    // first look at it loads Node's fetch, 17 ms of a first pdf()'s 45
    const bytes = source instanceof ArrayBuffer || ArrayBuffer.isView(source);
    if (module === null && !bytes && typeof Response !== "undefined" && source instanceof Response) {
        if (!source.ok) throw new Error(`PDFjet: the WebAssembly module was not loaded: ${source.status} ${source.url}`);
        // Streaming needs the server to say application/wasm; without it,
        // the bytes read whole
        if (WebAssembly.compileStreaming && source.headers.get("content-type")?.startsWith("application/wasm")) {
            module = await WebAssembly.compileStreaming(source);
        } else {
            source = await source.arrayBuffer();
        }
    }
    module ??= await WebAssembly.compile(source);
    return [await WebAssembly.instantiate(module, {}), module];
}

async function defaultSource() {
    const url = new URL("./pdfjet.wasm", import.meta.url);
    if (url.protocol === "file:") {
        const { readFile } = await import("node:fs/promises");
        return readFile(url);
    }
    return fetch(url);
}

// Each load asked for, counted: a load that ends after a later one was asked
// for is not set, so the module last given is the one used
let asked = 0;

// init() without a module loads the core's own, once; init() given a module,
// such as PDFjet Pro's, loads it, in place of whatever was loaded before, so
// that a pdf() before it (which loads the core's) never leaves Pro off
export function init(source) {
    if (source === undefined && loading) return loading;
    const n = ++asked;
    const load = (async () => {
        let s = source ?? (await defaultSource());
        if (typeof s === "string" || s instanceof URL) s = await fetch(s);
        const [instance, module] = await instantiate(s);
        if (n === asked) setModule(instance, module);
    })();
    loading = load;
    load.catch(() => {
        if (loading === load) loading = null;
    });
    return load;
}

/** A load of a module under way, which a PDF waits for: internal */
export function loadingModule() {
    return loading;
}

export async function pdf(document, options) {
    if (restarted()) await restarted();
    if (!ready() || loading) await init();
    const out = write(document, options);
    return options?.sign ? signPdf(out, options.sign) : out;
}

/** A PDF signed, PAdES B-B to B-LTA, by an incremental update: PDFjet Pro's module */
export async function sign(pdfBytes, options) {
    if (restarted()) await restarted();
    if (!ready() || loading) await init();
    return signPdf(pdfBytes, options);
}

/** A document built a step at a time: heading, paragraph, table, image... then pdf(). */
export class DocumentBuilder extends BaseBuilder {
    pdf(options) {
        const built = this.build(options);
        return pdf(built.document, built.options);
    }
}
