// drawing.js: the classes of @pdfjet/core/draw, PDF, Font, Page, TextLine,
// TextBlock, Rect, Line and Image, named and set as Java's and C#'s. Each is
// thin: it holds its settings, and its drawOn is one call to the engine in
// the WebAssembly module (draw_api.rs), which draws it as a Rust program
// would. Coordinates are points from the top left of the page, as Java's.

import {
    PdfjetError, drawCall, drawClose, drawComplete, drawFont, drawImage, drawNew, drawRead, drawSvg,
} from "./core.js";

export { PdfjetError };

// What makes the module ready before the first PDF: set by draw.js (Node,
// Deno, browsers) and draw-workers.js (Cloudflare Workers)
let load = async () => {};
export function setLoader(fn) {
    load = fn;
}

/** The colors by name, 0xRRGGBB, as Java's Color */
export const Color = Object.freeze({
    none: -1,
    transparent: -1,
    aliceblue: 0xf0f8ff,
    antiquewhite: 0xfaebd7,
    aqua: 0x00ffff,
    aquamarine: 0x7fffd4,
    azure: 0xf0ffff,
    beige: 0xf5f5dc,
    bisque: 0xffe4c4,
    black: 0x000000,
    blanchedalmond: 0xffebcd,
    blue: 0x0000ff,
    blueviolet: 0x8a2be2,
    brown: 0xa52a2a,
    burlywood: 0xdeb887,
    cadetblue: 0x5f9ea0,
    chartreuse: 0x7fff00,
    chocolate: 0xd2691e,
    coral: 0xff7f50,
    cornflowerblue: 0x6495ed,
    cornsilk: 0xfff8dc,
    crimson: 0xdc143c,
    cyan: 0x00ffff,
    darkblue: 0x00008b,
    darkcyan: 0x008b8b,
    darkgoldenrod: 0xb8860b,
    darkgray: 0xa9a9a9,
    darkgreen: 0x006400,
    darkgrey: 0xa9a9a9,
    darkkhaki: 0xbdb76b,
    darkmagenta: 0x8b008b,
    darkolivegreen: 0x556b2f,
    darkorange: 0xff8c00,
    darkorchid: 0x9932cc,
    darkred: 0x8b0000,
    darksalmon: 0xe9967a,
    darkseagreen: 0x8fbc8f,
    darkslateblue: 0x483d8b,
    darkslategray: 0x2f4f4f,
    darkslategrey: 0x2f4f4f,
    darkturquoise: 0x00ced1,
    darkviolet: 0x9400d3,
    deeppink: 0xff1493,
    deepskyblue: 0x00bfff,
    dimgray: 0x696969,
    dimgrey: 0x696969,
    dodgerblue: 0x1e90ff,
    firebrick: 0xb22222,
    floralwhite: 0xfffaf0,
    forestgreen: 0x228b22,
    fuchsia: 0xff00ff,
    gainsboro: 0xdcdcdc,
    ghostwhite: 0xf8f8ff,
    gold: 0xffd700,
    goldenrod: 0xdaa520,
    gray: 0x808080,
    green: 0x008000,
    greenyellow: 0xadff2f,
    grey: 0x808080,
    honeydew: 0xf0fff0,
    hotpink: 0xff69b4,
    indianred: 0xcd5c5c,
    indigo: 0x4b0082,
    ivory: 0xfffff0,
    khaki: 0xf0e68c,
    lavender: 0xe6e6fa,
    lavenderblush: 0xfff0f5,
    lawngreen: 0x7cfc00,
    lemonchiffon: 0xfffacd,
    lightblue: 0xadd8e6,
    lightcoral: 0xf08080,
    lightcyan: 0xe0ffff,
    lightgoldenrodyellow: 0xfafad2,
    lightgray: 0xd3d3d3,
    lightgreen: 0x90ee90,
    lightgrey: 0xd3d3d3,
    lightpink: 0xffb6c1,
    lightsalmon: 0xffa07a,
    lightseagreen: 0x20b2aa,
    lightskyblue: 0x87cefa,
    lightslategray: 0x778899,
    lightslategrey: 0x778899,
    lightsteelblue: 0xb0c4de,
    lightyellow: 0xffffe0,
    lime: 0x00ff00,
    limegreen: 0x32cd32,
    linen: 0xfaf0e6,
    magenta: 0xff00ff,
    maroon: 0x800000,
    mediumaquamarine: 0x66cdaa,
    mediumblue: 0x0000cd,
    mediumorchid: 0xba55d3,
    mediumpurple: 0x9370db,
    mediumseagreen: 0x3cb371,
    mediumslateblue: 0x7b68ee,
    mediumspringgreen: 0x00fa9a,
    mediumturquoise: 0x48d1cc,
    mediumvioletred: 0xc71585,
    midnightblue: 0x191970,
    mintcream: 0xf5fffa,
    mistyrose: 0xffe4e1,
    moccasin: 0xffe4b5,
    navajowhite: 0xffdead,
    navy: 0x000080,
    oldlace: 0xfdf5e6,
    olive: 0x808000,
    olivedrab: 0x6b8e23,
    orange: 0xffa500,
    orangered: 0xff4500,
    orchid: 0xda70d6,
    palegoldenrod: 0xeee8aa,
    palegreen: 0x98fb98,
    paleturquoise: 0xafeeee,
    palevioletred: 0xdb7093,
    papayawhip: 0xffefd5,
    peachpuff: 0xffdab9,
    peru: 0xcd853f,
    pink: 0xffc0cb,
    plum: 0xdda0dd,
    powderblue: 0xb0e0e6,
    purple: 0x800080,
    red: 0xff0000,
    rosybrown: 0xbc8f8f,
    royalblue: 0x4169e1,
    saddlebrown: 0x8b4513,
    salmon: 0xfa8072,
    sandybrown: 0xf4a460,
    seagreen: 0x2e8b57,
    seashell: 0xfff5ee,
    sienna: 0xa0522d,
    silver: 0xc0c0c0,
    skyblue: 0x87ceeb,
    slateblue: 0x6a5acd,
    slategray: 0x708090,
    slategrey: 0x708090,
    snow: 0xfffafa,
    springgreen: 0x00ff7f,
    steelblue: 0x4682b4,
    tan: 0xd2b48c,
    teal: 0x008080,
    thistle: 0xd8bfd8,
    tomato: 0xff6347,
    turquoise: 0x40e0d0,
    violet: 0xee82ee,
    wheat: 0xf5deb3,
    white: 0xffffff,
    whitesmoke: 0xf5f5f5,
    yellow: 0xffff00,
    yellowgreen: 0x9acd32,
    oldgloryred: 0xb22234,
    oldgloryblue: 0x3c3b6e,
});

const size = (w, h) => Object.freeze({ PORTRAIT: Object.freeze([w, h]), LANDSCAPE: Object.freeze([h, w]) });
/** Page sizes in points, [width, height], as Java's Letter.PORTRAIT */
export const Letter = size(612, 792);
export const Legal = size(612, 1008);
export const A3 = size(842, 1191);
export const A4 = size(595, 842);
export const A5 = size(420, 595);

/** PDF/A-3a with PDF/UA-1 (the default), or PDF/UA-1 alone */
export const Compliance = Object.freeze({ PDF_A_3A_UA_1: "PDF_A_3A_UA_1", PDF_UA_1: "PDF_UA_1" });

/** The alignment of a text block's lines */
export const Alignment = Object.freeze({ LEFT: "left", CENTER: "center", RIGHT: "right" });

/** The structure types of text, for screen readers: StructElem.H1, or "H1" */
export const StructElem = Object.freeze({
    P: "P",
    H1: "H1",
    H2: "H2",
    H3: "H3",
    H4: "H4",
    H5: "H5",
    H6: "H6",
    SPAN: "Span",
    EM: "Em",
    STRONG: "Strong",
    CODE: "Code",
    TITLE: "Title",
    LBL: "Lbl",
    BLOCK_QUOTE: "BlockQuote",
    CAPTION: "Caption",
    /** Not content: a page's header, footer or number, which a screen reader skips */
    ARTIFACT: "Artifact",
});

// The settings of an options object, each by its setter: { x, y } by
// setLocation, { width } by setWidth...
function apply(object, options) {
    if (options === undefined) return;
    const { x, y, ...rest } = options;
    if (x !== undefined || y !== undefined) object.setLocation(x ?? 0, y ?? 0);
    for (const [key, value] of Object.entries(rest)) {
        const setter = object["set" + key[0].toUpperCase() + key.slice(1)];
        if (typeof setter !== "function") throw new TypeError(`${object.constructor.name}: no setting ${key}`);
        setter.call(object, value);
    }
}

// Each PDF's place in the module, until completed or closed
const handles = new WeakMap();
const handleOf = (pdf) => {
    const handle = handles.get(pdf);
    if (handle === undefined) throw new PdfjetError("this PDF was completed or closed");
    return handle;
};
const call = (pdf, op) => drawCall(handleOf(pdf), op);
const creating = Symbol("PDF.create");
// A page the engine added, such as a BigTable's: new Page(pdf, size, pageOf, id)
const pageOf = Symbol("page");

/** A PDF being made: await PDF.create(options), draw on its pages, then complete() for its bytes */
export class PDF {
    constructor(token, options) {
        if (token !== creating) {
            throw new TypeError("PDF: made by await PDF.create(options), which loads the engine first");
        }
        handles.set(this, drawNew(this, options));
    }

    /** A new PDF: { title, author, subject, keywords, creator, language: "en-US", compliance: Compliance.PDF_A_3A_UA_1 } */
    static async create(options = {}) {
        await load();
        return new PDF(creating, options);
    }

    /**
     * A PDF made of the pages of existing PDFs, and new pages between them:
     * pdf.read(bytes), then pdf.merge(document) or pdf.mergeExcept(document, 2)
     * for its pages, each a Page to draw on. A PDF 1.7, not PDF/UA or PDF/A.
     */
    static async edit() {
        await load();
        return new PDF(creating, { edit: true });
    }

    /** A PDF to take pages of, as Java's pdf.read: an object to pass to merge */
    read(bytes) {
        const { doc, pages } = drawRead(handleOf(this), bytes);
        return Object.freeze({ doc, pageCount: pages });
    }

    #pages(op) {
        return call(this, op).pages.map(
            ({ page, width, height }) => new Page(this, [width, height], pageOf, page),
        );
    }

    /** The pages of a PDF read, after the pages before: all of them, or those numbered, from 1, in that order */
    merge(document, ...pageNumbers) {
        const numbers = pageNumbers.length > 0 ? pageNumbers : undefined;
        return this.#pages({ op: "pages", doc: document.doc, numbers });
    }

    /** The pages of a PDF read but those numbered, from 1: how pages are deleted */
    mergeExcept(document, ...pageNumbers) {
        return this.#pages({ op: "pages", doc: document.doc, except: pageNumbers });
    }

    /** What the PDF says of itself; one made with PDF.edit() keeps what the first PDF merged says, unless set */
    setTitle(title) {
        call(this, { op: "info", title });
        return this;
    }
    setAuthor(author) {
        call(this, { op: "info", author });
        return this;
    }
    setSubject(subject) {
        call(this, { op: "info", subject });
        return this;
    }
    setKeywords(keywords) {
        call(this, { op: "info", keywords });
        return this;
    }
    /** The program the document was written in */
    setCreator(creator) {
        call(this, { op: "info", creator });
        return this;
    }

    /** The PDF's bytes; the PDF is let go */
    complete() {
        const handle = handleOf(this);
        handles.delete(this);
        return drawComplete(this, handle);
    }

    /** The PDF let go without its bytes */
    close() {
        const handle = handles.get(this);
        if (handle === undefined) return;
        handles.delete(this);
        drawClose(this, handle);
    }

    [Symbol.dispose]() {
        this.close();
    }
}

/** A font: a built-in family by name and weight, or the bytes of an .otf or a .ttf (or a PreparedFont) */
export class Font {
    #pdf;
    #id;
    #size = 12;
    #metrics = new Map();
    constructor(pdf, font, options = {}) {
        this.#pdf = pdf;
        const { size, kerning, weight, width, italic } = options;
        if (typeof font === "string") {
            this.#id = call(pdf, { op: "font", family: font, weight, width, italic }).font;
        } else {
            if (weight !== undefined || width !== undefined || italic !== undefined) {
                throw new TypeError(
                    "Font: weight, width and italic are of a built-in family; a font of bytes is the face it is",
                );
            }
            this.#id = drawFont(handleOf(pdf), font);
        }
        if (size !== undefined) this.setSize(size);
        if (kerning !== undefined) this.setKernPairs(kerning);
    }
    /** @internal */
    get pdf() {
        return this.#pdf;
    }
    /** @internal */
    get id() {
        return this.#id;
    }
    setSize(size) {
        this.#size = size;
        return this;
    }
    getSize() {
        return this.#size;
    }
    /** The kerning of pairs such as AV and To: off unless set, as Java's */
    setKernPairs(on) {
        call(this.#pdf, { op: "kerning", font: this.#id, on });
        return this;
    }
    #of(size) {
        let m = this.#metrics.get(size);
        if (m === undefined) {
            m = call(this.#pdf, { op: "metrics", font: this.#id, size });
            this.#metrics.set(size, m);
        }
        return m;
    }
    /** The width of the text in points, at the font's size or the size given */
    stringWidth(text, size = this.#size) {
        return call(this.#pdf, { op: "metrics", font: this.#id, size, text }).width;
    }
    getAscent(size = this.#size) {
        return this.#of(size).ascent;
    }
    getDescent(size = this.#size) {
        return this.#of(size).descent;
    }
    getBodyHeight(size = this.#size) {
        return this.#of(size).bodyHeight;
    }
}

/** A page of the PDF: Letter.PORTRAIT unless another size is given */
export class Page {
    #pdf;
    #id;
    #width;
    #height;
    constructor(pdf, pageSize = Letter.PORTRAIT, token = undefined, id = undefined) {
        const [width, height] = pageSize;
        this.#pdf = pdf;
        this.#id = token === pageOf ? id : call(pdf, { op: "page", width, height }).page;
        this.#width = width;
        this.#height = height;
    }
    /** @internal */
    get pdf() {
        return this.#pdf;
    }
    /** @internal */
    get id() {
        return this.#id;
    }
    /** @internal */
    draw(op) {
        const { x, y } = call(this.#pdf, { ...op, page: this.#id });
        return [x, y];
    }
    getWidth() {
        return this.#width;
    }
    getHeight() {
        return this.#height;
    }
    /** How far a page of a PDF made with PDF.edit() is turned clockwise: 0, 90, 180 or 270 */
    getRotation() {
        return call(this.#pdf, { op: "rotation", page: this.#id }).rotation;
    }
    /** Turns a page of a PDF made with PDF.edit() clockwise: page.setRotation(page.getRotation() + 90) */
    setRotation(degrees) {
        call(this.#pdf, { op: "rotation", page: this.#id, degrees });
        return this;
    }
}

function fontOf(font, what) {
    if (!(font instanceof Font)) throw new TypeError(`${what}: a Font`);
    return font;
}

/**
 * The fonts, images and pages of the PDF of the page (or the PDF) given, none of another: an object's number is
 * its PDF's, and in another it is another's (13 December 2026: a font of one PDF drew in another's font)
 */
function own(target, what, ...things) {
    const pdf = target instanceof Page ? target.pdf : target;
    for (const thing of things) {
        if (thing != null && thing.pdf !== pdf) throw new TypeError(`${what}: a font, image or page of another PDF`);
    }
}

/** A line of text, its baseline at (x, y) */
export class TextLine {
    #o;
    constructor(font, text = "", options) {
        fontOf(font, "TextLine");
        this.#o = { font, text, x: 0, y: 0 };
        apply(this, options);
    }
    setText(text) {
        this.#o.text = text;
        return this;
    }
    getText() {
        return this.#o.text;
    }
    setFont(font) {
        this.#o.font = fontOf(font, "setFont");
        return this;
    }
    setFontSize(size) {
        this.#o.size = size;
        return this;
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setTextColor(color) {
        this.#o.color = color;
        return this;
    }
    setDecorationColor(color) {
        this.#o.decorationColor = color;
        return this;
    }
    setUnderline(on = true) {
        this.#o.underline = on;
        return this;
    }
    setStrikeout(on = true) {
        this.#o.strikeout = on;
        return this;
    }
    setLanguage(language) {
        this.#o.language = language;
        return this;
    }
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    setStructureType(type) {
        this.#o.structureType = type;
        return this;
    }
    /**
     * Words drawn in colors of their own: { Everyone: Color.darkred, Pay: "#006400" }, matched as written,
     * or a word in lower case
     */
    setHighlightColors(colors) {
        this.#o.highlightColors = colors;
        return this;
    }
    setURIAction(uri) {
        this.#o.uri = uri;
        return this;
    }
    getWidth() {
        return this.#o.font.stringWidth(this.#o.text, this.#o.size ?? this.#o.font.getSize());
    }
    /** Drawn: the end of the line, [x + its width, y] */
    drawOn(page) {
        own(page, "TextLine", this.#o.font);
        return page.draw({ op: "textLine", ...this.data });
    }
    /** What the engine draws, the font's size as it is now unless setFontSize set one: internal */
    get data() {
        const { font, ...op } = this.#o;
        return { ...op, size: op.size ?? font.getSize(), font: font.id };
    }
    /** Its font: internal */
    get font() {
        return this.#o.font;
    }
}

/** A paragraph of a TextFrame, as Java's: new Paragraph(new TextLine(font, text)), more lines added after it */
export class Paragraph {
    #lines = [];
    #joined = new Set();
    #label = null;
    #o = {};
    constructor(text = undefined) {
        if (text !== undefined) this.add(text);
    }
    /** A text line, after a space, its own font, size and color */
    add(text) {
        if (!(text instanceof TextLine)) throw new TypeError("Paragraph.add: a TextLine");
        this.#lines.push(text);
        return this;
    }
    /** A text line that goes on from the one before it, with no space between: a word partly bold */
    addJoined(text) {
        if (!(text instanceof TextLine)) throw new TypeError("Paragraph.addJoined: a TextLine");
        this.#joined.add(this.#lines.length);
        this.#lines.push(text);
        return this;
    }
    /** Makes it an item of a list: its label, "•" or "1.", drawn the indent, in points, left of its text */
    setListLabel(label, indent) {
        if (!(label instanceof TextLine)) throw new TypeError("Paragraph.setListLabel: a TextLine");
        this.#label = label;
        this.#o.listIndent = indent;
        return this;
    }
    /** What a screen reader announces it as: StructElem.P unless set, or H1, H2... for a heading */
    setStructureType(type) {
        this.#o.structureType = type;
        return this;
    }
    /** "left" unless set, "center", "right" or "justify" */
    setTextAlignment(alignment) {
        this.#o.alignment = alignment;
        return this;
    }
    getTextLines() {
        return [...this.#lines];
    }
    /** What the engine draws: internal */
    get data() {
        const lines = this.#lines.map((l, i) => (this.#joined.has(i) ? { ...l.data, joined: true } : l.data));
        return { ...this.#o, lines, ...(this.#label && { listLabel: this.#label.data }) };
    }
    /** Its fonts, its label's last: internal */
    get fonts() {
        const lines = this.#lines.map((l) => l.font);
        return lines.length > 0 && this.#label ? [...lines, this.#label.font] : lines;
    }
}

/**
 * Paragraphs wrapped in a frame, as Java's TextFrame: drawOn(page) draws as many as fit its height, and the next
 * drawOn, on another page, goes on from there while hasMoreText()
 */
export class TextFrame {
    #paragraphs;
    #pdf;
    #id = null;
    #o = { x: 0, y: 0, width: 500, height: 0 };
    #more = true;
    #bottom = 0;
    #ascent = 0;
    constructor(paragraphs) {
        if (!Array.isArray(paragraphs) || !paragraphs.every((p) => p instanceof Paragraph)) {
            throw new TypeError("TextFrame: an array of Paragraphs");
        }
        this.#paragraphs = paragraphs;
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setWidth(width) {
        this.#o.width = width;
        return this;
    }
    /** The height its text may take on a page: 0, unless set, for all of it */
    setHeight(height) {
        this.#o.height = height;
        return this;
    }
    getWidth() {
        return this.#o.width;
    }
    getHeight() {
        return this.#o.height;
    }
    /** The space between its paragraphs, in points: an empty line unless set */
    setParagraphGap(gap) {
        this.#o.paragraphGap = gap;
        return this;
    }
    /** The spacing of its lines, 1 unless set */
    setLineSpacing(spacing) {
        this.#o.lineSpacing = spacing;
        return this;
    }
    /** True for the layout of a word processor; as the paragraphs, read at the first drawOn or skip */
    setWordProcessorLayout(on) {
        this.#o.wordProcessorLayout = on;
        return this;
    }
    /** The first row's baseline at least this far under the frame's top, in the word processor's layout */
    setFirstRowAscent(ascent) {
        this.#o.firstRowAscent = ascent;
        return this;
    }
    /** How far under the frame's top its first row's own text needed it, when last drawn or skipped */
    getFirstRowAscent() {
        return this.#ascent;
    }
    #draw(page, skip) {
        // Its paragraphs read at its first drawOn or skip, with the lines
        // they have then (23 December 2026: read when it was made, a frame
        // of paragraphs given their lines after it drew nothing)
        if (this.#id === null) {
            const fonts = this.#paragraphs.flatMap((p) => p.fonts);
            this.#pdf = fonts[0]?.pdf;
            this.#more = fonts.length > 0;
            if (this.#more) own(this.#pdf, "TextFrame", ...fonts);
        }
        if (!this.#more) return [this.#o.x, this.#o.y];
        const op = { op: "textFrame", ...this.#o, skip };
        if (this.#id === null) {
            op.paragraphs = this.#paragraphs.map((p) => p.data);
        } else {
            op.frame = this.#id;
        }
        if (page !== null) {
            if (page.pdf !== this.#pdf) throw new TypeError("TextFrame: a page of another PDF");
            op.page = page.id;
        }
        const { frame, x, y, bottom, more, firstRowAscent } = call(this.#pdf, op);
        this.#id = frame;
        this.#ascent = firstRowAscent;
        this.#bottom = bottom;
        this.#more = more;
        return [x, y];
    }
    /** Drawn, as much as fits, from where the last drawOn or skip stopped: [x, y], the frame's bottom */
    drawOn(page) {
        if (!(page instanceof Page)) throw new TypeError("TextFrame.drawOn: a Page");
        return this.#draw(page, false);
    }
    /** As drawOn, drawing nothing: what fits passed over, for the next drawOn to go on after */
    skip() {
        return this.#draw(null, true);
    }
    /** The bottom of the text drawn, or skipped, last */
    getTextBottom() {
        return this.#bottom;
    }
    /** Whether it has text not drawn yet: before its first drawOn, whether its paragraphs have any */
    hasMoreText() {
        return this.#id === null ? this.#paragraphs.some((p) => p.fonts.length > 0) : this.#more;
    }
}

/** A block of text wrapped to its width, with padding and a border if set */
export class TextBlock {
    #o;
    constructor(font, text = "", options) {
        fontOf(font, "TextBlock");
        this.#o = { font, text, x: 0, y: 0, width: 500 };
        apply(this, options);
    }
    setText(text) {
        this.#o.text = text;
        return this;
    }
    setFont(font) {
        this.#o.font = fontOf(font, "setFont");
        return this;
    }
    setFontSize(size) {
        this.#o.size = size;
        return this;
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setSize(width, height) {
        this.#o.width = width;
        this.#o.height = height;
        return this;
    }
    setWidth(width) {
        this.#o.width = width;
        return this;
    }
    /** The height, the lines that do not fit cut with "..."; 0 (the default) for as tall as its text */
    setHeight(height) {
        this.#o.height = height;
        return this;
    }
    setPadding(padding) {
        this.#o.padding = padding;
        return this;
    }
    setLineSpacing(spacing) {
        this.#o.lineSpacing = spacing;
        return this;
    }
    setTextColor(color) {
        this.#o.color = color;
        return this;
    }
    setBorderColor(color) {
        this.#o.borderColor = color;
        return this;
    }
    setBorderWidth(width) {
        this.#o.borderWidth = width;
        return this;
    }
    setCornerRadius(radius) {
        this.#o.cornerRadius = radius;
        return this;
    }
    setTextAlignment(alignment) {
        this.#o.alignment = alignment;
        return this;
    }
    setLanguage(language) {
        this.#o.language = language;
        return this;
    }
    setStructureType(type) {
        this.#o.structureType = type;
        return this;
    }
    setUnderline(on = true) {
        this.#o.underline = on;
        return this;
    }
    setStrikeout(on = true) {
        this.#o.strikeout = on;
        return this;
    }
    /** Words drawn in colors of their own: { Everyone: Color.darkred, Pay: "#006400" }, matched ignoring case */
    setHighlightColors(colors) {
        this.#o.highlightColors = colors;
        return this;
    }
    /** The height it is drawn, its lines and its padding */
    getHeight() {
        const { font, ...op } = this.#o;
        return call(font.pdf, { op: "textBlock", ...op, size: op.size ?? font.getSize(), font: font.id, measure: true })
            .height;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        const { font, ...op } = this.#o;
        own(page, "TextBlock", font);
        return page.draw({ op: "textBlock", ...op, size: op.size ?? font.getSize(), font: font.id });
    }
}

/** A rectangle: a border if a border color is set, filled if a fill color is */
export class Rect {
    #o;
    constructor(x = 0, y = 0, width = 0, height = 0) {
        this.#o = { x, y, width, height };
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setSize(width, height) {
        this.#o.width = width;
        this.#o.height = height;
        return this;
    }
    setBorderColor(color) {
        this.#o.borderColor = color;
        return this;
    }
    setFillColor(color) {
        this.#o.fillColor = color;
        return this;
    }
    setBorderWidth(width) {
        this.#o.borderWidth = width;
        return this;
    }
    setCornerRadius(radius) {
        this.#o.cornerRadius = radius;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        return page.draw({ op: "rect", ...this.#o });
    }
}

/** A straight line, 0.5 points wide and black unless set */
export class Line {
    #o;
    constructor(x1 = 0, y1 = 0, x2 = 0, y2 = 0) {
        this.#o = { x1, y1, x2, y2 };
    }
    setStartPoint(x, y) {
        this.#o.x1 = x;
        this.#o.y1 = y;
        return this;
    }
    setEndPoint(x, y) {
        this.#o.x2 = x;
        this.#o.y2 = y;
        return this;
    }
    setColor(color) {
        this.#o.color = color;
        return this;
    }
    setWidth(width) {
        this.#o.width = width;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        return page.draw({ op: "line", ...this.#o });
    }
}

// A check box or a radio button on the page, or measured when the page is null
function drawButton(page, what, o) {
    const { font, ...op } = o;
    if (page !== null) own(page, what, font);
    const { x, y } = call(font.pdf, { ...op, font: font.id, page: page === null ? null : page.id });
    return [x, y];
}

/** What is in a CheckBox */
export const Mark = Object.freeze({ UNCHECK: "", CHECK: "check", X: "x" });

/**
 * A check box and its label printed on the page, as Java's: new CheckBox(font, "Java").check(Mark.CHECK). The
 * label is 12 points unless setFontSize sets another size. It is drawn, not a field that a reader fills in
 */
export class CheckBox {
    #o;
    constructor(font, label = "") {
        this.#o = { op: "checkBox", font: fontOf(font, "CheckBox"), label, size: 12, x: 0, y: 0 };
    }
    /** The top left corner of the box */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setFontSize(size) {
        this.#o.size = size;
        return this;
    }
    setBorderColor(color) {
        this.#o.borderColor = color;
        return this;
    }
    setCheckmarkColor(color) {
        this.#o.checkmarkColor = color;
        return this;
    }
    /** What is in the box: Mark.CHECK, Mark.X or, unless set, Mark.UNCHECK */
    check(mark) {
        this.#o.mark = mark;
        return this;
    }
    /** Makes the label, in blue, a link to the address */
    setURIAction(uri) {
        this.#o.uri = uri;
        return this;
    }
    /** What a screen reader says of it */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** What a screen reader reads in place of the label */
    setActualText(text) {
        this.#o.actualText = text;
        return this;
    }
    /**
     * Drawn: where it ends, [x, y], with room after the label for the next one. drawOn(null) measures it
     * without drawing it
     */
    drawOn(page) {
        return drawButton(page, "CheckBox", this.#o);
    }
}

/**
 * A radio button and its label printed on the page, as Java's: new RadioButton(font, "Yes").select(true). It is
 * drawn, not a field that a reader fills in
 */
export class RadioButton {
    #o;
    constructor(font, label = "") {
        this.#o = { op: "radioButton", font: fontOf(font, "RadioButton"), label, size: font.getSize(), x: 0, y: 0 };
    }
    /** The top left corner of the button */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setFontSize(size) {
        this.#o.size = size;
        return this;
    }
    select(selected = true) {
        this.#o.selected = selected;
        return this;
    }
    /** Makes the label, in blue, a link to the address */
    setURIAction(uri) {
        this.#o.uri = uri;
        return this;
    }
    /** What a screen reader says of it */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** What a screen reader reads in place of the label */
    setActualText(text) {
        this.#o.actualText = text;
        return this;
    }
    /**
     * Drawn: where it ends, [x, y], with room after the label for the next one. drawOn(null) measures it
     * without drawing it
     */
    drawOn(page) {
        return drawButton(page, "RadioButton", this.#o);
    }
}

/** An image of the PDF, a PNG, a JPEG, a BMP or a WebP, read once however often it is drawn */
export class Image {
    #pdf;
    #id;
    #width;
    #height;
    #o = { x: 0, y: 0 };
    constructor(pdf, bytes) {
        const read = drawImage(handleOf(pdf), bytes);
        this.#pdf = pdf;
        this.#id = read.image;
        this.#width = read.width;
        this.#height = read.height;
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    /** Scaled by a factor, or by one for its width and another for its height */
    scaleBy(widthFactor, heightFactor = widthFactor) {
        this.#width *= widthFactor;
        this.#height *= heightFactor;
        return this;
    }
    setSize(width, height) {
        this.#width = width;
        this.#height = height;
        return this;
    }
    getWidth() {
        return this.#width;
    }
    getHeight() {
        return this.#height;
    }
    /** What it shows, for screen readers: it needs one, as PDF/UA does */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        own(page, "Image", this);
        return page.draw({ op: "image", ...this.#o, image: this.#id, width: this.#width, height: this.#height });
    }
    /** @internal */
    get pdf() {
        return this.#pdf;
    }
}

/** A point of a Path; a control point of a curve with Point.CONTROL_POINT_C (two), _V or _Y (one) */
export class Point {
    static CONTROL_POINT_C = "c";
    static CONTROL_POINT_V = "v";
    static CONTROL_POINT_Y = "y";
    x;
    y;
    controlPoint;
    constructor(x = 0, y = 0, controlPoint = null) {
        if (controlPoint != null && !["c", "v", "y"].includes(controlPoint)) {
            throw new TypeError("Point: Point.CONTROL_POINT_C, _V or _Y");
        }
        this.x = x;
        this.y = y;
        this.controlPoint = controlPoint;
    }
    setLocation(x, y) {
        this.x = x;
        this.y = y;
        return this;
    }
    getX() {
        return this.x;
    }
    getY() {
        return this.y;
    }
}

/** The ends of a stroked path's lines */
export const CapStyle = Object.freeze({ BUTT: "butt", ROUND: "round", PROJECTING_SQUARE: "square" });
/** The corners of a stroked path */
export const JoinStyle = Object.freeze({ MITER: "miter", ROUND: "round", BEVEL: "bevel" });

/**
 * A path of straight lines and curves, as Java's Path: new Path().add(new Point(0, 0)).add(new Point(100, 0)),
 * its points offset by its location; stroked, or filled with setFillShape(true). Decoration, which a screen reader
 * skips
 */
export class Path {
    #points = [];
    #o = { x: 0, y: 0 };
    add(point) {
        if (!(point instanceof Point)) throw new TypeError("add: a Point");
        this.#points.push(point);
        return this;
    }
    /** The dashes and gaps of its line, and the phase, as "[3 2] 0"; "[] 0", solid, unless set */
    setStrokeDashPattern(pattern) {
        this.#o.dashPattern = pattern;
        return this;
    }
    /** 0.5 unless set */
    setStrokeWidth(width) {
        this.#o.strokeWidth = width;
        return this;
    }
    /** Its color, stroked or filled: black unless set */
    setStrokeColor(color) {
        this.#o.color = color;
        return this;
    }
    /** Its last point joined to its first */
    setClosed(closed) {
        this.#o.closed = closed;
        return this;
    }
    /** Filled, not stroked */
    setFillShape(fillShape) {
        this.#o.fillShape = fillShape;
        return this;
    }
    setLineCapStyle(style) {
        this.#o.lineCapStyle = style;
        return this;
    }
    setLineJoinStyle(style) {
        this.#o.lineJoinStyle = style;
        return this;
    }
    /** Where its points' (0, 0) is drawn */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    /** Its points scaled by the factor, each once, however many times it is in the path */
    scaleBy(factor) {
        for (const point of new Set(this.#points)) {
            point.x *= factor;
            point.y *= factor;
        }
        return this;
    }
    /** Drawn: the largest x and y of its points, [x, y] */
    drawOn(page) {
        const points = this.#points.map((p) => (p.controlPoint ? [p.x, p.y, p.controlPoint] : [p.x, p.y]));
        return page.draw({ op: "path", ...this.#o, points });
    }
}

/**
 * A barcode of bars, as Java's Barcode: new Barcode(Barcode.EAN_13, "0123456789012"). Barcode.UPC_A takes
 * 12 digits (or 11, the check digit added), EAN_13 13 (or 12), CODE_128 text of characters up to U+00FF
 */
export class Barcode {
    static EAN_13 = "ean13";
    static UPC_A = "upca";
    static CODE_128 = "code128";
    #o;
    #font = null;
    constructor(type, text) {
        if (![Barcode.EAN_13, Barcode.UPC_A, Barcode.CODE_128].includes(type)) {
            throw new TypeError("Barcode: Barcode.EAN_13, Barcode.UPC_A or Barcode.CODE_128");
        }
        this.#o = { type, text: String(text), x: 0, y: 0 };
    }
    /** Its top left corner */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    getLocation() {
        return [this.#o.x, this.#o.y];
    }
    /** The width of its narrowest bar, in points: 0.75 unless set */
    setModuleLength(moduleLength) {
        this.#o.moduleLength = moduleLength;
        return this;
    }
    /** The height of its bars, in modules: 50 unless set */
    setBarHeightFactor(barHeightFactor) {
        this.#o.barHeightFactor = barHeightFactor;
        return this;
    }
    /** The color of its bars and of its text: black unless set; a dark one, which scanners read */
    setModuleColor(color) {
        this.#o.color = color;
        return this;
    }
    /** The font of the text under its bars, sized to the module; none unless set */
    setFont(font) {
        this.#font = font == null ? null : fontOf(font, "setFont");
        return this;
    }
    /** What it holds, for screen readers: it needs one */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        own(page, "Barcode", this.#font);
        return page.draw({ op: "barcode", ...this.#o, font: this.#font?.id });
    }
}

/** QR code error correction, the share of it that may be lost and still read: L 7%, M 15%, Q 25%, H 30% */
export const ErrorCorrectionLevel = Object.freeze({ L: "L", M: "M", Q: "Q", H: "H" });

/** A QR code, as Java's: new QRCode("https://pdfjet.com", ErrorCorrectionLevel.M) */
export class QRCode {
    #o;
    constructor(text, errorCorrectionLevel = ErrorCorrectionLevel.M) {
        this.#o = { type: "qr", text: String(text), errorCorrection: errorCorrectionLevel, x: 0, y: 0 };
    }
    /** Its top left corner */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    /** The side of each of its squares, in points: 2 unless set */
    setModuleLength(moduleLength) {
        this.#o.moduleLength = moduleLength;
        return this;
    }
    /** The color of its squares: black unless set; a dark one, which scanners read */
    setModuleColor(color) {
        this.#o.color = color;
        return this;
    }
    /** What it holds, for screen readers: it needs one */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        return page.draw({ op: "barcode", ...this.#o });
    }
}

/**
 * An SVG, as Java's SVGImage: new SVGImage(pdf, svg), the SVG's text or its bytes, read once and drawn as often
 * as wanted. Its text, if it has any, in Plex Sans and its bold unless setFont and setBoldFont set others
 */
export class SVGImage {
    #pdf;
    #fonts = [];
    #id;
    #width;
    #height;
    #o = { x: 0, y: 0, scale: 1 };
    constructor(pdf, svg) {
        const read = drawSvg(handleOf(pdf), svg);
        this.#pdf = pdf;
        this.#id = read.svg;
        this.#width = read.width;
        this.#height = read.height;
    }
    /** Its top left corner */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    /** Scaled by the factor, from its size as read */
    scaleBy(factor) {
        this.#o.scale *= factor;
        return this;
    }
    getWidth() {
        return Math.fround(this.#width * Math.fround(this.#o.scale));
    }
    getHeight() {
        return Math.fround(this.#height * Math.fround(this.#o.scale));
    }
    /** What it shows, for screen readers: it needs one, as PDF/UA does */
    setAltDescription(text) {
        this.#o.altDescription = text;
        return this;
    }
    /** The language whose choices of its switch elements are drawn: the PDF's unless set */
    setLanguage(language) {
        this.#o.language = language;
        return this;
    }
    /** The font of its text */
    setFont(font) {
        this.#o.font = fontOf(font, "setFont").id;
        this.#fonts[0] = font;
        return this;
    }
    /** The font of its text of a weight of 600 or more */
    setBoldFont(font) {
        this.#o.boldFont = fontOf(font, "setBoldFont").id;
        this.#fonts[1] = font;
        return this;
    }
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page) {
        own(page, "SVGImage", this, ...this.#fonts);
        return page.draw({ op: "svg", ...this.#o, svg: this.#id });
    }
    /** @internal */
    get pdf() {
        return this.#pdf;
    }
}

/** The sides of a Cell's border */
export const Border = Object.freeze({ TOP: "top", BOTTOM: "bottom", LEFT: "left", RIGHT: "right", ALL: "all" });

/** A cell of a Table, as Java's: new Cell(font, text), its text wrapped to its column, broken at its line feeds */
// The styles of cells, as the setters set them: from its font's root, each
// setting one step to the next node, so that cells set alike end at one node,
// the key of the style they share (23 December 2026: each cell sent with its
// style, 196 bytes of JSON a cell, took most of a table's time). Each Font's
// nodes go with it.
const styleRoots = new WeakMap();

export class Cell {
    #font;
    #fallback = null;
    #o = { borders: [] };
    #node;
    constructor(font, text = "") {
        this.#font = fontOf(font, "Cell");
        this.#node = styleRoots.get(font);
        if (this.#node === undefined) {
            this.#node = new Map();
            styleRoots.set(font, this.#node);
        }
        this.#o.text = String(text);
    }
    #set(name, value) {
        // Not a number or a string: a style of its own, which the engine
        // reads and refuses if it is wrong, as each cell's was
        if (typeof value !== "number" && typeof value !== "string") {
            this.#node = new Map();
            return this;
        }
        // Each setter's values, a Map's keys: "255" apart from 255
        let values = this.#node.get(name);
        if (values === undefined) {
            values = new Map();
            this.#node.set(name, values);
        }
        let next = values.get(value);
        if (next === undefined) {
            next = new Map();
            values.set(value, next);
        }
        this.#node = next;
        return this;
    }
    setFont(font) {
        this.#font = fontOf(font, "setFont");
        return this.#set("font", font.id);
    }
    /** The font of the characters its font does not have */
    setFallbackFont(font) {
        this.#o.fallbackFont = fontOf(font, "setFallbackFont").id;
        this.#fallback = font;
        return this.#set("fallback", font.id);
    }
    setText(text) {
        this.#o.text = String(text);
        return this;
    }
    getText() {
        return this.#o.text;
    }
    /** The size of its text: its font's unless set */
    setFontSize(size) {
        this.#o.size = size;
        return this.#set("size", size);
    }
    /** All four sides' padding: 2 unless set */
    setPadding(padding) {
        this.#o.padding = { top: padding, bottom: padding, left: padding, right: padding };
        return this.#set("padding", padding);
    }
    setTopPadding(padding) {
        this.#o.padding = { ...this.#o.padding, top: padding };
        return this.#set("top", padding);
    }
    setBottomPadding(padding) {
        this.#o.padding = { ...this.#o.padding, bottom: padding };
        return this.#set("bottom", padding);
    }
    setLeftPadding(padding) {
        this.#o.padding = { ...this.#o.padding, left: padding };
        return this.#set("left", padding);
    }
    setRightPadding(padding) {
        this.#o.padding = { ...this.#o.padding, right: padding };
        return this.#set("right", padding);
    }
    setTextColor(color) {
        this.#o.color = color;
        return this.#set("color", color);
    }
    setBackgroundColor(color) {
        this.#o.backgroundColor = color;
        return this.#set("background", color);
    }
    /** A side of its border, Border.TOP and so on, shown or not */
    setBorder(border, visible) {
        this.#o.borders.push([border, visible]);
        return typeof visible === "boolean" ? this.#set(visible ? "border+" : "border-", border) : this.#set("", null);
    }
    /** All of its border shown or not */
    setBorders(borders) {
        return this.setBorder(Border.ALL, borders);
    }
    setTextAlignment(alignment) {
        this.#o.alignment = alignment;
        return this.#set("alignment", alignment);
    }
    /** The width of its border's lines, in points: 0, the thinnest a viewer draws, unless set */
    setBorderWidth(width) {
        this.#o.borderWidth = width;
        return this.#set("borderWidth", width);
    }
    /** The color of its border: black unless set, or the table's setCellBorderColor */
    setBorderColor(color) {
        this.#o.borderColor = color;
        return this.#set("borderColor", color);
    }
    /** What the engine draws: internal */
    get data() {
        return { ...this.#o, font: this.#font.id, size: this.#o.size ?? this.#font.getSize() };
    }
    /** Its text: internal */
    get text() {
        return this.#o.text;
    }
    /** Its style, all but its text, which cells set alike share: internal */
    get style() {
        const { text, ...style } = this.#o;
        return { ...style, font: this.#font.id, size: style.size ?? this.#font.getSize() };
    }
    /** The key of its style: one object for cells set alike; internal */
    get styleKey() {
        return this.#node;
    }
    /** Its fonts: internal */
    get fonts() {
        return [this.#font, this.#fallback];
    }
}

/**
 * A table of cells, as Java's Table: setTableData(rows), its first row the header, drawn again at the top of each
 * page it takes. The setters of its columns act in the order they are called, after setTableData, as Java's
 */
export class Table {
    #styleFonts = [];
    #rows = [];
    #steps = [];
    #o = { x: 0, y: 0 };
    #pages = [];
    #end = [0, 0];
    #footer = null;
    /** Its rows, each an array of Cells, the first the header */
    setTableData(rows) {
        if (!rows.every((row) => row.every((c) => c instanceof Cell))) {
            throw new TypeError("setTableData: rows of Cells");
        }
        this.#rows = rows;
        this.#steps = [];
        return this;
    }
    /** The last rows, its totals, drawn after the others as its footer */
    setNumberOfFooterRows(count) {
        this.#o.footerRows = count;
        return this;
    }
    /** Its top left corner, its top on the pages after the first too */
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    /** The top of its rows on the page it starts on, where it is not its location's */
    setFirstPageTopMargin(margin) {
        this.#o.firstPageTopMargin = margin;
        return this;
    }
    setBottomMargin(margin) {
        this.#o.bottomMargin = margin;
        return this;
    }
    /** Each column as wide as its widest text */
    autoAdjustColumnWidths() {
        this.#steps.push(["autoAdjustColumnWidths"]);
        return this;
    }
    /** Its columns made narrower, in proportion, to fit the width, if they are wider */
    fitToWidth(width) {
        this.#steps.push(["fitToWidth", width]);
        return this;
    }
    /** Its columns made the width, in proportion */
    setWidth(width) {
        this.#steps.push(["setWidth", width]);
        return this;
    }
    setColumnWidth(column, width) {
        this.#steps.push(["setColumnWidth", column, width]);
        return this;
    }
    setColumnWidthsInPercent(...percents) {
        this.#steps.push(["setColumnWidthsInPercent", ...percents]);
        return this;
    }
    /** The columns of numbers aligned to the right */
    rightAlignNumbers() {
        this.#steps.push(["rightAlignNumbers"]);
        return this;
    }
    /** A column's alignment, the first column 0 */
    setTextAlignmentInColumn(column, alignment) {
        this.#steps.push(["setTextAlignmentInColumn", column, alignment]);
        return this;
    }
    /** The borders of all of its cells shown or not */
    setCellBorders(borders) {
        this.#steps.push(["setCellBorders", borders]);
        return this;
    }
    setCellBorderColor(color) {
        this.#steps.push(["setCellBorderColor", color]);
        return this;
    }
    /** Its header row in the font and the colors */
    setHeaderRowStyle(font, textColor, backgroundColor) {
        fontOf(font, "setHeaderRowStyle");
        this.#styleFonts.push(font);
        this.#steps.push(["setHeaderRowStyle", font.id, textColor, backgroundColor, font.getSize()]);
        return this;
    }
    /**
     * The footer of each of its pages, centered at its bottom, "{page}" and "{pages}" their number and count, as a
     * BigTable's: in the font given, or the font of its header's first cell; none unless set; null or "" for none
     */
    setFooter(text, font = null) {
        if (!text) {
            this.#footer = null;
            return this;
        }
        // The font given, or the one set before; the header's at drawOn unless
        // either is
        const before = this.#footer?.font ?? null;
        this.#footer = { ...this.#footer, text, font: font == null ? before : fontOf(font, "setFooter") };
        return this;
    }
    /** The size of the footer's text, the size of its font unless set */
    setFooterFontSize(size) {
        this.#footer = { ...this.#footer, size };
        return this;
    }
    /** The distance from the bottom of the page to the footer's baseline, the font's ascent unless set */
    setFooterOffset(offset) {
        this.#footer = { ...this.#footer, offset };
        return this;
    }
    /**
     * Drawn from the page, the last one added, onto as many new pages of the size (the page's unless given) as it
     * takes: its right and its bottom, [x, y], on the last of getPages()
     */
    drawOn(page, pageSize = null) {
        const footer = this.#footer?.text
            ? { ...this.#footer, font: this.#footer.font ?? this.#rows[0]?.[0]?.fonts[0] }
            : null;
        if (footer && !footer.font) throw new TypeError("setFooter: a Font, for a table with no rows");
        own(page, "Table", ...this.#styleFonts, ...this.#rows.flatMap((row) => row.flatMap((c) => c.fonts)),
            footer?.font);
        // Each style once, and each cell its style's number and its text
        const styles = [];
        const index = new Map();
        const rows = this.#rows.map((row) => row.map((c) => {
            const key = c.styleKey;
            let i = index.get(key);
            if (i === undefined) {
                i = styles.length;
                styles.push(c.style);
                index.set(key, i);
            }
            return [i, c.text];
        }));
        const op = { op: "table", ...this.#o, styles, rows, steps: this.#steps };
        if (footer) {
            const { text, font, size, offset } = footer;
            op.footer = { text, font: font.id, size: size ?? font.getSize(), offset };
        }
        if (pageSize) [op.pageWidth, op.pageHeight] = pageSize;
        const { pages, x, y } = call(page.pdf, { ...op, page: page.id });
        const size = pageSize ?? [page.getWidth(), page.getHeight()];
        this.#pages = pages.map((id) => (id === page.id ? page : new Page(page.pdf, size, pageOf, id)));
        this.#end = [x, y];
        return this.#end;
    }
    /** The pages it was drawn on, the first the page drawOn was given */
    getPages() {
        return this.#pages;
    }
}

/**
 * A table of any number of rows, drawn a row at a time on as many pages as it takes, its header at the top of
 * each: new BigTable(pdf, headerFont, rowsFont, Letter.PORTRAIT), setTableData(header, rows), complete().
 * Fields too long for their columns wrap.
 */
export class BigTable {
    #pdf;
    #size;
    #o;
    #pages = [];
    #firstPage = null;
    #endY = 0;
    // Java's footer: "Page {page} of {pages}" in the header's font, unless set
    #footer = { text: "Page {page} of {pages}", font: null, size: 0, offset: -1 };
    #headerFont;
    constructor(pdf, headerFont, rowsFont, pageSize = Letter.PORTRAIT) {
        fontOf(headerFont, "BigTable");
        fontOf(rowsFont, "BigTable");
        own(pdf, "BigTable", headerFont, rowsFont);
        this.#pdf = pdf;
        this.#size = pageSize;
        this.#headerFont = headerFont;
        this.#o = {
            headerFont: headerFont.id,
            headerSize: headerFont.getSize(),
            rowsFont: rowsFont.id,
            rowsSize: rowsFont.getSize(),
            pageWidth: pageSize[0],
            pageHeight: pageSize[1],
            header: [],
            rows: [],
        };
    }
    /** The header, and the rows, each an array of strings */
    setTableData(header, rows) {
        this.#o.header = header;
        this.#o.rows = rows;
        return this;
    }
    setLocation(x, y) {
        this.#o.x = x;
        this.#o.y = y;
        return this;
    }
    setColumnWidths(...widths) {
        this.#o.columnWidths = widths.flat();
        return this;
    }
    setColumnWidthsInPercent(...percents) {
        this.#o.columnWidthsInPercent = percents.flat();
        return this;
    }
    /** A column's alignment, its header's and its fields': unless set, the right if most of its values are numbers */
    setTextAlignment(column, alignment) {
        (this.#o.alignments ??= {})[column] = alignment;
        return this;
    }
    /** The columns of numbers aligned to the right, as they are unless setTextAlignment sets them */
    rightAlignNumbers() {
        return this;
    }
    /** The fonts of the characters the header's font and the rows' do not have */
    setFallbackFonts(header, rows) {
        own(this.#pdf, "setFallbackFonts", header, rows);
        this.#o.headerFallbackFont = header == null ? null : fontOf(header, "setFallbackFonts").id;
        this.#o.rowsFallbackFont = rows == null ? null : fontOf(rows, "setFallbackFonts").id;
        return this;
    }
    setPadding(padding) {
        this.#o.padding = padding;
        return this;
    }
    setVerticalPadding(padding) {
        this.#o.verticalPadding = padding;
        return this;
    }
    /** The backdrop of the header */
    setHeaderColor(color) {
        this.#o.headerColor = color;
        return this;
    }
    /** The color of every other row, the header the first on each page: 0xf0f0f0 unless set; null for none */
    setShadingColor(color) {
        this.#o.shadingColor = color;
        return this;
    }
    /** Whether a field too long for its column wraps, as unless set, or is cut short, ending in " ..." */
    setWrapText(on) {
        this.#o.wrapText = on;
        return this;
    }
    /** The color of the lines: 0xb0b0b0 unless set; null for none */
    setBorderColor(color) {
        this.#o.borderColor = color;
        return this;
    }
    setBorderWidth(width) {
        this.#o.borderWidth = width;
        return this;
    }
    setVerticalLines(on) {
        this.#o.verticalLines = on;
        return this;
    }
    setTopLine(on) {
        this.#o.topLine = on;
        return this;
    }
    setBottomMargin(margin) {
        this.#o.bottomMargin = margin;
        return this;
    }
    /** The page the table starts on, at y, such as one with a title above it; the rest are new */
    setFirstPage(page, y) {
        if (!(page instanceof Page)) throw new TypeError("setFirstPage: a Page");
        own(this.#pdf, "setFirstPage", page);
        this.#firstPage = page;
        this.#o.firstPage = page.id;
        this.#o.firstPageY = y;
        return this;
    }
    /** Promises that every field fits its column on one line: none is measured for wrapping */
    setFieldsFit() {
        this.#o.fieldsFit = true;
        return this;
    }
    /**
     * The footer of each page, centered at its bottom, "{page}" and "{pages}" its number and their count:
     * "Page {page} of {pages}" in the header's font unless set; null or "" for none
     */
    setFooter(text, font = null) {
        this.#footer.text = text;
        this.#footer.font = font == null ? null : fontOf(font, "setFooter");
        own(this.#pdf, "setFooter", this.#footer.font);
        return this;
    }
    /** The size of the footer's text, the size of its font unless set */
    setFooterFontSize(size) {
        this.#footer.size = size;
        return this;
    }
    /** The distance from the bottom of the page to the footer's baseline, the font's ascent unless set */
    setFooterOffset(offset) {
        this.#footer.offset = offset;
        return this;
    }
    /** Drawn, on as many pages as it takes */
    complete() {
        const { text, font, size, offset } = this.#footer;
        let footer = null;
        if (text) {
            const f = font ?? this.#headerFont;
            footer = { text, font: f.id, size: size > 0 ? size : f.getSize() };
            if (offset >= 0) footer.offset = offset;
        }
        const { pages, endY } = call(this.#pdf, { op: "bigTable", ...this.#o, footer });
        const first = this.#firstPage;
        this.#pages = pages.map((id) => (id === first?.id ? first : new Page(this.#pdf, this.#size, pageOf, id)));
        this.#endY = endY;
    }
    /** The pages the table drew on, in order, setFirstPage's first: to draw a footer on each, say */
    getPages() {
        return this.#pages;
    }
    /** Where the last row ends, on the last page */
    getEndY() {
        return this.#endY;
    }
}
