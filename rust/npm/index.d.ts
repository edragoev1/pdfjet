// index.d.ts: the types of @pdfjet/core, written from the JSON Schema
// (../../json-schema/pdfjet.schema.json; the design: JSON-API.md) and
// checked against the examples by types-test.ts. The schema and the engine
// check what types cannot: a row as long as the header, a language tag
// well formed, the ids of images and fonts given.

/** A BCP 47 tag: "en" or, better, "en-US". */
export type Language = string;
/** "#1a2b3c" */
export type Color = string;
/** "Plex Sans" (the default) and "Cascadia Mono", built in, every weight of each; "Plex Serif" or any id of a font given as bytes (@pdfjet/core/fonts/ has Plex Serif's faces). */
export type Font = "Plex Sans" | "Plex Serif" | "Cascadia Mono" | (string & {});
export type Align = "left" | "center" | "right";
export type TextAlign = Align | "justify";

/** What a run, or a paragraph or heading for its runs, may set. */
export interface Look {
    bold?: boolean;
    /** 100 (thin) to 900 (black): 400 regular, 600 semibold, 700 bold. Plex Sans and Cascadia Mono, built in, have every weight to 700; a font given has its regular and bold faces, the bold from 600. Sets bold, as bold sets it. */
    weight?: number;
    /** Percent of the font's normal width: Plex Sans, built in, from 85 (condensed) to 100. */
    width?: number;
    italic?: boolean;
    /** A line through the text. */
    strikethrough?: boolean;
    font?: Font;
    /** Points. */
    size?: number;
    color?: Color;
    /** A link, tagged Link, underlined; in the links' color unless the run gives its own. */
    link?: string;
    /** For a run in another language than the document's, so that a screen reader changes voice. */
    language?: Language;
}

export interface Run extends Look {
    text: string;
}

/** A string ("\n" breaks the line) or a list of runs. */
export type Text = string | Run[];

export interface Heading extends Look {
    heading: Text;
    level: 1 | 2 | 3 | 4 | 5 | 6;
    align?: TextAlign;
}

export interface Paragraph extends Look {
    paragraph: Text;
    align?: TextAlign;
    /** At most this many lines: the text cut with … where it would go on. */
    maxLines?: number;
}

/** An item: a string, a list of runs, or the sub-list of the item before it. */
export type ListItem = string | Run[] | ListItem[];

interface ListBase {
    list: ListItem[];
    /** The space between the items, points: the list style's, or a fifth of the text's size, unless given. */
    itemSpace?: number;
}

/** A list: bullets, or numbered from 1, or from its start. */
export type List = (ListBase & { numbered?: false; start?: never }) | (ListBase & { numbered: true; start?: number });

export interface Column {
    /** A share of the table's width: 6, 1, 2, 2, or percentages. */
    width?: number;
    align?: Align;
    /** The background of the column's rows (not the header's), such as a weekend's. */
    background?: Color;
}

export type Row = Text[];

export interface Table {
    table: {
        /** Every column has a width, or none has: then the widths are fitted to the text. */
        columns?: (Column & { width: number })[] | (Column & { width?: never })[];
        /** Required: the header cells, for screen readers. */
        header: Row;
        rows: Row[];
        /** The totals, after the rows. */
        footer?: Row[];
        /**
         * Drawn by BigTable, for thousands of rows: each cell one line of text (strings, not runs),
         * numbers aligned right, columns fitted to their text or their widths' shares, the table set
         * smaller (down to 8 points) and its last columns cut to fit the page, a field too wide cut
         * with …; no footer rows, no align of the columns.
         */
        large?: boolean;
        /** The least height of the rows (not the header's), points; or "fill": the rows share the room left on the page. */
        rowHeight?: number | "fill";
    };
}

interface ImageBase {
    /** The id of the bytes given beside the JSON: PNG, JPEG, BMP, WebP or SVG. */
    image: string;
    /** Points. */
    width?: number;
    align?: Align;
    /** As large as the room left on the page lets it be, in the middle of it; no width or align with it. */
    fit?: "page";
    /** With fit: "page", its page turned to landscape for a wide image, portrait for a tall one. */
    turnPage?: boolean;
}

/** An image says what it shows (alt), or that it shows nothing to read (decorative). */
export type Image = (ImageBase & { alt: string; decorative?: never }) | (ImageBase & { decorative: true; alt?: never });

export interface Barcode {
    barcode: string;
    type: "qr" | "code128" | "ean13" | "upca";
    /** Required: what the code holds, for screen readers. */
    alt: string;
    /** A QR code's error correction: L 7%, M 15% (the default), Q 25%, H 30% of it may be lost and still read. */
    errorCorrection?: "L" | "M" | "Q" | "H";
    width?: number;
    align?: Align;
}

/** A bar of a bar chart: its name, at the left, and its value, at its end. */
export interface Bar {
    name: string;
    value: number;
}

/**
 * Horizontal bars that compare a few values, on a light panel: no axis, grid or legend. Each bar is as long as its
 * share of the largest value. One Figure, described from its title and values unless alt is given. Not in a header
 * or a footer; never broken over pages.
 */
export interface BarChart {
    /** The title, drawn at the top; "" for none. */
    barChart: string;
    /** Drawn small and gray under the title: the unit of the values, say. */
    subtitle?: string;
    /** 1 to 50 bars, drawn from the top. */
    bars: Bar[];
    /** The bar drawn navy, its name and value bold: the lowest or highest value, or its index, the first bar 0. */
    highlight?: "lowest" | "highest" | number;
    /** A dashed line across the bars at a value, a target or an average: "Target 50" under them. */
    reference?: { value: number; label?: string };
    /** The digits after the decimal point of every value, 0 to 6; else as many as a value needs, two at most. */
    fractionDigits?: number;
    /** What the chart shows, for a screen reader: else its title, subtitle and values. */
    alt?: string;
    /** Points: the width it is in unless given. */
    width?: number;
    align?: Align;
}

/** A line of a line chart: its name, and a value for each category, null where it has none (a gap). */
export interface LineOf {
    name: string;
    /** 1 to 500 values, less than 10^15 each way; no more than the categories, if given. */
    values: (number | null)[];
}

/**
 * A few lines over time, or over any categories in their order, left to right, on a light panel with a light
 * horizontal grid. Each line is labeled at its right end with its name and its last value, so the chart needs no
 * legend. One Figure, described from its data (each line's first, last and highest value) unless alt is given. Not
 * in a header or a footer; never broken over pages.
 */
export interface LineChart {
    /** The title, drawn at the top; "" for none. */
    lineChart: string;
    /** Drawn small and gray under the title: the unit of the values, say. */
    subtitle?: string;
    /** The names under the plot, left to right: years, months; up to 500. */
    categories?: string[];
    /** 1 to 10 lines. */
    lines: LineOf[];
    /** The line drawn navy, over the others, its label bold: its index, the first line 0. */
    highlight?: number;
    /** A dot at each value. */
    markers?: boolean;
    /** Each value written by its point, where the line leaves it room. */
    valueLabels?: boolean;
    /** The area between each line and 0 filled with a tint of its color. */
    areaFilled?: boolean;
    /** The title under the categories. */
    xAxisTitle?: string;
    /** The title up the left side of the plot. */
    yAxisTitle?: string;
    /**
     * The range of the vertical axis, [from, to]; else that of the values, rounded to steps. A line is cut at the
     * edge of the plot where a value is outside it, and the chart says how many are.
     */
    yAxisRange?: [number, number];
    /** What the chart shows, for a screen reader: else its title, subtitle and each line's values. */
    alt?: string;
    /** Points: the width it is in unless given. */
    width?: number;
    /** Points: three quarters of its width unless given. */
    height?: number;
    align?: Align;
}

/** A slice of a donut chart: its name, its value, and its color, "#1a2b3c", unless the next of the chart's own. */
export interface Slice {
    name: string;
    /** From 0, less than 10^15, in any unit: the chart works out the percentages. A value of 0 has no slice. */
    value: number;
    color?: string;
}

/**
 * A donut chart, or a pie chart when hole is 0: each slice its value's share of the sum of the values, its percentage
 * inside it and its name beside it, or in a legend under the circle. The percentages add up to 100. One Figure,
 * described from its data (each slice's name and percentage) unless alt is given. Not in a header or a footer; never
 * broken over pages.
 */
export interface DonutChart {
    /** The title, drawn at the top; "" for none. */
    donutChart: string;
    /** Drawn small and gray under the title: what the whole is, say. */
    subtitle?: string;
    /** 1 to 20 slices, clockwise from the top; one value above 0 at least. */
    slices: Slice[];
    /** The hole's share of the circle, 0 to 0.9: 0.6 unless given, 0 for a pie chart. */
    hole?: number;
    /** Written in the hole: the total, say. A pie chart does not write it. */
    centerText?: string;
    /** The names and the percentages in rows under the circle, in place of the names beside it: for many slices. */
    legend?: boolean;
    /** What the chart shows, for a screen reader: else its title, subtitle and each slice's percentage. */
    alt?: string;
    /** Points, of the circle: half the width it is in unless given; less where the names beside it have no room. */
    diameter?: number;
    align?: Align;
}

export interface Markdown {
    markdown: string;
}

export interface PageBreak {
    pageBreak: true;
    /** The size and orientation of the pages from this one on; the margins stay the document's. */
    page?: Omit<Page, "margins">;
}

/** What a column holds: no page break or columns; a table on one page, not large. */
export type ColumnElement = Heading | Paragraph | List | Table | Image | Barcode | BarChart | LineChart | DonutChart | Markdown;

interface ColumnOf {
    content: ColumnElement[];
}

/** A row of columns, each a section, read column by column, never broken over pages. */
export interface Columns {
    /** Every column has a width (a share), or none has. */
    columns: (ColumnOf & { width: number })[] | (ColumnOf & { width?: never })[];
}

export type Element =
    | Heading
    | Paragraph
    | List
    | Table
    | Image
    | Barcode
    | BarChart
    | LineChart
    | DonutChart
    | Markdown
    | PageBreak
    | Columns;

/** A page's header or footer: drawn on every page, skipped by screen readers. {page} and {pages} are filled in. */
export type HeaderElement = Paragraph | Image | Barcode | Columns;

export interface Style {
    font?: Font;
    size?: number;
    color?: Color;
    bold?: boolean;
    /** 100 (thin) to 900 (black): 400 regular, 600 semibold, 700 bold. Plex Sans and Cascadia Mono, built in, have every weight to 700; a font given has its regular and bold faces, the bold from 600. Sets bold, as bold sets it. */
    weight?: number;
    /** Percent of the font's normal width: Plex Sans, built in, from 85 (condensed) to 100. */
    width?: number;
    italic?: boolean;
    lineHeight?: number;
    spaceAfter?: number;
}

export interface TableStyle {
    font?: Font;
    size?: number;
    color?: Color;
    spaceAfter?: number;
    headerBackground?: Color;
    lines?: Color;
    stripe?: Color;
    /** The header row's size, else the table's. */
    headerSize?: number;
    /** The header row's alignment, else its columns'. */
    headerAlign?: Align;
}

export interface ListStyle extends Style {
    /** The space between the items of every list, points. */
    itemSpace?: number;
}

export interface Styles {
    body?: Style;
    heading1?: Style;
    heading2?: Style;
    heading3?: Style;
    heading4?: Style;
    heading5?: Style;
    heading6?: Style;
    list?: ListStyle;
    table?: TableStyle;
    link?: Style;
    header?: Style;
    footer?: Style;
    /** Rows of columns: the space after each, points (else the space after their columns' last elements). */
    columns?: { spaceAfter?: number };
}

export interface Page {
    /** A size by its name, or [width, height] in points (72 to the inch), such as [288, 432] for a 4 x 6 inch label. */
    size?: "Letter" | "Legal" | "Tabloid" | "A3" | "A4" | "A5" | [number, number];
    orientation?: "portrait" | "landscape";
    /** Points: top, right, bottom, left. */
    margins?: [number, number, number, number];
}

/** A file the document carries, as PDF/A-3's associated files. */
export interface Attachment {
    /** The id of its bytes, given in the files of the options. */
    file: string;
    /** Its file name, such as "invoice.xml": one of its own. */
    name: string;
    /** How it relates to the document: Unspecified unless given. */
    relationship?: "Source" | "Data" | "Alternative" | "Supplement" | "Unspecified";
    /** Such as "text/xml": by the extension of the name unless given. */
    mediaType?: string;
    /** What it is: its name unless given. */
    description?: string;
}

/** A document of PDFjet's JSON: always PDF/UA-1 and PDF/A-3a. */
export interface Document {
    $schema?: string;
    /** Required: read first by a screen reader. */
    title: string;
    /** Required: the document's language. */
    language: Language;
    /**
     * The standard ligatures of the fonts, fi, fl, ffi and the others a font's designer drew, each drawn as one glyph
     * and copied and searched as its letters; Latin, Greek, Cyrillic and Armenian text. Off unless true.
     */
    ligatures?: boolean;
    /**
     * The kerning of the fonts, the space between pairs such as AV and To as the font's designer set it. Off unless
     * true: without it the text is drawn faster, every letter at its own width.
     */
    kerning?: boolean;
    page?: Page;
    styles?: Styles;
    header?: HeaderElement[];
    footer?: HeaderElement[];
    content: Element[];
    attachments?: Attachment[];
}

// A WebCrypto key, of the DOM's types or of Node's (node:crypto's
// webcrypto, whose KeyUsage differs): signing hands it to WebCrypto as given
interface WebCryptoKey {
    readonly type: string;
    readonly algorithm: { readonly name: string };
    readonly usages: readonly string[];
}
// A compiled WebAssembly.Module, as the project's own types have it: the
// DOM's or a Worker's; never in Node's, whose lib has no WebAssembly
type WasmModule = typeof globalThis extends { WebAssembly: { Module: abstract new (...args: never[]) => infer M } }
    ? M : never;

export type Bytes = Uint8Array | ArrayBuffer | ArrayBufferView;

/** A font's faces, each an .otf; one of them is enough for a font used in it alone. */
export interface FontFaces {
    regular?: Bytes | VariableFace | PreparedFont;
    bold?: Bytes | VariableFace | PreparedFont;
    italic?: Bytes | VariableFace | PreparedFont;
    boldItalic?: Bytes | VariableFace | PreparedFont;
}

/**
 * A variable font, a .ttf with fvar and gvar tables or a .otf with fvar and CFF2 tables (such as Source Serif 4), at
 * the values of its axes, by their tags, such as { wght: 350 }: PDFjet makes the instance, a static font, and keeps it
 * for the next documents, up to 4 MB of instances, or the size setVariableFontCacheSize sets. They are kept by the
 * bytes given: give the same object each time.
 * An axis not given keeps its default, and a value outside an axis's range is taken as its nearest end.
 */
export interface VariableFace {
    variable: Bytes;
    axes: Record<string, number>;
}

export interface Options {
    /** The images, by the ids the document gives them. */
    images?: Record<string, Bytes | PreparedImage>;
    /**
     * The user's fonts by id: the bytes of one face (regular), a prepared font, a variable font at its axes' values, or
     * its faces.
     */
    fonts?: Record<string, Bytes | VariableFace | PreparedFont | FontFaces>;
    /** The files the document attaches, by the ids its attachments give them. */
    files?: Record<string, Bytes>;
    /** The PDF signed as it is made: PDFjet Pro's module. */
    sign?: SignOptions;
}

/**
 * How a PDF is signed: PAdES baseline B-B, B-T, B-LT or B-LTA, /SubFilter
 * /ETSI.CAdES.detached, by an incremental update. Give key or signer.
 */
export interface SignOptions {
    /** The signer's certificate, then its CAs': PEM text, or DER bytes, or a list of either. */
    certificates: string | Bytes | (string | Bytes)[];
    /** The private key: unencrypted PKCS #8 PEM text ("-----BEGIN PRIVATE KEY-----"), or a WebCrypto CryptoKey. */
    key?: string | WebCryptoKey;
    /**
     * Signs the data with the certificate's key, in place of key: a key
     * service or a hardware module. RSA: PKCS #1 v1.5 (or RSASSA-PSS with
     * rsaPss) of the data, hashed with hash; EC: ECDSA, DER or r and s.
     */
    signer?: (data: Uint8Array, hash: "SHA-256" | "SHA-384" | "SHA-512") => Promise<Bytes> | Bytes;
    /** RSASSA-PSS, the salt as long as the digest, for an RSA key; PKCS #1 v1.5 without it. */
    rsaPss?: boolean;
    /** The digest algorithm; SHA-256 without it. */
    digest?: "SHA-256" | "SHA-384" | "SHA-512";
    reason?: string;
    location?: string;
    contactInfo?: string;
    /** The name of the empty signature field to sign, or of the new field; Signature1 and so on without it. */
    field?: string;
    /** A visible field: its page index, from 0, ... */
    page?: number;
    /** ... and [x, y, width, height] in points from the top left corner of the page. Invisible on the first page without it. */
    position?: [number, number, number, number];
    /** The signing time the signature claims; now without it. */
    signingTime?: Date;
    /**
     * The time stamp authority (RFC 3161) whose token makes the signature
     * B-T: its URL; or { url, username, password, timeout }, the password
     * over HTTPS only, the timeout in milliseconds (30,000 without it, 0
     * for none); or a function that sends the request (the DER of a
     * TimeStampReq) and returns the response.
     */
    timeStamp?: string | URL | TimeStampAuthority | ((request: Uint8Array) => Promise<Bytes> | Bytes);
    /**
     * The PAdES baseline level: B-B without timeStamp, B-T with it; B-LT
     * adds the validation data of the signature (certificate chains, OCSP
     * responses, CRLs) and B-LTA a document time stamp after it, both
     * with timeStamp.
     */
    level?: "B-B" | "B-T" | "B-LT" | "B-LTA";
    /** Where B-LT and B-LTA find the validation data. */
    validation?: ValidationOptions;
}

/**
 * The validation data of B-LT and B-LTA: what is given here is used first,
 * and the rest fetched from the addresses in the certificates.
 */
export interface ValidationOptions {
    /** Certificates of CAs that the chains lack, PEM or DER, or a list of either. */
    certificates?: string | Bytes | (string | Bytes)[];
    /** OCSP responses, DER. */
    ocspResponses?: Bytes[];
    /** CRLs, DER. */
    crls?: Bytes[];
    /** Whether to fetch what is not given: true without it. */
    fetching?: boolean;
    /** The timeout of each fetch in milliseconds: 30,000 without it, 0 for none. */
    timeout?: number;
}

/** What the engine refuses, in words that say where: "content[2].table.rows[1]: 3 cells, and a header of 4". */
export class PdfjetError extends Error {
    name: "PdfjetError";
}

/** A time stamp authority reached over HTTP or HTTPS. */
export interface TimeStampAuthority {
    url: string | URL;
    username?: string;
    password?: string;
    timeout?: number;
}

/** The PDF of the document. The document may be its JSON text. */
export function pdf(document: Document | string, options?: Options): Promise<Uint8Array<ArrayBuffer>>;

/** The PDF signed by an incremental update, PAdES B-B, B-T, B-LT or B-LTA: its bytes stay, the signature after them. PDFjet Pro's module. */
export function sign(pdf: Bytes, options: SignOptions): Promise<Uint8Array<ArrayBuffer>>;

/**
 * Sets how many bytes of instances of variable fonts are kept for the next documents, 4 MB unless set: more for a font
 * whose instances are large, such as Noto Sans CJK, of 18 MB each, or 0 to keep none. Those used least recently are
 * let go until those kept fit.
 */
export function setVariableFontCacheSize(bytes: number): void;

/** A font prepared by prepareFont, given in place of its bytes. */
export class PreparedFont {
    // Only one made by prepareFont: not any object, nor a string
    #prepared;
    private constructor();
}

/** An image prepared by prepareImage, given in place of its bytes. */
export class PreparedImage {
    // Only one made by prepareImage: not any object, nor a string
    #prepared;
    private constructor();
}

/**
 * A font's bytes made ready for many pdf() calls, as a server or a batch makes them: copied into the engine and parsed
 * once, not for each document; each document still embeds only the characters it draws. The bytes are copied: a
 * change to them after does not change the font. Let go when the object is no longer used.
 */
export function prepareFont(bytes: Bytes): PreparedFont;

/**
 * An image's bytes made ready for many pdf() calls, such as a logo on every invoice: a PNG, JPEG, BMP or WebP read,
 * decoded and compressed once, at the first pdf() that draws it, not for each document (an SVG is still read by each). The
 * bytes are copied: a change to them after does not change the image. Let go when the object is no longer used.
 */
export function prepareImage(bytes: Bytes): PreparedImage;

/**
 * Loads the WebAssembly module before the first pdf(), or from elsewhere:
 * a URL, a Response, its bytes, or a WebAssembly.Module. Without it, the
 * first pdf() loads pdfjet.wasm from beside this file.
 */
export function init(
    source?: string | URL | Response | ArrayBuffer | ArrayBufferView | WasmModule,
): Promise<void>;

// The builder: a document a step at a time, the same Document underneath.

/** A string, a run, or strings and runs: "Pay by ", bold("15 January"), "." */
export type BuilderText = string | Run | (string | Run)[];

/** A cell: text, or a number written as it is (money is formatted by the program). */
export type Cell = BuilderText | number;

/** An item: text; an array that holds a run is one item's text, any other the sub-list of the item before. */
export type BuilderListItem = string | Run | (string | Run)[] | BuilderListItem[];

/** A run of text with a look: bold, italic, a font, a size, a color, a link. */
export function run(text: string | Run, look?: Look): Run;
export function bold(text: string | Run): Run;
export function italic(text: string | Run): Run;
export function link(text: string | Run, url: string): Run;
export function color(text: string | Run, value: Color): Run;

export type HeadingOptions = Look & { align?: TextAlign };
export type ParagraphOptions = Look & { align?: TextAlign; maxLines?: number };
export type ListOptions = { itemSpace?: number }
    & ({ numbered?: false; start?: never } | { numbered: true; start?: number });
export type ImageOptions = ({ alt: string; decorative?: never } | { decorative: true; alt?: never }) & {
    width?: number;
    align?: Align;
    fit?: "page";
    turnPage?: boolean;
};
export type BarcodeOptions = { alt: string; errorCorrection?: "L" | "M" | "Q" | "H"; width?: number; align?: Align };
export type BarChartOptions = Omit<BarChart, "barChart" | "bars">;
export type LineChartOptions = Omit<LineChart, "lineChart" | "lines">;
export type DonutChartOptions = Omit<DonutChart, "donutChart" | "slices">;
export type TableOptions = {
    /** A share of the width for each column: 6, 1, 2, 2. */
    widths?: number[];
    /** The alignment of each column. */
    align?: (Align | undefined)[];
    /** The background of each column's rows. */
    background?: (Color | undefined)[];
    large?: boolean;
    rowHeight?: number | "fill";
};
export type AttachOptions = Omit<Attachment, "file" | "name">;

/** A table's rows and totals, added a row at a time. */
export interface TableBuilder {
    row(...cells: Cell[]): this;
    /** A row of the totals, after the rows. */
    footer(...cells: Cell[]): this;
}

/** A bar chart's bars, added a bar at a time. */
export interface BarChartBuilder {
    bar(name: string, value: number): this;
}

/** A line chart's lines, added a line at a time. */
export interface LineChartBuilder {
    line(name: string, values: (number | null)[]): this;
}

/** A donut chart's slices, added a slice at a time. */
export interface DonutChartBuilder {
    slice(name: string, value: number, color?: string): this;
}

/** What a column holds. */
export interface ColumnContent {
    heading(text: BuilderText, level?: Heading["level"], options?: HeadingOptions): this;
    paragraph(text: BuilderText, options?: ParagraphOptions): this;
    list(items: BuilderListItem[], options?: ListOptions): this;
    table(header: Cell[], options?: Omit<TableOptions, "large">): TableBuilder;
    image(bytes: Bytes | PreparedImage, options: ImageOptions): this;
    barcode(value: string, type: Barcode["type"], options: BarcodeOptions): this;
    /** A bar chart: bar() adds its bars, from the top. */
    barChart(title: string, options?: BarChartOptions): BarChartBuilder;
    /** A line chart: line() adds its lines. */
    lineChart(title: string, options?: LineChartOptions): LineChartBuilder;
    /** A donut chart, or a pie chart with hole 0: slice() adds its slices. */
    donutChart(title: string, options?: DonutChartOptions): DonutChartBuilder;
    markdown(text: string): this;
    add(element: ColumnElement): this;
}

/** A row of columns: column() adds the next one, to fill. */
export interface ColumnsBuilder {
    column(): ColumnContent;
}

/** What a page's header or footer holds: "{page}" and "{pages}" are filled in. */
export interface HeaderContent {
    paragraph(text: BuilderText, options?: ParagraphOptions): this;
    image(bytes: Bytes | PreparedImage, options: ImageOptions): this;
    barcode(value: string, type: Barcode["type"], options: BarcodeOptions): this;
    columns(widths?: number[]): ColumnsBuilder;
    add(element: HeaderElement): this;
}

/** A document built a step at a time; pdf() makes it. The images, fonts and files are given as bytes. */
export class DocumentBuilder {
    constructor(init: Omit<Document, "content" | "header" | "footer" | "attachments">);
    readonly header: HeaderContent;
    readonly footer: HeaderContent;
    heading(text: BuilderText, level?: Heading["level"], options?: HeadingOptions): this;
    paragraph(text: BuilderText, options?: ParagraphOptions): this;
    list(items: BuilderListItem[], options?: ListOptions): this;
    table(header: Cell[], options?: TableOptions): TableBuilder;
    image(bytes: Bytes | PreparedImage, options: ImageOptions): this;
    barcode(value: string, type: Barcode["type"], options: BarcodeOptions): this;
    /** A bar chart: bar() adds its bars, from the top. */
    barChart(title: string, options?: BarChartOptions): BarChartBuilder;
    /** A line chart: line() adds its lines. */
    lineChart(title: string, options?: LineChartOptions): LineChartBuilder;
    /** A donut chart, or a pie chart with hole 0: slice() adds its slices. */
    donutChart(title: string, options?: DonutChartOptions): DonutChartBuilder;
    markdown(text: string): this;
    /** A row of columns, each a share of the width if widths are given. */
    columns(widths?: number[]): ColumnsBuilder;
    pageBreak(page?: PageBreak["page"]): this;
    /** Any element as an object: the two styles mix. */
    add(element: Element): this;
    /** A font of one's own, used by its id in font. */
    font(id: string, bytes: Bytes | VariableFace | PreparedFont | FontFaces): this;
    /** A file the document carries, such as an e-invoice's XML. */
    attach(bytes: Bytes, name: string, options?: AttachOptions): this;
    /** The document and the options of pdf(document, options), the options given included. */
    build(options?: Options): { document: Document; options: Options };
    /** The PDF. The options as pdf()'s, such as sign with PDFjet Pro. */
    pdf(options?: Options): Promise<Uint8Array<ArrayBuffer>>;
    /** The Document, so that JSON.stringify sends it. */
    toJSON(): Document;
}
