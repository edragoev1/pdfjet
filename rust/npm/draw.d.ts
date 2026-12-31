// @pdfjet/core/draw: PDFs drawn object by object, with classes named and
// set as PDFjet's for Java and C#. Coordinates are points from the top left
// of the page. A preview: text lines and blocks, rectangles, lines and
// images so far.

import type { PreparedFont } from "./index.js";
export { PdfjetError, PreparedFont, prepareFont } from "./index.js";

/** Loads the WebAssembly module now, or another one (PDFjet Pro's); PDF.create() loads the core's if none is */
export function init(
    source?: string | URL | Response | ArrayBuffer | ArrayBufferView | WebAssembly.Module,
): Promise<void>;

/** A color: 0xRRGGBB, "#rrggbb", or a name such as "blue"; -1 or "none" for none */
export type ColorValue = number | string;

/** The colors by name, 0xRRGGBB, as Java's Color */
export declare const Color: { readonly none: -1; readonly transparent: -1 } & { readonly [name: string]: number };

/** A page size in points: [width, height] */
export type PageSize = readonly [number, number];
type Sizes = { readonly PORTRAIT: PageSize; readonly LANDSCAPE: PageSize };
export declare const Letter: Sizes;
export declare const Legal: Sizes;
export declare const A3: Sizes;
export declare const A4: Sizes;
export declare const A5: Sizes;

export type ComplianceValue = "PDF_A_3A_UA_1" | "PDF_UA_1";
/** PDF/A-3a with PDF/UA-1 (the default), or PDF/UA-1 alone */
export declare const Compliance: { readonly PDF_A_3A_UA_1: "PDF_A_3A_UA_1"; readonly PDF_UA_1: "PDF_UA_1" };

export type AlignmentValue = "left" | "center" | "right";
export declare const Alignment: { readonly LEFT: "left"; readonly CENTER: "center"; readonly RIGHT: "right" };

/** The structure type of text, which screen readers announce */
export type StructureType =
    | "P" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "Span" | "Em" | "Strong" | "Code"
    | "Title" | "Lbl" | "BlockQuote" | "Caption" | "Artifact";
export declare const StructElem: {
    readonly P: "P"; readonly H1: "H1"; readonly H2: "H2"; readonly H3: "H3"; readonly H4: "H4";
    readonly H5: "H5"; readonly H6: "H6"; readonly SPAN: "Span"; readonly EM: "Em"; readonly STRONG: "Strong";
    readonly CODE: "Code"; readonly TITLE: "Title"; readonly LBL: "Lbl"; readonly BLOCK_QUOTE: "BlockQuote";
    readonly CAPTION: "Caption";
    /** Not content: a page's header, footer or number, which a screen reader skips */
    readonly ARTIFACT: "Artifact";
};

export interface PDFOptions {
    /** The title, which screen readers announce: PDF/UA needs one */
    title: string;
    /** Who wrote it */
    author?: string;
    /** What it is about */
    subject?: string;
    /** The words to find it by */
    keywords?: string;
    /** The program it was written in */
    creator?: string;
    /** The language of the document, "en-US" unless given */
    language?: string;
    compliance?: ComplianceValue;
}

/** A PDF being made: await PDF.create(options), draw on its pages, then complete() for its bytes */
export declare class PDF implements Disposable {
    private constructor();
    static create(options: PDFOptions): Promise<PDF>;
    /** The PDF's bytes; the PDF is let go */
    complete(): Uint8Array;
    /**
     * A PDF made of the pages of existing PDFs, and new pages between them:
     * pdf.read(bytes), then pdf.merge(document) or pdf.mergeExcept(document, 2)
     * for its pages, each a Page to draw on. A PDF 1.7, not PDF/UA or PDF/A.
     */
    static edit(): Promise<PDF>;
    /** A PDF to take pages of, as Java's pdf.read: pass it to merge or mergeExcept */
    read(bytes: Uint8Array | ArrayBuffer): ReadPDF;
    /** The pages of a PDF read, after the pages before: all of them, or those numbered, from 1, in that order */
    merge(document: ReadPDF, ...pageNumbers: number[]): Page[];
    /** The pages of a PDF read but those numbered, from 1: how pages are deleted */
    mergeExcept(document: ReadPDF, ...pageNumbers: number[]): Page[];
    /** What the PDF says of itself; one made with PDF.edit() keeps what the first PDF merged says, unless set */
    setTitle(title: string): this;
    setAuthor(author: string): this;
    setSubject(subject: string): this;
    setKeywords(keywords: string): this;
    /** The program the document was written in */
    setCreator(creator: string): this;
    /** The PDF let go without its bytes */
    close(): void;
    [Symbol.dispose](): void;
}

export interface BuiltInFontOptions {
    size?: number;
    /** 100 to 900; Plex Sans 100 to 700, Cascadia Mono 200 to 700 (beyond, the nearest) */
    weight?: number;
    /** Plex Sans: 85 to 100 percent */
    width?: number;
    /** Plex Sans only */
    italic?: boolean;
    /** The kerning of pairs such as AV and To: off unless true */
    kerning?: boolean;
}

export interface FontOptions {
    size?: number;
    kerning?: boolean;
}

/** A font of the PDF: "Plex Sans" or "Cascadia Mono" at any weight, built in; or the bytes of an .otf or a .ttf */
export declare class Font {
    constructor(pdf: PDF, family: "Plex Sans" | "Cascadia Mono", options?: BuiltInFontOptions);
    constructor(pdf: PDF, bytes: Uint8Array | ArrayBuffer | PreparedFont, options?: FontOptions);
    setSize(size: number): this;
    getSize(): number;
    setKernPairs(on: boolean): this;
    /** The width of the text in points, at the font's size or the size given */
    stringWidth(text: string, size?: number): number;
    getAscent(size?: number): number;
    getDescent(size?: number): number;
    getBodyHeight(size?: number): number;
}

/** A PDF read by pdf.read(bytes), whose pages merge takes */
export interface ReadPDF {
    readonly doc: number;
    readonly pageCount: number;
}

/** A page of the PDF, Letter.PORTRAIT unless another size is given */
export declare class Page {
    constructor(pdf: PDF, pageSize?: PageSize);
    /** How far a page of a PDF made with PDF.edit() is turned clockwise: 0, 90, 180 or 270 */
    getRotation(): number;
    /** Turns a page of a PDF made with PDF.edit() clockwise: page.setRotation(page.getRotation() + 90) */
    setRotation(degrees: number): this;
    getWidth(): number;
    getHeight(): number;
}

/** Where a drawing ended: [x, y] */
export type XY = [number, number];

export interface TextLineOptions {
    x?: number;
    y?: number;
    fontSize?: number;
    textColor?: ColorValue;
    decorationColor?: ColorValue;
    underline?: boolean;
    strikeout?: boolean;
    language?: string;
    altDescription?: string;
    structureType?: StructureType;
    URIAction?: string;
    highlightColors?: Record<string, ColorValue>;
}

/** A line of text, its baseline at (x, y) */
export declare class TextLine {
    constructor(font: Font, text?: string, options?: TextLineOptions);
    setText(text: string): this;
    getText(): string;
    setFont(font: Font): this;
    setFontSize(size: number): this;
    setLocation(x: number, y: number): this;
    setTextColor(color: ColorValue): this;
    setDecorationColor(color: ColorValue): this;
    setUnderline(on?: boolean): this;
    setStrikeout(on?: boolean): this;
    /** The language of the text, if not the document's, for screen readers: "el", "bg" */
    setLanguage(language: string): this;
    setAltDescription(text: string): this;
    setStructureType(type: StructureType): this;
    /** Words drawn in colors of their own, { Everyone: Color.darkred }: as written, or a word in lower case */
    setHighlightColors(colors: Record<string, ColorValue>): this;
    /** A link: the text opens the URI */
    setURIAction(uri: string): this;
    getWidth(): number;
    /** Drawn: the end of the line, [x + its width, y] */
    drawOn(page: Page): XY;
}

export interface TextBlockOptions {
    x?: number;
    y?: number;
    fontSize?: number;
    width?: number;
    height?: number;
    padding?: number;
    lineSpacing?: number;
    textColor?: ColorValue;
    borderColor?: ColorValue;
    borderWidth?: number;
    cornerRadius?: number;
    textAlignment?: AlignmentValue;
    language?: string;
    structureType?: StructureType;
    underline?: boolean;
    strikeout?: boolean;
    highlightColors?: Record<string, ColorValue>;
}

/** A block of text wrapped to its width (500 unless set), with padding and a border if set */
export declare class TextBlock {
    constructor(font: Font, text?: string, options?: TextBlockOptions);
    setText(text: string): this;
    setFont(font: Font): this;
    setFontSize(size: number): this;
    setLocation(x: number, y: number): this;
    setSize(width: number, height: number): this;
    setWidth(width: number): this;
    /** The height, the lines that do not fit cut with "..."; 0 (the default) for as tall as its text */
    setHeight(height: number): this;
    setPadding(padding: number): this;
    setLineSpacing(spacing: number): this;
    setTextColor(color: ColorValue): this;
    setBorderColor(color: ColorValue): this;
    setBorderWidth(width: number): this;
    setCornerRadius(radius: number): this;
    setTextAlignment(alignment: AlignmentValue): this;
    setLanguage(language: string): this;
    setStructureType(type: StructureType): this;
    setUnderline(on?: boolean): this;
    setStrikeout(on?: boolean): this;
    /** Words drawn in colors of their own, { Everyone: Color.darkred }, matched ignoring case */
    setHighlightColors(colors: Record<string, ColorValue>): this;
    /** The height it is drawn, its lines and its padding */
    getHeight(): number;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

export type ParagraphAlignmentValue = "left" | "center" | "right" | "justify";

/** A paragraph of a TextFrame, as Java's: new Paragraph(new TextLine(font, text)), more lines added after it */
export declare class Paragraph {
    constructor(text?: TextLine);
    /** A text line, after a space, its own font, size and color */
    add(text: TextLine): this;
    /** A text line that goes on from the one before it, with no space between: a word partly bold */
    addJoined(text: TextLine): this;
    /** Makes it an item of a list: its label, "•" or "1.", drawn the indent, in points, left of its text */
    setListLabel(label: TextLine, indent: number): this;
    /** What a screen reader announces it as: StructElem.P unless set, or H1, H2... for a heading */
    setStructureType(type: StructureType): this;
    /** "left" unless set, "center", "right" or "justify" */
    setTextAlignment(alignment: ParagraphAlignmentValue): this;
    getTextLines(): TextLine[];
}

/**
 * Paragraphs wrapped in a frame, as Java's TextFrame: drawOn(page) draws as many as fit its height, and the next
 * drawOn, on another page, goes on from there while hasMoreText(). Its paragraphs are read at its first drawOn
 * or skip
 */
export declare class TextFrame {
    constructor(paragraphs: readonly Paragraph[]);
    setLocation(x: number, y: number): this;
    /** 500 unless set */
    setWidth(width: number): this;
    /** The height its text may take on a page: 0, unless set, for all of it */
    setHeight(height: number): this;
    getWidth(): number;
    getHeight(): number;
    /** The space between its paragraphs, in points: an empty line unless set */
    setParagraphGap(gap: number): this;
    /** The spacing of its lines, 1 unless set */
    setLineSpacing(spacing: number): this;
    /**
     * True lays its paragraphs out as a word processor does: a paragraph on the next line, with no empty line
     * between; an empty line above a heading, which is never the last row of a frame; a list's items indented,
     * their labels at the frame's left, a numbered list tagged so. False unless set; read at the first drawOn
     * or skip
     */
    setWordProcessorLayout(on: boolean): this;
    /**
     * In the word processor's layout, the baseline of the first row at least this far under the frame's top, so
     * that the rows of frames side by side are level: the largest getFirstRowAscent of them. 0 unless set
     */
    setFirstRowAscent(ascent: number): this;
    /** How far under the frame's top its first row's own text needed it, when last drawn or skipped; 0 before */
    getFirstRowAscent(): number;
    /** Drawn, as much as fits, from where the last drawOn or skip stopped: [x, y], the frame's bottom */
    drawOn(page: Page): XY;
    /** As drawOn, drawing nothing: what fits passed over, for the next drawOn to go on after */
    skip(): XY;
    /** The bottom of the text drawn, or skipped, last */
    getTextBottom(): number;
    /** Whether it has text not drawn yet: before its first drawOn, whether its paragraphs have any */
    hasMoreText(): boolean;
}

/** A rectangle: a border if a border color is set (0.5 points wide), filled if a fill color is */
export declare class Rect {
    constructor(x?: number, y?: number, width?: number, height?: number);
    setLocation(x: number, y: number): this;
    setSize(width: number, height: number): this;
    setBorderColor(color: ColorValue): this;
    setFillColor(color: ColorValue): this;
    setBorderWidth(width: number): this;
    setCornerRadius(radius: number): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/** What is in a CheckBox */
export declare const Mark: { readonly UNCHECK: ""; readonly CHECK: "check"; readonly X: "x" };
export type MarkValue = "" | "check" | "x";

/**
 * A check box and its label printed on the page, as Java's: new CheckBox(font, "Java").check(Mark.CHECK). The
 * label is 12 points unless setFontSize sets another size. It is drawn, not a field that a reader fills in
 */
export declare class CheckBox {
    constructor(font: Font, label?: string);
    /** The top left corner of the box */
    setLocation(x: number, y: number): this;
    setFontSize(size: number): this;
    setBorderColor(color: ColorValue): this;
    setCheckmarkColor(color: ColorValue): this;
    /** What is in the box: Mark.CHECK, Mark.X or, unless set, Mark.UNCHECK */
    check(mark: MarkValue): this;
    /** Makes the label, in blue, a link to the address */
    setURIAction(uri: string): this;
    /** What a screen reader says of it */
    setAltDescription(text: string): this;
    /** What a screen reader reads in place of the label */
    setActualText(text: string): this;
    /**
     * Drawn: where it ends, [x, y], with room after the label for the next one. drawOn(null) measures it
     * without drawing it
     */
    drawOn(page: Page | null): XY;
}

/**
 * A radio button and its label printed on the page, as Java's: new RadioButton(font, "Yes").select(true). It is
 * drawn, not a field that a reader fills in
 */
export declare class RadioButton {
    constructor(font: Font, label?: string);
    /** The top left corner of the button */
    setLocation(x: number, y: number): this;
    setFontSize(size: number): this;
    select(selected?: boolean): this;
    /** Makes the label, in blue, a link to the address */
    setURIAction(uri: string): this;
    /** What a screen reader says of it */
    setAltDescription(text: string): this;
    /** What a screen reader reads in place of the label */
    setActualText(text: string): this;
    /**
     * Drawn: where it ends, [x, y], with room after the label for the next one. drawOn(null) measures it
     * without drawing it
     */
    drawOn(page: Page | null): XY;
}

/** A straight line, 0.5 points wide and black unless set */
export declare class Line {
    constructor(x1?: number, y1?: number, x2?: number, y2?: number);
    setStartPoint(x: number, y: number): this;
    setEndPoint(x: number, y: number): this;
    setColor(color: ColorValue): this;
    setWidth(width: number): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/** An image of the PDF, a PNG, a JPEG, a BMP or a WebP, read once however often it is drawn */
export declare class Image {
    constructor(pdf: PDF, bytes: Uint8Array | ArrayBuffer);
    setLocation(x: number, y: number): this;
    /** Scaled by a factor, or by one for its width and another for its height */
    scaleBy(widthFactor: number, heightFactor?: number): this;
    setSize(width: number, height: number): this;
    getWidth(): number;
    getHeight(): number;
    /** What it shows, for screen readers: it needs one, as PDF/UA does */
    setAltDescription(text: string): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/** A point of a Path; a control point of a curve with Point.CONTROL_POINT_C (two), _V or _Y (one) */
export declare class Point {
    static readonly CONTROL_POINT_C: "c";
    static readonly CONTROL_POINT_V: "v";
    static readonly CONTROL_POINT_Y: "y";
    x: number;
    y: number;
    controlPoint: "c" | "v" | "y" | null;
    constructor(x?: number, y?: number, controlPoint?: "c" | "v" | "y" | null);
    setLocation(x: number, y: number): this;
    getX(): number;
    getY(): number;
}

/** The ends of a stroked path's lines */
export declare const CapStyle: { readonly BUTT: "butt"; readonly ROUND: "round"; readonly PROJECTING_SQUARE: "square" };
export type CapStyleValue = "butt" | "round" | "square";
/** The corners of a stroked path */
export declare const JoinStyle: { readonly MITER: "miter"; readonly ROUND: "round"; readonly BEVEL: "bevel" };
export type JoinStyleValue = "miter" | "round" | "bevel";

/**
 * A path of straight lines and curves, as Java's Path: new Path().add(new Point(0, 0)).add(new Point(100, 0)),
 * its points offset by its location; stroked, or filled with setFillShape(true). Decoration, which a screen reader
 * skips
 */
export declare class Path {
    add(point: Point): this;
    /** The dashes and gaps of its line, and the phase, as "[3 2] 0"; "[] 0", solid, unless set */
    setStrokeDashPattern(pattern: string): this;
    /** 0.5 unless set */
    setStrokeWidth(width: number): this;
    /** Its color, stroked or filled: black unless set */
    setStrokeColor(color: ColorValue): this;
    /** Its last point joined to its first */
    setClosed(closed: boolean): this;
    /** Filled, not stroked */
    setFillShape(fillShape: boolean): this;
    setLineCapStyle(style: CapStyleValue): this;
    setLineJoinStyle(style: JoinStyleValue): this;
    /** Where its points' (0, 0) is drawn */
    setLocation(x: number, y: number): this;
    /** Its points scaled by the factor, each once, however many times it is in the path */
    scaleBy(factor: number): this;
    /** Drawn: the largest x and y of its points, [x, y] */
    drawOn(page: Page): XY;
}

/**
 * A barcode of bars, as Java's Barcode: new Barcode(Barcode.EAN_13, "0123456789012"). Barcode.UPC_A takes
 * 12 digits (or 11, the check digit added), EAN_13 13 (or 12), CODE_128 text of characters up to U+00FF
 */
export declare class Barcode {
    static readonly EAN_13: "ean13";
    static readonly UPC_A: "upca";
    static readonly CODE_128: "code128";
    constructor(type: "ean13" | "upca" | "code128", text: string);
    /** Its top left corner */
    setLocation(x: number, y: number): this;
    getLocation(): XY;
    /** The width of its narrowest bar, in points: 0.75 unless set */
    setModuleLength(moduleLength: number): this;
    /** The height of its bars, in modules: 50 unless set */
    setBarHeightFactor(barHeightFactor: number): this;
    /** The color of its bars and of its text: black unless set; a dark one, which scanners read */
    setModuleColor(color: ColorValue): this;
    /** The font of the text under its bars, sized to the module; none unless set */
    setFont(font: Font | null): this;
    /** What it holds, for screen readers: it needs one */
    setAltDescription(text: string): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/** QR code error correction, the share of it that may be lost and still read: L 7%, M 15%, Q 25%, H 30% */
export declare const ErrorCorrectionLevel: { readonly L: "L"; readonly M: "M"; readonly Q: "Q"; readonly H: "H" };
export type ErrorCorrectionLevelValue = "L" | "M" | "Q" | "H";

/** A QR code, as Java's: new QRCode("https://pdfjet.com", ErrorCorrectionLevel.M) */
export declare class QRCode {
    constructor(text: string, errorCorrectionLevel?: ErrorCorrectionLevelValue);
    /** Its top left corner */
    setLocation(x: number, y: number): this;
    /** The side of each of its squares, in points: 2 unless set */
    setModuleLength(moduleLength: number): this;
    /** The color of its squares: black unless set; a dark one, which scanners read */
    setModuleColor(color: ColorValue): this;
    /** What it holds, for screen readers: it needs one */
    setAltDescription(text: string): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/**
 * An SVG, as Java's SVGImage: new SVGImage(pdf, svg), the SVG's text or its bytes, read once and drawn as often
 * as wanted. Its text, if it has any, in Plex Sans and its bold unless setFont and setBoldFont set others
 */
export declare class SVGImage {
    constructor(pdf: PDF, svg: string | Uint8Array | ArrayBuffer);
    /** Its top left corner */
    setLocation(x: number, y: number): this;
    /** Scaled by the factor, from its size as read */
    scaleBy(factor: number): this;
    getWidth(): number;
    getHeight(): number;
    /** What it shows, for screen readers: it needs one, as PDF/UA does */
    setAltDescription(text: string): this;
    /** The language whose choices of its switch elements are drawn: the PDF's unless set */
    setLanguage(language: string): this;
    /** The font of its text */
    setFont(font: Font): this;
    /** The font of its text of a weight of 600 or more */
    setBoldFont(font: Font): this;
    /** Drawn: its bottom right corner, [x, y] */
    drawOn(page: Page): XY;
}

/** The sides of a Cell's border */
export declare const Border: {
    readonly TOP: "top"; readonly BOTTOM: "bottom"; readonly LEFT: "left"; readonly RIGHT: "right"; readonly ALL: "all";
};
export type BorderValue = "top" | "bottom" | "left" | "right" | "all";

/** A cell of a Table, as Java's: new Cell(font, text), its text wrapped to its column, broken at its line feeds */
export declare class Cell {
    constructor(font: Font, text?: string);
    setFont(font: Font): this;
    /** The font of the characters its font does not have */
    setFallbackFont(font: Font): this;
    setText(text: string): this;
    getText(): string;
    /** The size of its text: its font's unless set */
    setFontSize(size: number): this;
    /** All four sides' padding: 2 unless set */
    setPadding(padding: number): this;
    setTopPadding(padding: number): this;
    setBottomPadding(padding: number): this;
    setLeftPadding(padding: number): this;
    setRightPadding(padding: number): this;
    setTextColor(color: ColorValue): this;
    setBackgroundColor(color: ColorValue): this;
    /** A side of its border, Border.TOP and so on, shown or not */
    setBorder(border: BorderValue, visible: boolean): this;
    /** All of its border shown or not */
    setBorders(borders: boolean): this;
    setTextAlignment(alignment: AlignmentValue): this;
    /** The width of its border's lines, in points: 0, the thinnest a viewer draws, unless set */
    setBorderWidth(width: number): this;
    /** The color of its border: black unless set, or the table's setCellBorderColor */
    setBorderColor(color: ColorValue): this;
}

/**
 * A table of cells, as Java's Table: setTableData(rows), its first row the header, drawn again at the top of each
 * page it takes. The setters of its columns act in the order they are called, after setTableData, as Java's
 */
export declare class Table {
    /** Its rows, each an array of Cells, the first the header */
    setTableData(rows: readonly (readonly Cell[])[]): this;
    /** The last rows, its totals, drawn after the others as its footer */
    setNumberOfFooterRows(count: number): this;
    /** Its top left corner, its top on the pages after the first too */
    setLocation(x: number, y: number): this;
    /** The top of its rows on the page it starts on, where it is not its location's */
    setFirstPageTopMargin(margin: number): this;
    setBottomMargin(margin: number): this;
    /** Each column as wide as its widest text */
    autoAdjustColumnWidths(): this;
    /** Its columns made narrower, in proportion, to fit the width, if they are wider */
    fitToWidth(width: number): this;
    /** Its columns made the width, in proportion */
    setWidth(width: number): this;
    setColumnWidth(column: number, width: number): this;
    setColumnWidthsInPercent(...percents: number[]): this;
    /** The columns of numbers aligned to the right */
    rightAlignNumbers(): this;
    /** A column's alignment, the first column 0 */
    setTextAlignmentInColumn(column: number, alignment: AlignmentValue): this;
    /** The borders of all of its cells shown or not */
    setCellBorders(borders: boolean): this;
    setCellBorderColor(color: ColorValue): this;
    /** Its header row in the font and the colors */
    setHeaderRowStyle(font: Font, textColor: ColorValue, backgroundColor: ColorValue): this;
    /**
     * The footer of each of its pages, centered at its bottom, "{page}" and "{pages}" their number and count, as a
     * BigTable's: in the font given, or the font of its header's first cell; none unless set; null or "" for none
     */
    setFooter(text: string | null, font?: Font | null): this;
    /** The size of the footer's text, the size of its font unless set */
    setFooterFontSize(size: number): this;
    /** The distance from the bottom of the page to the footer's baseline, the font's ascent unless set */
    setFooterOffset(offset: number): this;
    /**
     * Drawn from the page, the last one added, onto as many new pages of the size (the page's unless given) as it
     * takes: its right and its bottom, [x, y], on the last of getPages()
     */
    drawOn(page: Page, pageSize?: PageSize | null): XY;
    /** The pages it was drawn on, the first the page drawOn was given */
    getPages(): Page[];
}

/**
 * A table of any number of rows, drawn a row at a time on as many pages as it takes, its header at the top of
 * each. Fields too long for their columns wrap. As Java's BigTable:
 * new BigTable(pdf, headerFont, rowsFont, Letter.PORTRAIT).setTableData(header, rows).complete()
 */
export declare class BigTable {
    constructor(pdf: PDF, headerFont: Font, rowsFont: Font, pageSize?: PageSize);
    /** The header, and the rows, each an array of strings */
    setTableData(header: readonly string[], rows: readonly (readonly string[])[]): this;
    setLocation(x: number, y: number): this;
    setColumnWidths(...widths: number[]): this;
    setColumnWidthsInPercent(...percents: number[]): this;
    /** A column's alignment, its header's and its fields', the first column 0: unless set, the right if most of its values are numbers */
    setTextAlignment(column: number, alignment: AlignmentValue): this;
    /** The columns of numbers aligned to the right, as they are unless setTextAlignment sets them */
    rightAlignNumbers(): this;
    /** The fonts of the characters the header's font and the rows' do not have */
    setFallbackFonts(header: Font | null, rows: Font | null): this;
    setPadding(padding: number): this;
    setVerticalPadding(padding: number): this;
    /** The backdrop of the header */
    setHeaderColor(color: ColorValue): this;
    /** The color of every other row, the header the first on each page: 0xf0f0f0 unless set; null for none */
    setShadingColor(color: ColorValue | null): this;
    /** Whether a field too long for its column wraps, as unless set, or is cut short, ending in " ..." */
    setWrapText(on: boolean): this;
    /** The color of the lines: 0xb0b0b0 unless set; null for none */
    setBorderColor(color: ColorValue | null): this;
    setBorderWidth(width: number): this;
    setVerticalLines(on: boolean): this;
    setTopLine(on: boolean): this;
    setBottomMargin(margin: number): this;
    /** The page the table starts on, at y, such as one with a title above it; the rest are new */
    setFirstPage(page: Page, y: number): this;
    /** Promises that every field fits its column on one line: none is measured for wrapping */
    setFieldsFit(): this;
    /**
     * The footer of each page, centered at its bottom, "{page}" and "{pages}" its number and their count:
     * "Page {page} of {pages}" in the header's font unless set; null or "" for none
     */
    setFooter(text: string | null, font?: Font | null): this;
    /** The size of the footer's text, the size of its font unless set */
    setFooterFontSize(size: number): this;
    /** The distance from the bottom of the page to the footer's baseline, the font's ascent unless set */
    setFooterOffset(offset: number): this;
    /** Drawn, on as many pages as it takes */
    complete(): void;
    /** The pages the table drew on, in order, setFirstPage's first: to draw a footer on each, say */
    getPages(): Page[];
    /** Where the last row ends, on the last page */
    getEndY(): number;
}
