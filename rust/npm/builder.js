// builder.js: a document built a step at a time, for those who think in steps
// (PDFjet's customers from Java and .NET). It builds the same Document the
// engine takes as an object, so the two styles mix (add), and nothing below
// it changes. The images, fonts and files are given as bytes where they are
// used; the builder gives them their ids. Each entry point (index.js,
// workers.js, pro.js) makes its pdf() of the builder's document.

/** A run of text with a look of its own: bold, italic, a font, a size, a color, a link. */
export function run(text, look) {
    return typeof text === "string" ? { text, ...look } : { ...text, ...look };
}

export const bold = (text) => run(text, { bold: true });
export const italic = (text) => run(text, { italic: true });
export const link = (text, url) => run(text, { link: url });
export const color = (text, value) => run(text, { color: value });

const isRun = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

// A string as it is; a run, or an array of strings and runs, as the runs of
// the text.
function textOf(text) {
    if (isRun(text)) return [text];
    if (!Array.isArray(text)) return text;
    return text.map((part) => (typeof part === "string" ? { text: part } : part));
}

// A list's items: an array that holds a run is the runs of one item, any
// other array the sub-list of the item before it.
function itemsOf(items) {
    return items.map((item) => {
        if (!Array.isArray(item)) return item;
        return item.some(isRun) ? textOf(item) : itemsOf(item);
    });
}

// A cell: a number written as it is; money is formatted by the program,
// which knows the currency.
const cellOf = (cell) => (typeof cell === "number" ? String(cell) : textOf(cell));

// What a page's header and footer, a column and the document all add to.
class Content {
    constructor(builder, elements) {
        this.builder = builder;
        this.elements = elements;
    }

    add(element) {
        this.elements.push(element);
        return this;
    }

    heading(text, level = 1, look) {
        return this.add({ heading: textOf(text), level, ...look });
    }

    paragraph(text, options) {
        return this.add({ paragraph: textOf(text), ...options });
    }

    list(items, options) {
        return this.add({ list: itemsOf(items), ...options });
    }

    image(bytes, options) {
        return this.add({ image: this.builder.imageId(bytes), ...options });
    }

    barcode(value, type, options) {
        return this.add({ barcode: value, type, ...options });
    }

    barChart(title, options = {}) {
        const chart = { barChart: title, bars: [], ...options };
        this.add(chart);
        return new BarChartBuilder(chart);
    }

    lineChart(title, options = {}) {
        const chart = { lineChart: title, lines: [], ...options };
        this.add(chart);
        return new LineChartBuilder(chart);
    }

    donutChart(title, options = {}) {
        const chart = { donutChart: title, slices: [], ...options };
        this.add(chart);
        return new DonutChartBuilder(chart);
    }

    markdown(text) {
        return this.add({ markdown: text });
    }

    table(header, options = {}) {
        const { widths, align, background, ...rest } = options;
        const table = { header: header.map(cellOf), rows: [] };
        if (widths || align || background) {
            table.columns = header.map((_, i) => {
                const column = {};
                if (widths) column.width = widths[i];
                if (align?.[i]) column.align = align[i];
                if (background?.[i]) column.background = background[i];
                return column;
            });
        }
        Object.assign(table, rest);
        this.add({ table });
        return new TableBuilder(table);
    }

    columns(widths) {
        const columns = [];
        this.add({ columns });
        return new ColumnsBuilder(this.builder, columns, widths);
    }
}

export class TableBuilder {
    constructor(table) {
        this.table = table;
    }

    row(...cells) {
        this.table.rows.push(cells.map(cellOf));
        return this;
    }

    footer(...cells) {
        (this.table.footer ??= []).push(cells.map(cellOf));
        return this;
    }
}

export class BarChartBuilder {
    constructor(chart) {
        this.chart = chart;
    }

    bar(name, value) {
        this.chart.bars.push({ name, value });
        return this;
    }
}

export class LineChartBuilder {
    constructor(chart) {
        this.chart = chart;
    }

    line(name, values) {
        this.chart.lines.push({ name, values: [...values] });
        return this;
    }
}

export class DonutChartBuilder {
    constructor(chart) {
        this.chart = chart;
    }

    slice(name, value, color) {
        this.chart.slices.push(color === undefined ? { name, value } : { name, value, color });
        return this;
    }
}

export class ColumnsBuilder {
    constructor(builder, columns, widths) {
        this.builder = builder;
        this.columns = columns;
        this.widths = widths;
    }

    column() {
        const column = { content: [] };
        if (this.widths) column.width = this.widths[this.columns.length];
        this.columns.push(column);
        return new Content(this.builder, column.content);
    }
}

export class BaseBuilder extends Content {
    #document;
    #images = new Map();
    #fonts = {};
    #files = {};
    #header = null;
    #footer = null;

    constructor({ title, language, ...rest }) {
        const document = { title, language, ...rest, content: [] };
        super(null, document.content);
        this.builder = this;
        this.#document = document;
    }

    // The id of an image, the same for the same bytes, so that a logo in the
    // header is one image
    imageId(bytes) {
        let id = this.#images.get(bytes);
        if (id === undefined) {
            id = `image-${this.#images.size + 1}`;
            this.#images.set(bytes, id);
        }
        return id;
    }

    get header() {
        return (this.#header ??= new Content(this, (this.#document.header = [])));
    }

    get footer() {
        return (this.#footer ??= new Content(this, (this.#document.footer = [])));
    }

    pageBreak(page) {
        return this.add(page ? { pageBreak: true, page } : { pageBreak: true });
    }

    font(id, bytes) {
        this.#fonts[id] = bytes;
        return this;
    }

    attach(bytes, name, options) {
        const id = `file-${Object.keys(this.#files).length + 1}`;
        this.#files[id] = bytes;
        (this.#document.attachments ??= []).push({ file: id, name, ...options });
        return this;
    }

    /** The document and the options of pdf(document, options), with the options given. */
    build(options) {
        const built = { ...options };
        if (this.#images.size > 0) {
            built.images = { ...options?.images };
            for (const [bytes, id] of this.#images) built.images[id] = bytes;
        }
        if (Object.keys(this.#fonts).length > 0) built.fonts = { ...options?.fonts, ...this.#fonts };
        if (Object.keys(this.#files).length > 0) built.files = { ...options?.files, ...this.#files };
        return { document: this.#document, options: built };
    }

    toJSON() {
        return this.#document;
    }
}
