// core.js: PDFjet's JSON drawn by the engine compiled to WebAssembly. The
// module is given once (setModule); then each document: its images and the
// user's fonts copied in, the JSON written, the PDF copied out.

let exports = null;
// The module the instance was made from, to make a new one if the engine
// stops (a WebAssembly trap: a panic of Rust, a fault of PDFjet's), and the
// making of it, which pdf() and sign() wait for
let moduleOf = null;
let restarting = null;
const utf8 = new TextEncoder();

// The version of the module's interface this file calls (wasm.rs's ABI)
const ABI = 2;

const versionOf = (n) => `${Math.floor(n / 1e6)}.${Math.floor(n / 1e3) % 1e3}.${n % 1e3}`;

export function setModule(instance, module = null) {
    const given = instance.exports;
    if (typeof given.pdfjet_abi !== "function" || given.pdfjet_abi() !== ABI) {
        throw new Error(typeof given.pdfjet_version === "function"
            ? `This WebAssembly module is PDFjet ${versionOf(given.pdfjet_version())}, made for another @pdfjet/core than this one: npm install @pdfjet/core@${versionOf(given.pdfjet_version())}`
            : "This WebAssembly module is not PDFjet's, or is of an older PDFjet than @pdfjet/core");
    }
    exports = given;
    moduleOf = module;
    // PDFjet Pro's module registers its part of the document once
    if (typeof exports.pro_init === "function") exports.pro_init();
}

export function ready() {
    return exports !== null;
}

/** The new instance being made after the engine stopped, or null */
export function restarted() {
    return restarting;
}

// A trap of the engine (WebAssembly.RuntimeError: unreachable, out of bounds)
// leaves its memory as it was when it stopped, and every later call would
// go wrong: the instance is dropped, a new one made of the same module, and
// the caller told, as a PdfjetError, that it is PDFjet's fault
function stopped(e) {
    if (!(e instanceof WebAssembly.RuntimeError)) return e;
    exports = null;
    const module = moduleOf;
    let next = "Give init() the module again before the next pdf()";
    if (module !== null) {
        restarting = WebAssembly.instantiate(module, {}).then((instance) => setModule(instance, module));
        restarting.then(() => (restarting = null), () => (restarting = null));
        next = "The engine was started again, and the next pdf() works";
    }
    return new PdfjetError(
        `PDFjet's engine stopped (${e.message}): a fault of PDFjet's, not of what was given; ` +
            `please send it to support@pdfjet.com. ${next}.`,
    );
}

function put(bytes) {
    const p = exports.alloc(bytes.length);
    new Uint8Array(exports.memory.buffer, p, bytes.length).set(bytes);
    return p;
}

function bytesOf(value, what) {
    if (value instanceof Uint8Array) return value;
    if (value instanceof ArrayBuffer) return new Uint8Array(value);
    if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
    throw new TypeError(`${what}: bytes (a Uint8Array or an ArrayBuffer)`);
}

// A pair of strings or bytes handed to one of the module's functions of
// (pointer, length, pointer, length), and let go after
function call2(fn, a, b) {
    const pa = put(a);
    const pb = put(b);
    try {
        return fn(pa, a.length, pb, b.length);
    } finally {
        exports.dealloc(pa, a.length);
        exports.dealloc(pb, b.length);
    }
}

// Bytes given to the module to keep, an image's or a file's: written into
// room it made, which it frees with the document (ABI 2), not copied again
function give(fn, id, bytes) {
    const pid = put(id);
    const pb = put(bytes);
    try {
        fn(pid, id.length, pb, bytes.length);
    } finally {
        exports.dealloc(pid, id.length);
    }
}

// A font or an image prepared once for many documents: its own copy of the
// bytes, given to each module instance that draws it once, at its first
// pdf(), and kept there under a number (kept_font, kept_image) until this
// object is collected. A module made again after a fault, or Pro's given
// after the core's, is given it again at its first use.
const releaseKept = new FinalizationRegistry(({ module, n }) => {
    try {
        module.deref()?.kept_free(n);
    } catch {
        // An instance that stopped: its memory goes with it
    }
});

class Prepared {
    #bytes;
    #numbers = new WeakMap();
    constructor(bytes, what) {
        this.#bytes = bytesOf(bytes, what).slice();
    }
    get bytes() {
        return this.#bytes;
    }
    // Its number in the module now loaded, given to it first if need be
    numberIn(module, keep) {
        let n = this.#numbers.get(module);
        if (n === undefined) {
            n = keep(put(this.#bytes), this.#bytes.length);
            this.#numbers.set(module, n);
            releaseKept.register(this, { module: new WeakRef(module), n });
        }
        return n;
    }
}

/** A font read once for many documents: pdf(document, { fonts: { text: prepared } }) */
export class PreparedFont extends Prepared {
    constructor(bytes) {
        super(bytes, "prepareFont");
    }
}

/** An image read once for many documents: a PNG, JPEG, BMP or WebP decoded and compressed once */
export class PreparedImage extends Prepared {
    constructor(bytes) {
        super(bytes, "prepareImage");
    }
}

/** A font's bytes made ready for many pdf() calls: copied and parsed once, not for each document */
export function prepareFont(bytes) {
    return new PreparedFont(bytes);
}

/** An image's bytes made ready for many pdf() calls: a PNG, JPEG, BMP or WebP read once, not for each document */
export function prepareImage(bytes) {
    return new PreparedImage(bytes);
}

// Whether the module keeps prepared fonts and images (an older one does not:
// they are then copied in for each document, as bytes are)
const keeps = () => typeof exports.kept_font === "function";

const FACES = { regular: "", bold: "/bold", italic: "/italic", boldItalic: "/boldItalic" };

const isBytes = (value) => value instanceof Uint8Array || value instanceof ArrayBuffer || ArrayBuffer.isView(value);

function useFont(key, prepared) {
    if (!keeps()) {
        call2(exports.doc_add_font, utf8.encode(key), prepared.bytes);
        return;
    }
    const n = prepared.numberIn(exports, exports.kept_font);
    const k = utf8.encode(key);
    const pk = put(k);
    try {
        if (exports.doc_use_font(pk, k.length, n) !== 0) throw new Error("PDFjet: a prepared font was let go");
    } finally {
        exports.dealloc(pk, k.length);
    }
}

function addFont(id, value) {
    if (value instanceof PreparedFont) {
        useFont(id, value);
        return;
    }
    if (isBytes(value) || value?.variable !== undefined) {
        call2(exports.doc_add_font, utf8.encode(id), faceBytes(value, `fonts.${id}`));
        return;
    }
    if (value === null || typeof value !== "object") throw new TypeError(`fonts.${id}: bytes, { variable, axes }, or { regular, bold, italic, boldItalic }`);
    for (const [face, bytes] of Object.entries(value)) {
        if (!(face in FACES)) throw new TypeError(`fonts.${id}.${face}: a face is regular, bold, italic or boldItalic`);
        if (bytes instanceof PreparedFont) {
            useFont(id + FACES[face], bytes);
            continue;
        }
        call2(exports.doc_add_font, utf8.encode(id + FACES[face]), faceBytes(bytes, `fonts.${id}.${face}`));
    }
}

// A face's bytes: its font's, or those of the instance of a variable font
function faceBytes(value, what) {
    return value?.variable !== undefined && !isBytes(value) ? instanceOf(value, what) : bytesOf(value, what);
}

// The instances of variable fonts made, kept by the font (its bytes, the same
// object each time) and the values of the axes: up to 4 MB, a dozen of IBM
// Plex Sans, or the size setVariableFontCacheSize sets, the one used least
// recently let go first. They are kept here,
// in JavaScript's memory, which is let go, not in the module's, which never
// shrinks. A Map keeps its keys in the order set: one used is set again, last.
const INSTANCES_BYTES = 4 << 20;
const instances = new Map();
let instancesBytes = 0;
let instancesLimit = INSTANCES_BYTES;

// Sets how many bytes of instances of variable fonts are kept, 4 MB unless
// set: more for a font whose instances are large, such as Noto Sans CJK, of
// 18 MB each, or 0 to keep none. Those used least recently are let go until
// those kept fit.
export function setVariableFontCacheSize(bytes) {
    if (typeof bytes !== "number" || !(bytes >= 0)) {
        throw new TypeError("setVariableFontCacheSize: a number of bytes, 0 or more");
    }
    instancesLimit = bytes;
    trimInstances(0);
}

// Lets go of the instances used least recently until those kept and the
// bytes more fit in the size
function trimInstances(more) {
    for (const [k, v] of instances) {
        if (instancesBytes + more <= instancesLimit) break;
        instances.delete(k);
        instancesBytes -= v.length;
    }
}
// A number for each ArrayBuffer of a variable font given, for the keys
const fontNumbers = new WeakMap();
let fontCount = 0;

function instanceOf({ variable, axes = {} }, what) {
    const font = bytesOf(variable, `${what}.variable`);
    if (axes === null || typeof axes !== "object") throw new TypeError(`${what}.axes: the values of the axes, as { wght: 350 }`);
    for (const [tag, v] of Object.entries(axes)) {
        if (typeof v !== "number" || Number.isNaN(v)) throw new TypeError(`${what}.axes.${tag}: a number`);
    }
    if (typeof exports.instance_font !== "function") {
        throw new PdfjetError(`${what}: this WebAssembly module makes no instances of variable fonts; it is of an older PDFjet`);
    }
    if (!fontNumbers.has(font.buffer)) fontNumbers.set(font.buffer, ++fontCount);
    const tags = Object.keys(axes).sort();
    const values = tags.map((t) => `${t}=${axes[t]}`).join(" ");
    const key = `${fontNumbers.get(font.buffer)} ${font.byteOffset} ${font.byteLength} ${values}`;
    const kept = instances.get(key);
    if (kept !== undefined) {
        instances.delete(key);
        instances.set(key, kept);
        return kept;
    }
    const json = utf8.encode(JSON.stringify(axes));
    const code = call2(exports.instance_font, font, json);
    const instance = takeResult();
    if (code !== 0) throw new PdfjetError(`${what}: ${new TextDecoder().decode(instance)}`);
    if (instance.length <= instancesLimit) {
        trimInstances(instance.length);
        instances.set(key, instance);
        instancesBytes += instance.length;
    }
    return instance;
}

// The result of the module's last call, copied out of its memory and let go
function takeResult() {
    const n = exports.result_pieces();
    let size = 0;
    for (let i = 0; i < n; i++) size += exports.result_len(i);
    const out = new Uint8Array(size);
    for (let i = 0, at = 0; i < n; i++) {
        const len = exports.result_len(i);
        out.set(new Uint8Array(exports.memory.buffer, exports.result_ptr(i), len), at);
        at += len;
    }
    exports.result_free();
    return out;
}

function uuid() {
    const b = new Uint8Array(16);
    crypto.getRandomValues(b);
    return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}

export class PdfjetError extends Error {
    constructor(message) {
        super(message);
        this.name = "PdfjetError";
    }
}

export function write(document, options) {
    try {
        return writeDocument(document, options);
    } catch (e) {
        throw stopped(e);
    }
}

function useImage(id, prepared) {
    if (!keeps()) {
        give(exports.doc_add_image, utf8.encode(id), prepared.bytes);
        return;
    }
    const n = prepared.numberIn(exports, exports.kept_image);
    const k = utf8.encode(id);
    const pk = put(k);
    let code;
    try {
        code = exports.doc_use_image(pk, k.length, n);
    } finally {
        exports.dealloc(pk, k.length);
    }
    if (code === 1) throw new Error("PDFjet: a prepared image was let go");
    if (code === 2) throw new PdfjetError(new TextDecoder().decode(takeResult()));
}

function writeDocument(document, options = {}) {
    if (exports === null) throw new Error("PDFjet: the WebAssembly module is not loaded yet: await init() first");
    const { images = {}, fonts = {}, files = {} } = options;
    const json = utf8.encode(typeof document === "string" ? document : JSON.stringify(document));
    try {
        for (const [id, bytes] of Object.entries(images)) {
            if (bytes instanceof PreparedImage) {
                useImage(id, bytes);
            } else {
                give(exports.doc_add_image, utf8.encode(id), bytesOf(bytes, `images.${id}`));
            }
        }
        for (const [id, value] of Object.entries(fonts)) addFont(id, value);
        for (const [id, bytes] of Object.entries(files)) {
            give(exports.doc_add_file, utf8.encode(id), bytesOf(bytes, `files.${id}`));
        }
    } catch (e) {
        exports.doc_clear();
        throw e;
    }
    const date = utf8.encode(new Date().toISOString().replace(/\.\d+Z$/, "Z"));
    const id = utf8.encode(uuid());
    const pj = put(json);
    const pd = put(date);
    const pu = put(id);
    let code;
    try {
        code = exports.write_document(pj, json.length, pd, date.length, pu, id.length);
    } finally {
        exports.dealloc(pj, json.length);
        exports.dealloc(pd, date.length);
        exports.dealloc(pu, id.length);
    }
    const out = takeResult();
    if (code !== 0) throw new PdfjetError(new TextDecoder().decode(out));
    return out;
}

// Signing, with PDFjet Pro's module: the PDF signed by an incremental update,
// PAdES baseline B-B, or B-T with a time stamp of an RFC 3161 authority. The module prepares the PDF and says what to sign;
// the signature is made here, by WebCrypto with the key, or by the caller's
// signer (a key service, a hardware module), and checked with the
// certificate's public key before the module writes it in.

const hexOf = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
const bytesOfHex = (text) => Uint8Array.from(text.match(/../g) ?? [], (h) => parseInt(h, 16));

function base64(bytes) {
    let text = "";
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(text);
}

// The certificates as PEM text: PEM, or DER bytes, or a list of either
function pemOf(certificates) {
    const list = Array.isArray(certificates) ? certificates : [certificates];
    return list.map((c, i) => {
        if (typeof c === "string") return c;
        const der = bytesOf(c, `sign.certificates[${i}]`);
        return `-----BEGIN CERTIFICATE-----\n${base64(der).replace(/.{64}/g, "$&\n")}\n-----END CERTIFICATE-----\n`;
    }).join("\n");
}

// The private key of PEM text: PKCS #8, unencrypted, as WebCrypto imports it
function pkcs8Of(text) {
    const block = /-----BEGIN ([A-Z ]+)-----([\s\S]*?)-----END \1-----/g;
    for (const [, label, body] of text.matchAll(block)) {
        if (label === "PRIVATE KEY") return Uint8Array.from(atob(body.replace(/\s+/g, "")), (c) => c.charCodeAt(0));
        if (label === "ENCRYPTED PRIVATE KEY") {
            throw new PdfjetError("sign.key: the key is encrypted; decrypt it first: openssl pkcs8 -in key.pem -out key-plain.pem");
        }
        if (label === "RSA PRIVATE KEY" || label === "EC PRIVATE KEY") {
            throw new PdfjetError(`sign.key: an ${label} is not PKCS #8, which WebCrypto reads: openssl pkcs8 -topk8 -nocrypt -in key.pem -out key-pkcs8.pem`);
        }
    }
    throw new PdfjetError("sign.key: no -----BEGIN PRIVATE KEY----- in the text");
}

// The WebCrypto algorithm of the signer's key, as the module describes it
function algorithmOf(described, rsaPss) {
    if (described.key === "EC") return { name: "ECDSA", namedCurve: described.curve, hash: described.hash };
    return { name: rsaPss ? "RSA-PSS" : "RSASSA-PKCS1-v1_5", hash: described.hash };
}

function signParameters(algorithm) {
    if (algorithm.name === "ECDSA") return { name: "ECDSA", hash: algorithm.hash };
    // The salt as long as the digest, as PAdES and Go's PDFSigner have it
    if (algorithm.name === "RSA-PSS") return { name: "RSA-PSS", saltLength: { "SHA-256": 32, "SHA-384": 48, "SHA-512": 64 }[algorithm.hash] };
    return { name: algorithm.name };
}

// An ECDSA signature as WebCrypto has it, r and s each as long as the
// curve's numbers: given so, or DER (a SEQUENCE of two INTEGERs), as key
// services give it
function ecdsaRaw(signature, curve) {
    const size = { "P-256": 32, "P-384": 48, "P-521": 66 }[curve];
    if (signature.length === 2 * size) return signature;
    const wrong = () => new PdfjetError("sign.signer: the ECDSA signature is neither DER nor r and s");
    let at = 0;
    const length = () => {
        let n = signature[at++];
        if (n & 0x80) {
            const count = n & 0x7f;
            n = 0;
            for (let i = 0; i < count; i++) n = n * 256 + signature[at++];
        }
        return n;
    };
    if (signature[at++] !== 0x30) throw wrong();
    if (length() + at !== signature.length) throw wrong();
    const out = new Uint8Array(2 * size);
    for (let i = 0; i < 2; i++) {
        if (signature[at++] !== 0x02) throw wrong();
        const n = length();
        let value = signature.subarray(at, at + n);
        at += n;
        while (value.length > size && value[0] === 0) value = value.subarray(1);
        if (value.length > size) throw wrong();
        out.set(value, (i + 1) * size - value.length);
    }
    if (at !== signature.length) throw wrong();
    return out;
}

function signResult() {
    const out = new Uint8Array(exports.sign_result_len());
    out.set(new Uint8Array(exports.memory.buffer, exports.sign_result_ptr(), out.length));
    exports.sign_result_free();
    return out;
}

function signBegin(pdfBytes, options) {
    const json = utf8.encode(JSON.stringify(options));
    const id = new Uint8Array(16);
    crypto.getRandomValues(id);
    const pp = put(pdfBytes);
    const pj = put(json);
    const pi = put(id);
    let code;
    try {
        code = exports.sign_begin(pp, pdfBytes.length, pj, json.length, pi);
    } finally {
        exports.dealloc(pp, pdfBytes.length);
        exports.dealloc(pj, json.length);
        exports.dealloc(pi, 16);
    }
    const text = new TextDecoder().decode(signResult());
    if (code !== 0) throw new PdfjetError(text);
    return JSON.parse(text);
}

// A step of signing in the module: 0 and its result, or its refusal thrown
function signStep(code) {
    const result = signResult();
    if (code === 1) throw new PdfjetError(new TextDecoder().decode(result));
    return { code, result };
}

function withBytes(bytes, step) {
    const p = put(bytes);
    try {
        return step(p);
    } finally {
        exports.dealloc(p, bytes.length);
    }
}

// The longest time stamp response read, as Go's TSAClient reads
const MAX_TIME_STAMP_RESPONSE = 1 << 20;

// The time stamp authority's response to the request: from the caller's
// function, or by HTTP POST to its URL (RFC 3161, 3.4)
async function askTimeStampAuthority(timeStamp, request) {
    if (typeof timeStamp === "function") return bytesOf(await timeStamp(request), "sign.timeStamp's response");
    const { url, username, password, timeout = 30000 } = typeof timeStamp === "string" || timeStamp instanceof URL ? { url: timeStamp } : timeStamp;
    let parsed;
    try {
        parsed = new URL(url);
    } catch {
        parsed = null;
    }
    if (!parsed || (parsed.protocol !== "http:" && parsed.protocol !== "https:")) {
        throw new TypeError(`sign.timeStamp: the URL of a time stamp authority must be HTTP or HTTPS: ${url}`);
    }
    const headers = { "Content-Type": "application/timestamp-query" };
    if (username !== undefined || password !== undefined) {
        // The password only where it cannot be read on the way
        if (parsed.protocol !== "https:") throw new TypeError("sign.timeStamp: basic authentication needs an HTTPS URL of the time stamp authority");
        headers.Authorization = "Basic " + base64(utf8.encode(`${username ?? ""}:${password ?? ""}`));
    }
    let response;
    try {
        response = await fetch(parsed, { method: "POST", headers, body: request, signal: timeout ? AbortSignal.timeout(timeout) : undefined });
    } catch (e) {
        throw new PdfjetError(`sign: the time stamp authority cannot be reached: ${e.message}`);
    }
    if (response.redirected && parsed.protocol === "https:" && new URL(response.url).protocol !== "https:") {
        throw new PdfjetError("sign: the time stamp authority redirects from HTTPS to HTTP");
    }
    if (response.status !== 200) throw new PdfjetError(`sign: the time stamp authority answered HTTP ${response.status} ${response.statusText}`.trim());
    if (Number(response.headers.get("content-length")) > MAX_TIME_STAMP_RESPONSE) throw new PdfjetError("sign: the time stamp response is longer than 1 MB");
    const body = new Uint8Array(await response.arrayBuffer());
    if (body.length > MAX_TIME_STAMP_RESPONSE) throw new PdfjetError("sign: the time stamp response is longer than 1 MB");
    return body;
}

// The time stamp token of the signature, which the module checks but for its
// signature, verified here with the key of the authority's certificate
async function timeStampSignature(timeStamp) {
    const nonce = new Uint8Array(8);
    crypto.getRandomValues(nonce);
    const request = withBytes(nonce, (p) => signStep(exports.sign_stamp_request(p))).result;
    const response = await askTimeStampAuthority(timeStamp, request);
    await verifyToken(JSON.parse(new TextDecoder().decode(withBytes(response, (p) => signStep(exports.sign_stamp_response(p, response.length))).result)));
}

// The signature of a time stamp token verified with the key of the
// authority's certificate, of what the module answers when it has checked
// the rest of the token
async function verifyToken(check) {
    const algorithm = { name: check.name, hash: check.hash, namedCurve: check.curve };
    let signature = bytesOfHex(check.signature);
    if (check.name === "ECDSA") signature = ecdsaRaw(signature, check.curve);
    const parameters = check.name === "RSA-PSS" ? { name: "RSA-PSS", saltLength: check.saltLength } : check.name === "ECDSA" ? { name: "ECDSA", hash: check.hash } : { name: check.name };
    let valid = false;
    try {
        const key = await crypto.subtle.importKey("spki", bytesOfHex(check.publicKey), algorithm, false, ["verify"]);
        valid = await crypto.subtle.verify(parameters, key, signature, bytesOfHex(check.data));
    } catch {
        valid = false;
    }
    if (!valid) throw new PdfjetError("sign: the signature of the time stamp token does not verify with the certificate of the time stamp authority");
}

// What long-term validation fetches: GET, or POST of an OCSP request, by
// HTTP or HTTPS, at most the module's limit, a failure as its words
async function fetchValidationData(need, timeout) {
    let parsed;
    try {
        parsed = new URL(need.url);
    } catch {
        return { ok: false, text: `${need.url} is not a URL` };
    }
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return { ok: false, text: `${need.url} is not HTTP or HTTPS` };
    const init = { signal: timeout ? AbortSignal.timeout(timeout) : undefined };
    if (need.body !== null) Object.assign(init, { method: "POST", headers: { "Content-Type": need.contentType }, body: bytesOfHex(need.body) });
    try {
        const response = await fetch(parsed, init);
        if (response.status !== 200) return { ok: false, text: `${need.url} answered HTTP ${response.status} ${response.statusText}`.trim() };
        const tooLong = { ok: false, text: `the answer of ${need.url} is longer than ${need.limit} bytes` };
        if (Number(response.headers.get("content-length")) > need.limit) return tooLong;
        const body = new Uint8Array(await response.arrayBuffer());
        return body.length > need.limit ? tooLong : { ok: true, body };
    } catch (e) {
        return { ok: false, text: `${need.url} cannot be reached: ${e.message}` };
    }
}

// The PDF with the validation data of its latest signature or document time
// stamp, fetching what the module asks for until it has all it needs
async function addValidationData(pdf, timeout) {
    for (;;) {
        const id = new Uint8Array(16);
        crypto.getRandomValues(id);
        const { code, result } = withBytes(pdf, (pp) => withBytes(id, (pi) => signStep(exports.ltv_validate(pp, pdf.length, Date.now() / 1000, pi))));
        if (code === 0) return result;
        const need = JSON.parse(new TextDecoder().decode(result));
        const got = await fetchValidationData(need, timeout);
        const key = utf8.encode(need.key);
        const data = got.ok ? got.body : utf8.encode(got.text);
        withBytes(key, (pk) => withBytes(data, (pd) => signStep(exports.ltv_fetched(pk, key.length, got.ok ? 1 : 0, pd, data.length))));
    }
}

// The PDF with a document time stamp, its token verified
async function addDocumentTimeStamp(pdf, timeStamp) {
    let room = 0;
    for (let attempt = 0; attempt < 2; attempt++) {
        const id = new Uint8Array(16);
        const nonce = new Uint8Array(8);
        crypto.getRandomValues(id);
        crypto.getRandomValues(nonce);
        const request = withBytes(pdf, (pp) => withBytes(id, (pi) => withBytes(nonce, (pn) => signStep(exports.ltv_stamp_begin(pp, pdf.length, room, Date.now() / 1000, pi, pn))))).result;
        const response = await askTimeStampAuthority(timeStamp, request);
        await verifyToken(JSON.parse(new TextDecoder().decode(withBytes(response, (p) => signStep(exports.ltv_stamp_response(p, response.length))).result)));
        const done = signStep(exports.ltv_stamp_finish());
        if (done.code === 0) return done.result;
        room = Number(new TextDecoder().decode(done.result));
    }
    throw new PdfjetError("sign: the document time stamp token did not fit in its room");
}

const VALIDATION_KEYS = new Set(["certificates", "ocspResponses", "crls", "fetching", "timeout"]);

// The signed PDF made B-LT: the validation data of the signature added; and
// B-LTA: a document time stamp and its validation data added after it
async function longTerm(pdf, level, timeStamp, validation, digest) {
    const { certificates, ocspResponses = [], crls = [], fetching = true, timeout = 30000 } = validation;
    const options = utf8.encode(JSON.stringify({ certificates: certificates === undefined ? null : pemOf(certificates), fetching, digest }));
    withBytes(options, (p) => signStep(exports.ltv_begin(p, options.length)));
    try {
        for (const [kind, list, name] of [[1, ocspResponses, "ocspResponses"], [2, crls, "crls"]]) {
            if (!Array.isArray(list)) throw new TypeError(`sign.validation.${name}: a list of DER bytes`);
            list.forEach((item, i) => {
                const data = bytesOf(item, `sign.validation.${name}[${i}]`);
                withBytes(data, (p) => signStep(exports.ltv_add(kind, p, data.length)));
            });
        }
        let out = await addValidationData(pdf, timeout);
        if (level === "B-LTA") out = await addValidationData(await addDocumentTimeStamp(out, timeStamp), timeout);
        return out;
    } finally {
        exports.ltv_end();
    }
}

const SIGN_KEYS = new Set(["certificates", "key", "signer", "rsaPss", "digest", "reason", "location", "contactInfo", "field", "page", "position", "signingTime", "level", "timeStamp", "validation"]);
const LEVELS = ["B-B", "B-T", "B-LT", "B-LTA"];

export async function sign(pdfBytes, options) {
    try {
        return await signDocument(pdfBytes, options);
    } catch (e) {
        throw stopped(e);
    }
}

async function signDocument(pdfBytes, options) {
    if (exports === null) throw new Error("PDFjet: the WebAssembly module is not loaded yet: await init() first");
    if (typeof exports.sign_begin !== "function") {
        throw new PdfjetError("Signing is part of PDFjet Pro: give init() PDFjet Pro's pdfjet_pro.wasm");
    }
    if (options === null || typeof options !== "object") throw new TypeError("sign: options { certificates, key or signer, ... }");
    for (const key of Object.keys(options)) {
        if (!SIGN_KEYS.has(key)) throw new TypeError(`sign.${key}: not an option of sign()`);
    }
    const { certificates, key, signer, rsaPss = false, timeStamp, signingTime = new Date() } = options;
    const level = options.level ?? (timeStamp === undefined ? "B-B" : "B-T");
    if (!LEVELS.includes(level)) throw new TypeError(`sign.level: ${level} is not one of B-B, B-T, B-LT and B-LTA`);
    if (level !== "B-B" && timeStamp === undefined) throw new TypeError(`sign.timeStamp: ${level} needs a time stamp authority: its URL, { url, username, password, timeout }, or a function`);
    if (level === "B-B" && timeStamp !== undefined) throw new TypeError("sign.level: B-B has no time stamp; B-T has");
    const validation = options.validation ?? {};
    if (validation === null || typeof validation !== "object") throw new TypeError("sign.validation: { certificates, ocspResponses, crls, fetching, timeout }");
    for (const k of Object.keys(validation)) {
        if (!VALIDATION_KEYS.has(k)) throw new TypeError(`sign.validation.${k}: not an option of validation`);
    }
    if (options.validation !== undefined && level !== "B-LT" && level !== "B-LTA") throw new TypeError(`sign.validation: ${level} has no validation data; B-LT and B-LTA have`);
    if (timeStamp !== undefined && typeof timeStamp !== "string" && typeof timeStamp !== "function" && !(timeStamp instanceof URL) && (timeStamp === null || typeof timeStamp !== "object" || timeStamp.url === undefined)) {
        throw new TypeError("sign.timeStamp: the URL of a time stamp authority, { url, username, password, timeout }, or an async function (request) => response");
    }
    if ((key === undefined) === (signer === undefined)) throw new TypeError("sign: give key (PKCS #8 PEM text or a CryptoKey) or signer (an async function), one of them");
    if (signer !== undefined && typeof signer !== "function") throw new TypeError("sign.signer: an async function (data, hash) => signature");
    if (!(signingTime instanceof Date) || isNaN(signingTime)) throw new TypeError("sign.signingTime: a Date");
    if (certificates === undefined) throw new TypeError("sign.certificates: the signer's certificate, then its CAs', in PEM or DER");
    const pdfIn = bytesOf(pdfBytes, "sign: the PDF");
    const request = {
        certificates: pemOf(certificates),
        digest: options.digest,
        reason: options.reason,
        location: options.location,
        contactInfo: options.contactInfo,
        field: options.field,
        page: options.page,
        position: options.position,
        signingTime: Math.floor(signingTime.getTime() / 1000),
        // Minutes east of UTC; a Worker's clock is UTC
        utcOffset: -signingTime.getTimezoneOffset(),
        timeStamp: timeStamp !== undefined,
    };
    let cryptoKey = null;
    for (let attempt = 0; attempt < 2; attempt++) {
        const described = signBegin(pdfIn, request);
        const data = bytesOfHex(described.signedAttributes);
        const algorithm = algorithmOf(described, rsaPss);
        let signature;
        if (signer !== undefined) {
            signature = bytesOf(await signer(data, described.hash), "sign.signer's signature");
        } else {
            // WebCrypto refuses a key of another kind or curve than the
            // certificate's, in words of its own
            const wrongKind = (e) => new PdfjetError(`sign.key: the key is not the certificate's, whose key is ${described.key === "EC" ? `EC ${described.curve}` : "RSA"} (${e.message})`);
            if (cryptoKey === null) {
                cryptoKey = typeof key === "string"
                    ? await crypto.subtle.importKey("pkcs8", pkcs8Of(key), algorithm, false, ["sign"]).catch((e) => {
                        throw wrongKind(e);
                    })
                    : key;
            }
            signature = new Uint8Array(await crypto.subtle.sign(signParameters(algorithm), cryptoKey, data).catch((e) => {
                throw wrongKind(e);
            }));
        }
        if (described.key === "EC") signature = ecdsaRaw(signature, described.curve);
        // The signature checked with the certificate's key before it is
        // written in, as a wrong key or a wrong signer would make a PDF that
        // no one can validate
        const publicKey = await crypto.subtle.importKey("spki", bytesOfHex(described.publicKey), algorithm, false, ["verify"]);
        if (!(await crypto.subtle.verify(signParameters(algorithm), publicKey, signature, data))) {
            throw new PdfjetError("sign: the signature does not verify with the certificate's public key: the key is not the certificate's" +
                (described.key === "RSA" && !rsaPss ? ", or it signs with RSA-PSS (rsaPss: true)" : ""));
        }
        withBytes(signature, (p) => signStep(exports.sign_signature(p, signature.length, rsaPss ? 1 : 0)));
        if (level !== "B-B") await timeStampSignature(timeStamp);
        const done = signStep(exports.sign_finish());
        if (done.code === 0) return level === "B-LT" || level === "B-LTA" ? longTerm(done.result, level, timeStamp, validation, options.digest) : done.result;
        // The SignedData was longer than its room, as with a long chain of
        // the time stamp authority: once more with the room it needs
        request.contentsLength = Number(new TextDecoder().decode(done.result));
    }
    throw new PdfjetError("sign: the SignedData did not fit in its room");
}

// @pdfjet/core/draw: a PDF drawn a call at a time (wasm.rs's draw_*), each
// call a small JSON; the module's answer is JSON, or the words of a refusal.
// A PDF belongs to the instance it was made in: after a fault of the engine
// it is gone, and said so.

const drawsIn = () => {
    if (exports === null) throw new Error("PDFjet: the WebAssembly module is not loaded yet");
    if (typeof exports.draw_new !== "function") {
        throw new PdfjetError(
            "This WebAssembly module has no drawing API (@pdfjet/core/draw): install the module of this @pdfjet/core",
        );
    }
    return exports;
};

function answerOf(code) {
    const text = new TextDecoder().decode(takeResult());
    if (code !== 0) throw new PdfjetError(text);
    return JSON.parse(text);
}

function inModule(module, call) {
    if (module !== exports) {
        throw new PdfjetError(
            "PDFjet's engine was started again after a fault, or another module was loaded: " +
                "this PDF is gone; make it again",
        );
    }
    try {
        return call(module);
    } catch (e) {
        throw stopped(e);
    }
}

const releaseDraws = new FinalizationRegistry(({ module, n }) => {
    try {
        module.deref()?.draw_free(n);
    } catch {
        // An instance that stopped: its memory goes with it
    }
});

/** A PDF in the module: [the module, its number], let go when its owner is collected */
export function drawNew(owner, options) {
    const module = drawsIn();
    const json = utf8.encode(JSON.stringify(options));
    const date = utf8.encode(new Date().toISOString().replace(/\.\d+Z$/, "Z"));
    const id = utf8.encode(uuid());
    const n = inModule(module, () => {
        const pj = put(json);
        const pd = put(date);
        const pu = put(id);
        try {
            return answerOf(module.draw_new(pj, json.length, pd, date.length, pu, id.length)).pdf;
        } finally {
            module.dealloc(pj, json.length);
            module.dealloc(pd, date.length);
            module.dealloc(pu, id.length);
        }
    });
    releaseDraws.register(owner, { module: new WeakRef(module), n }, owner);
    return [module, n];
}

// A number that is not one, NaN or an infinity, refused: JSON writes it null,
// which the engine takes for a value not given (13 December 2026: a line at
// y = NaN was drawn at 0)
function finite(key, value) {
    if (typeof value === "number" && !Number.isFinite(value)) {
        throw new PdfjetError(`${key}: a number, not ${value}`);
    }
    return value;
}

export function drawCall([module, n], op) {
    const json = utf8.encode(JSON.stringify(op, finite));
    return inModule(module, () => {
        const p = put(json);
        try {
            return answerOf(module.draw_call(n, p, json.length));
        } finally {
            module.dealloc(p, json.length);
        }
    });
}

export function drawFont([module, n], font) {
    return inModule(module, () => {
        if (font instanceof PreparedFont) {
            return answerOf(module.draw_use_font(n, font.numberIn(module, module.kept_font))).font;
        }
        const bytes = bytesOf(font, "new Font(pdf, bytes)");
        // The room the module made, which it keeps: not freed here
        return answerOf(module.draw_add_font(n, put(bytes), bytes.length)).font;
    });
}

export function drawImage([module, n], image) {
    const bytes = bytesOf(image, "new Image(pdf, bytes)");
    return inModule(module, () => {
        const p = put(bytes);
        try {
            return answerOf(module.draw_add_image(n, p, bytes.length));
        } finally {
            module.dealloc(p, bytes.length);
        }
    });
}

export function drawSvg([module, n], svg) {
    const bytes = typeof svg === "string" ? new TextEncoder().encode(svg) : bytesOf(svg, "new SVGImage(pdf, svg)");
    return inModule(module, () => {
        const p = put(bytes);
        try {
            return answerOf(module.draw_add_svg(n, p, bytes.length));
        } finally {
            module.dealloc(p, bytes.length);
        }
    });
}

export function drawRead([module, n], pdf) {
    const bytes = bytesOf(pdf, "pdf.read(bytes)");
    return inModule(module, () => {
        const p = put(bytes);
        try {
            return answerOf(module.draw_read(n, p, bytes.length));
        } finally {
            module.dealloc(p, bytes.length);
        }
    });
}

export function drawComplete(owner, [module, n]) {
    return inModule(module, () => {
        releaseDraws.unregister(owner);
        const code = module.draw_complete(n);
        const out = takeResult();
        if (code !== 0) throw new PdfjetError(new TextDecoder().decode(out));
        return out;
    });
}

export function drawClose(owner, [module, n]) {
    releaseDraws.unregister(owner);
    if (module === exports) module.draw_free(n);
}
