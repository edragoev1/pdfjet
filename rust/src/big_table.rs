//! PDFjet's BigTable, of a table request: its checks always in the same
//! order and its pages drawn a row at a time.

use crate::draw::{FontLoader, page_size};
use crate::draw_text::{CELL_BORDER_COLOR, CELL_PADDING_SIDE, CELL_PADDING_VERTICAL};
use crate::font::{Font, FontId, f, string_width_fb};
use crate::otf::is_mark;
use crate::page::{PageRef, Rgb, TRANSPARENT, color_to_rgb};
use crate::pdf::{ElemId, PageId, Pdf, PdfOptions};
use crate::strings::{quote, trim_space};
use crate::table::is_number;
use crate::text_block::Alignment;
use crate::text_line::TextLine;
use serde_json::Value;

const MARGIN: f64 = 40.0;
const CELL_SIZE: f64 = 9.0;
const FONT: &str = "IBMPlexSans-Regular";
const BOLD_FONT: &str = "IBMPlexSans-SemiBold";
const HEADER_BACKDROP: i64 = 0xe6e6e6;
pub const MAX_TABLE_BYTES: usize = 1 << 20;
const MAX_COLUMNS: usize = 20;
const MAX_FIELDS: usize = 25_000;
const MAX_FIELD: usize = 1000;
const MAX_HEADER: usize = 500;
const MAX_MARKS: usize = 30;
const NOT_A_TABLE: &str = "the table is not a header and rows of text";

fn list(v: Option<&Value>) -> Option<&[Value]> {
    match v {
        None | Some(Value::Null) => Some(&[]),
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

fn text(v: Option<&Value>) -> Option<&str> {
    match v {
        None | Some(Value::Null) => Some(""),
        Some(Value::String(s)) => Some(s),
        _ => None,
    }
}

fn too_many_marks(s: &str) -> bool {
    let mut marks = 0;
    for c in s.chars() {
        marks = if is_mark(c as u32) { marks + 1 } else { 0 };
        if marks > MAX_MARKS {
            return true;
        }
    }
    false
}

fn fields_of(row: &Value) -> Option<Vec<&str>> {
    list(Some(row))?.iter().map(|v| text(Some(v))).collect()
}

struct TableRequest<'a> {
    header: Vec<&'a str>,
    rows: Vec<Vec<&'a str>>,
    widths: Vec<f64>,
    size: (f64, f64),
}

fn read_table(table: &Value) -> Result<TableRequest<'_>, String> {
    let Value::Object(m) = table else { return Err(NOT_A_TABLE.into()) };
    let (header_list, row_list, width_list, size) =
        (list(m.get("header")), list(m.get("rows")), list(m.get("widths")), text(m.get("size")));
    let (Some(header_list), Some(row_list), Some(width_list), Some(size)) = (header_list, row_list, width_list, size)
    else {
        return Err(NOT_A_TABLE.into());
    };
    let header: Vec<&str> = header_list.iter().map(|h| text(Some(h))).collect::<Option<_>>().ok_or(NOT_A_TABLE)?;
    let widths: Vec<f64> = width_list.iter().map(|w| w.as_f64()).collect::<Option<_>>().ok_or(NOT_A_TABLE)?;
    let mut rows = Vec::new();
    let mut wrong_row = None;
    for r in row_list {
        let fields = fields_of(r).ok_or(NOT_A_TABLE)?;
        if wrong_row.is_none() {
            wrong_row = row_refusal(&fields, rows.len() + 1, header.len());
        }
        rows.push(fields);
    }
    if header.is_empty() || header.len() > MAX_COLUMNS {
        return Err(format!("a table has 1 to {MAX_COLUMNS} columns"));
    }
    for (i, h) in header.iter().enumerate() {
        if h.chars().count() > MAX_HEADER {
            return Err(format!("the header of column {} is longer than {MAX_HEADER} characters", i + 1));
        }
        if too_many_marks(h) {
            return Err(format!("a letter has more than {MAX_MARKS} marks, as no language puts on one"));
        }
    }
    if !widths.is_empty() {
        if widths.len() != header.len() {
            return Err(format!("the widths are not one for each of the {} columns", header.len()));
        }
        let mut sum = 0.0;
        for (i, &w) in widths.iter().enumerate() {
            if w.is_nan() || w <= 0.0 {
                return Err(format!("column {} is not wider than 0", i + 1));
            }
            sum += w;
        }
        if sum > 100.001 {
            return Err("the widths add up to more than 100 percent".into());
        }
    }
    if rows.len() * header.len() > MAX_FIELDS {
        return Err("the table has more than 25,000 fields".into());
    }
    if let Some(w) = wrong_row {
        return Err(w);
    }
    let size = page_size(size).ok_or_else(|| format!("there is no page size {}", quote(size)))?;
    Ok(TableRequest { header, rows, widths, size })
}

fn row_refusal(fields: &[&str], n: usize, columns: usize) -> Option<String> {
    if fields.len() != columns {
        return Some(format!("row {n} does not have a field for each of the {columns} columns"));
    }
    for (j, field) in fields.iter().enumerate() {
        if field.chars().count() > MAX_FIELD {
            return Some(format!("field {} of row {n} is longer than {MAX_FIELD} characters", j + 1));
        }
        if too_many_marks(field) {
            return Some(format!("a letter has more than {MAX_MARKS} marks, as no language puts on one"));
        }
    }
    None
}

/// The PDF of a table request
pub fn write_table_request(
    data: &[u8],
    request: &Value,
    table: &Value,
    fonts: FontLoader,
    options: PdfOptions,
) -> Result<crate::pdf::Pieces, String> {
    if data.len() > MAX_TABLE_BYTES {
        return Err("the table request is larger than 1 MB".into());
    }
    let t = read_table(table)?;
    let title = request.get("title").and_then(Value::as_str).unwrap_or("");
    let language = request.get("language").and_then(Value::as_str).unwrap_or("");
    if !language.is_empty() && !crate::strings::is_language_tag(language) {
        return Err(format!("language: {} is not a language tag, such as \"en-US\"", quote(language)));
    }
    let mut pdf = Pdf::new(options);
    let title = trim_space(title);
    pdf.set_title(if title.is_empty() { "Table" } else { title });
    pdf.set_language(if language.is_empty() { "en" } else { language });
    let header = pdf.add_font(fonts(BOLD_FONT)?)?;
    pdf.fonts[header].set_kern_pairs(pdf.kerning);
    let body = pdf.add_font(fonts(FONT)?)?;
    pdf.fonts[body].set_kern_pairs(pdf.kerning);
    pdf.fonts[header].size = CELL_SIZE;
    pdf.fonts[body].size = CELL_SIZE;
    let page = pdf.new_page(t.size.0, t.size.1)?;
    let n = t.header.len();
    let percents: Vec<f64> =
        (0..n).map(|i| if i < t.widths.len() { t.widths[i] } else { f(100.0 / n as f64) }).collect();
    let mut b = BigTable::new(header, body, t.size);
    b.header_fields = t.header.iter().map(|s| s.to_string()).collect();
    b.as_in_json(false)
        .set_column_widths_in_percent(&percents)
        .set_padding(CELL_PADDING_SIDE)
        .set_vertical_padding(CELL_PADDING_VERTICAL)
        .set_header_color(HEADER_BACKDROP)
        .set_border_color(CELL_BORDER_COLOR)
        .set_location(MARGIN, MARGIN)
        .set_bottom_margin(MARGIN)
        .set_first_page(page, MARGIN);
    b.complete_rows(&mut pdf, &t.rows)?;
    pdf.complete()
}

/// Where a BigTable draws: the PDF itself, its pages added at once and
/// written as the next begins; or the pages of a document of PDFjet's JSON
/// (flow.rs), kept until the document is done
pub trait TablePages {
    fn fonts(&self) -> &[Font];
    fn page(&mut self, id: PageId) -> PageRef<'_>;
    fn new_page(&mut self, width: f64, height: f64) -> Result<PageId, String>;
    fn height(&self, id: PageId) -> f64;
}

impl TablePages for Pdf {
    fn fonts(&self) -> &[Font] {
        &self.fonts
    }
    fn page(&mut self, id: PageId) -> PageRef<'_> {
        Pdf::page(self, id)
    }
    fn new_page(&mut self, width: f64, height: f64) -> Result<PageId, String> {
        Pdf::new_page(self, width, height)
    }
    fn height(&self, id: PageId) -> f64 {
        self.pages[id].height
    }
}

// The width of the lines, 0.5 points, PDFjet's default of every line since
// 9.1.9, as the fields' boxes and the tables of a form (11 November 2026)
const BORDER_WIDTH: f64 = 0.5;

// bigTableEllipsis: the mark that ends a field cut at the lines a page holds
const ELLIPSIS: [u32; 4] = [0x20, 0x2e, 0x2e, 0x2e];
// The attributes of a header cell, which heads the column it is in
const TH_ATTRIBUTES: &str = "<</O /Table /Scope /Column>>";

/// What is drawn on each page as it is made, such as its footer: the page,
/// its number (from 1) and the count of the pages
pub type OnPage<'a> = Box<dyn FnMut(&mut PageRef, usize, usize) + 'a>;

/// More columns than any table has: an alignment set for one is refused
const MAX_ALIGNED_COLUMN: usize = 1 << 16;

/// PDFjet's BigTable: a header and rows drawn a row at a time on as many
/// pages as they take, each page added to the PDF as it is made, the header
/// at the top of each. Each setter returns the table for the next;
/// `complete` draws it.
pub struct BigTable<'a> {
    x: f64,
    y: f64,
    y_text: f64,
    top: f64,
    // The y of the line above each row of the page being drawn, stroked with
    // the vertical lines when the page is done
    row_lines: Vec<f64>,
    first_page: Option<PageId>,
    first_page_y: f64,
    pages: Vec<PageId>,
    page: PageId,
    header_fields: Vec<String>,
    rows: Vec<Vec<String>>,
    // The first of them, which new_page measures to start the table
    first_row: Option<Vec<String>>,
    percents: Vec<f64>,
    vert_lines: Vec<f64>,
    text_widths: Vec<f64>,
    header_lines: Vec<Vec<Vec<u32>>>,
    header_count: usize,
    bottom_margin: f64,
    padding: f64,
    vertical_padding: f64,
    header_color: Option<Rgb>,
    border_color: Option<Rgb>, // None for no lines
    start_new_page: bool,
    page_number: usize,
    first_row_on_page: bool,
    struct_element: Option<ElemId>,
    fallback1: Option<FontId>,
    fallback2: Option<FontId>,
    // The columns' widths in points, in place of the percentages
    column_widths: Option<Vec<f64>>,
    // The color of the header, unless it has one of its own, and of every
    // other row after it, on each page, or none
    shading_color: Option<Rgb>,
    // The alignment of each column that set_text_alignment set, of its
    // header and its rows, in place of number_columns'
    alignment: Vec<Option<Alignment>>,
    // Whether most of the values of each column are numbers: the column, its
    // header too, is aligned to the right
    number_columns: Vec<bool>,
    // The table of a document of PDFjet's JSON (as_in_json)
    json: bool,
    json_numbers_right: bool,
    // false: no vertical lines, the lines between the rows alone
    vertical_lines: bool,
    // false: no line above the header
    top_line: bool,
    border_width: f64,
    // The first misuse of a setter, which complete returns
    misuse: Option<String>,
    // The fields of the rows fit their columns on one line: not wrapped
    fields_fit: bool,
    // false: a field too wide for its column is cut short, not wrapped
    wrap_text: bool,
    // Each field is drawn on one line: they all fit, or are cut to fit
    one_line: bool,
    // The columns narrower than their widest fields, whose fields are cut
    cut_columns: Vec<bool>,
    // The header's fields that were cut, whole
    header_whole: Option<Vec<String>>,
    // Whether the next row is shaded
    shade_row: bool,
    on_page: Option<OnPage<'a>>,
    // The footer's text, its font (None for the header's), its size (None
    // for its font's) and its offset (None for the font's ascent)
    footer: Option<String>,
    footer_font: Option<FontId>,
    footer_size: Option<f64>,
    footer_offset: Option<f64>,
    page_count: usize,
    // The lines and the footer of the page are drawn
    page_finished: bool,
    f1: FontId,
    f2: FontId,
    page_size: (f64, f64),
    /// The lines of the fields of the row being drawn, kept for the next
    /// row: a row of fields that fit made them anew (a vector of each
    /// field's one line in a vector, for each field)
    field_lines: Vec<Vec<Vec<u32>>>,
}

/// bigTableMeasure: text measured in a font, and the characters it does not
/// have in its fallback font, if it has one
#[derive(Clone, Copy)]
struct Measure {
    font: FontId,
    fallback: Option<FontId>,
}

impl<'a> BigTable<'a> {
    /// NewBigTable: the header's font and the rows' font, at their sizes, and
    /// the size of the pages it adds
    pub fn new(f1: FontId, f2: FontId, page_size: (f64, f64)) -> BigTable<'a> {
        BigTable {
            x: 0.0,
            y: 0.0,
            y_text: 0.0,
            top: 0.0,
            row_lines: Vec::new(),
            first_page: None,
            first_page_y: 0.0,
            pages: Vec::new(),
            page: 0,
            header_fields: Vec::new(),
            rows: Vec::new(),
            first_row: None,
            percents: Vec::new(),
            vert_lines: Vec::new(),
            text_widths: Vec::new(),
            header_lines: Vec::new(),
            header_count: 1,
            bottom_margin: 20.0,
            padding: 2.0,
            vertical_padding: 0.0,
            header_color: None,
            border_color: Some(color_to_rgb(0xb0b0b0)),
            start_new_page: true,
            page_number: 0,
            first_row_on_page: false,
            struct_element: None,
            fallback1: None,
            fallback2: None,
            column_widths: None,
            shading_color: Some(color_to_rgb(0xf0f0f0)),
            alignment: Vec::new(),
            number_columns: Vec::new(),
            json: false,
            json_numbers_right: false,
            vertical_lines: true,
            top_line: true,
            border_width: BORDER_WIDTH,
            misuse: None,
            fields_fit: false,
            wrap_text: true,
            one_line: false,
            cut_columns: Vec::new(),
            header_whole: None,
            shade_row: true,
            on_page: None,
            footer: Some("Page {page} of {pages}".into()),
            footer_font: None,
            footer_size: None,
            footer_offset: None,
            page_count: 0,
            page_finished: true,
            f1,
            f2,
            page_size,
            field_lines: Vec::new(),
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) -> &mut Self {
        self.x = f(x);
        self.y = f(y);
        self
    }

    /// SetFallbackFonts: the fonts of the characters the header's font and
    /// the rows' font do not have, or None
    pub fn set_fallback_fonts(&mut self, header: Option<FontId>, rows: Option<FontId>) -> &mut Self {
        self.fallback1 = header;
        self.fallback2 = rows;
        self
    }

    /// SetTableRows: the header, a field for each column, and the rows, as
    /// `complete` draws them; a row short of a field is skipped
    pub fn set_table_rows(&mut self, header: Vec<String>, rows: Vec<Vec<String>>) -> &mut Self {
        self.header_fields = header;
        self.rows = rows;
        self
    }

    /// SetColumnWidthsInPercent: the share of each column of the width of the
    /// page between the margins of set_location
    pub fn set_column_widths_in_percent(&mut self, percents: &[f64]) -> &mut Self {
        self.percents = percents.iter().map(|&p| f(p)).collect();
        self
    }

    pub fn set_padding(&mut self, padding: f64) -> &mut Self {
        self.padding = f(padding);
        self
    }

    pub fn set_vertical_padding(&mut self, vertical_padding: f64) -> &mut Self {
        self.vertical_padding = f(vertical_padding);
        self
    }

    pub fn set_header_color(&mut self, c: i64) -> &mut Self {
        self.header_color = Some(color_to_rgb(c));
        self
    }

    /// SetBorderColor: the color of the lines, 0xb0b0b0 unless set;
    /// TRANSPARENT leaves them out
    pub fn set_border_color(&mut self, c: i64) -> &mut Self {
        self.border_color = (c != TRANSPARENT).then(|| color_to_rgb(c));
        self
    }

    /// SetColumnWidths: the width of each column in points, its padding in
    /// it, in place of the percentages
    pub fn set_column_widths(&mut self, widths: &[f64]) -> &mut Self {
        self.column_widths = Some(widths.iter().map(|&w| f(w)).collect());
        self
    }

    /// SetShadingColor: the color of every other row, starting with the
    /// header on each page, 0xf0f0f0 unless set; TRANSPARENT turns the
    /// shading off
    pub fn set_shading_color(&mut self, c: i64) -> &mut Self {
        self.shading_color = (c != TRANSPARENT).then(|| color_to_rgb(c));
        self
    }

    /// The fields of the rows are cut to fit their columns on one line, as
    /// CSV to PDF cuts them, so that each is drawn as it is, not wrapped
    pub fn set_fields_fit(&mut self) -> &mut Self {
        self.fields_fit = true;
        self
    }

    /// SetWrapText: whether a field too wide for its column wraps onto more
    /// lines, the row as tall as its tallest field, as it does unless this is
    /// set to false: then it is cut short, ending in " ...", its cell keeping
    /// the whole of its text, and a table wider than its page has the last of
    /// its columns cut back to fit it
    pub fn set_wrap_text(&mut self, wrap: bool) -> &mut Self {
        self.wrap_text = wrap;
        self
    }

    /// The columns of numbers aligned to the right, as they are unless
    /// set_text_alignment sets them: kept for the programs that call it,
    /// from before 9.3.5, when the numbers were on the left without it
    pub fn right_align_numbers(&mut self) -> &mut Self {
        self
    }

    /// The table of a document of PDFjet's JSON, whose look is its own: no
    /// shading and no footer but those the document asks for, the shading
    /// going on from one page to the next, and each number aligned to the
    /// right by itself when `numbers_right` is set
    pub(crate) fn as_in_json(&mut self, numbers_right: bool) -> &mut Self {
        self.json_numbers_right = numbers_right;
        self.json = true;
        self.shading_color = None;
        self.footer = None;
        self
    }

    /// SetTextAlignment: the alignment of the column, of its header and its
    /// rows, Left, Center or Right. Unless set, a column most of whose
    /// values are numbers is aligned to the right, and any other to the left;
    /// empty fields do not count. A column that the table does not have is refused by
    /// `complete`.
    pub fn set_text_alignment(&mut self, column: usize, alignment: Alignment) -> &mut Self {
        // A column past any table's, refused by complete without the room
        // for it made (13 December 2026: a column of 2^32 - 1 wrapped to an
        // empty vector on wasm32, and panicked)
        if column >= MAX_ALIGNED_COLUMN {
            self.misuse.get_or_insert(format!("The table has no column {column}."));
            return self;
        }
        if self.alignment.len() <= column {
            self.alignment.resize(column + 1, None);
        }
        self.alignment[column] = Some(alignment);
        self
    }

    /// SetVerticalLines: whether the lines between the columns and at the
    /// sides of the table are drawn. They are unless set; without them the
    /// table has only the lines between its rows, a lighter look for a long
    /// table.
    pub fn set_vertical_lines(&mut self, vertical_lines: bool) -> &mut Self {
        self.vertical_lines = vertical_lines;
        self
    }

    /// SetTopLine: whether the line above the header is drawn, on every
    /// page. It is unless set; without it and the vertical lines, the table
    /// has lines under its rows alone.
    pub fn set_top_line(&mut self, top_line: bool) -> &mut Self {
        self.top_line = top_line;
        self
    }

    /// SetBorderWidth: the width of the table's lines, 0.5 points unless
    /// set; 0 is the thinnest line of the device. A negative width, an
    /// infinite one, or one that is not a number, is refused by `complete`.
    pub fn set_border_width(&mut self, width: f64) -> &mut Self {
        if width.is_nan() || width < 0.0 || !f(width).is_finite() {
            self.misuse.get_or_insert(format!("The border width {width} is not a number of 0 or more."));
        } else {
            self.border_width = f(width);
        }
        self
    }

    /// What is drawn on each page when it is made, such as its footer: the
    /// page, its number and the count of the pages, called before the
    /// table's header is drawn on it. The rows
    /// are counted before the first is drawn, as they will be drawn, wrapped
    /// rows and all; `complete` fails if it drew another count. It takes the
    /// place of the footer: call set_footer after it for both.
    pub fn set_on_page(&mut self, on_page: impl FnMut(&mut PageRef, usize, usize) + 'a) -> &mut Self {
        self.on_page = Some(Box::new(on_page));
        self.footer = None;
        self
    }

    /// SetFooter: the footer of each page, centered at its bottom, "{page}"
    /// the number of the page and "{pages}" their count, in the font, None
    /// for the header's; "Page {page} of {pages}" unless set, and none for
    /// an empty text
    pub fn set_footer(&mut self, text: &str, font: Option<FontId>) -> &mut Self {
        self.footer = (!text.is_empty()).then(|| text.to_string());
        self.footer_font = font;
        self
    }

    /// SetFooterFontSize: the size of the footer's text, the size of its
    /// font unless set
    pub fn set_footer_font_size(&mut self, size: f64) -> &mut Self {
        if size > 0.0 && f(size).is_finite() {
            self.footer_size = Some(f(size));
        } else {
            self.misuse.get_or_insert("The size of the footer must be a number more than 0.".into());
        }
        self
    }

    /// SetFooterOffset: the distance from the bottom of the page to the
    /// footer's baseline, the ascent of its font unless set
    pub fn set_footer_offset(&mut self, offset: f64) -> &mut Self {
        if offset >= 0.0 && f(offset).is_finite() {
            self.footer_offset = Some(f(offset));
        } else {
            self.misuse.get_or_insert("The offset of the footer must be a number, 0 or more.".into());
        }
        self
    }

    pub fn set_bottom_margin(&mut self, bottom_margin: f64) -> &mut Self {
        self.bottom_margin = f(bottom_margin);
        self
    }

    /// SetFirstPage: the page of the PDF the table starts on, at y, which
    /// Pdf::new_page added; the next pages are new
    pub fn set_first_page(&mut self, page: PageId, y: f64) -> &mut Self {
        self.first_page = Some(page);
        self.first_page_y = f(y);
        self
    }

    /// GetPages: the pages, already added to the PDF
    /// The y under the last row drawn, on the last page
    pub fn end_y(&self, fonts: &[Font]) -> f64 {
        f(f(self.y_text - self.ascent(fonts, self.f2)) - self.vertical_padding)
    }

    pub fn get_pages(&self) -> &[PageId] {
        &self.pages
    }

    fn ascent(&self, fonts: &[Font], font: FontId) -> f64 {
        fonts[font].get_ascent(fonts[font].size)
    }
    fn descent(&self, fonts: &[Font], font: FontId) -> f64 {
        fonts[font].get_descent(fonts[font].size)
    }

    /// Complete: the rows of set_table_rows, then the vertical lines of the
    /// last page
    pub fn complete<P: TablePages>(&mut self, pdf: &mut P) -> Result<(), String> {
        let rows = std::mem::take(&mut self.rows);
        let result = self.complete_rows(pdf, &rows);
        self.rows = rows;
        result
    }

    /// Complete, of rows the table borrows in place of set_table_rows' rows
    /// (the header still set_table_rows')
    pub fn complete_rows<P: TablePages, R: AsRef<[S]>, S: AsRef<str>>(
        &mut self,
        pdf: &mut P,
        rows: &[R],
    ) -> Result<(), String> {
        if let Some(misuse) = &self.misuse {
            return Err(misuse.clone());
        }
        let columns = self.header_fields.len();
        if let Some(column) = (columns..self.alignment.len()).find(|&c| self.alignment[c].is_some()) {
            return Err(format!("The table has no column {column}: it has {columns}."));
        }
        // A width for each column, no more and no fewer (13 December 2026:
        // more widths than fields drew lines past the fields, and panicked)
        let given = match &self.column_widths {
            Some(widths) => widths.len(),
            None => self.percents.len(),
        };
        if given != 0 && given != columns {
            return Err(format!("The table has {columns} columns and {given} widths: give one for each column."));
        }
        if !self.json {
            self.number_columns = columns_of_numbers(rows, columns);
        }
        // setVertLines, as the last of the setters that call it leaves them
        self.set_wrap_widths(pdf.fonts(), rows);
        let counted = self.on_page.is_some() || self.footer.is_some();
        if counted {
            // The first row, which decides whether the table starts on the
            // page set_first_page set, as the drawing below decides it
            let first = rows.iter().map(AsRef::as_ref).find(|f| f.len() >= self.header_fields.len());
            self.first_row = first.map(|f| f.iter().map(|s| s.as_ref().to_string()).collect());
            self.page_count = self.count_pages(pdf, rows);
        }
        // The first page is begun at the first row, which decides whether
        // the table starts on the page set_first_page set
        for fields in rows {
            let fields = fields.as_ref();
            if fields.len() < self.header_fields.len() {
                continue;
            }
            if self.page_number == 0 {
                self.first_row = Some(fields.iter().map(|s| s.as_ref().to_string()).collect());
                self.new_page(pdf)?;
            }
            self.draw_wrapped_row(pdf, fields)?;
        }
        if self.page_number == 0 {
            self.new_page(pdf)?; // The header of a table without rows
        }
        self.finish_page(pdf);
        if counted && self.pages.len() != self.page_count {
            return Err(format!(
                "BigTable counted {} pages and drew {}: a row of more than one line?",
                self.page_count,
                self.pages.len()
            ));
        }
        Ok(())
    }

    /// The pages the rows take, as draw_wrapped_row draws them: each row as
    /// many lines as its fields wrap to, moved to the next page when it does
    /// not fit what is left of one, cut when it does not fit a whole page;
    /// the first page the one set_first_page set, if the table starts on it
    /// (13 December 2026: each row counted one line, and a footer of "Page
    /// n of N" failed a table of wrapped rows)
    fn count_pages<P: TablePages, R: AsRef<[S]>, S: AsRef<str>>(&self, pdf: &P, rows: &[R]) -> usize {
        let fonts = pdf.fonts();
        let font = self.f2;
        let lh = f(self.ascent(fonts, font) + self.descent(fonts, font));
        let step = f(f(self.descent(fonts, font) + f(2.0 * self.vertical_padding)) + self.ascent(fonts, font));
        let top = self.first_row_y(fonts, self.y);
        let bottom = f(f(self.page_size.1) - self.bottom_margin);
        let (mut y, mut limit) = match self.first_page {
            Some(page) if self.starts_on_first_page(pdf) => {
                (self.first_row_y(fonts, self.first_page_y), f(pdf.height(page) - self.bottom_margin))
            }
            _ => (top, bottom),
        };
        let mut count = 1;
        let mut start_new_page = false;
        let mut first_row_on_page = true;
        let mut lines = Vec::new();
        for fields in rows {
            let fields = fields.as_ref();
            if fields.len() < self.header_fields.len() {
                continue;
            }
            if start_new_page {
                (count, y, limit, start_new_page, first_row_on_page) = (count + 1, top, bottom, false, true);
            }
            let mut n = self.wrap_fields_into(fonts, fields, font, &mut lines);
            if n > 1 && f(y + f((n - 1) as f64 * lh)) > limit && !first_row_on_page {
                (count, y, limit) = (count + 1, top, bottom);
            }
            if n > 1 && f(y + f((n - 1) as f64 * lh)) > limit {
                n = n.min(most_lines(y, limit, lh));
            }
            first_row_on_page = false;
            if n > 1 {
                y = f(y + f((n - 1) as f64 * lh));
            }
            y = f(y + step);
            if y > limit {
                start_new_page = true;
            }
        }
        count
    }

    /// newPage: the next page, added to the PDF at once, what on_page draws,
    /// and the header at its top, the TH cells of the table the first time
    /// and an artifact on the next pages
    fn new_page<P: TablePages>(&mut self, pdf: &mut P) -> Result<(), String> {
        let page;
        if self.page_number == 0 && self.starts_on_first_page(pdf) {
            page = self.first_page.unwrap();
            self.top = self.first_page_y;
        } else {
            page = pdf.new_page(self.page_size.0, self.page_size.1)?;
            self.top = self.y;
        }
        self.page = page;
        self.pages.push(page);
        self.page_number += 1;
        self.page_finished = false;
        if !self.json {
            self.shade_row = true;
        }
        if let Some(on_page) = self.on_page.as_mut() {
            on_page(&mut pdf.page(page), self.page_number, self.page_count);
        }
        pdf.page(page).set_pen_width(self.border_width);
        self.y_text = f(f(self.top + self.vertical_padding) + self.ascent(pdf.fonts(), self.f1));
        let mut header = "";
        if self.struct_element.is_none() {
            let mut p = pdf.page(page);
            let parent = p.page.struct_parent;
            self.struct_element = p.add_struct_element(parent, "Table", "", true);
            header = "TH";
        }
        let lines = std::mem::take(&mut self.header_lines);
        let whole = self.header_whole.take();
        self.draw_wrapped_fields(pdf, &lines, self.header_count, whole.as_deref(), self.f1, header, true);
        self.header_whole = whole;
        self.header_lines = lines;
        let extra = self.header_extra(pdf.fonts());
        if extra > 0.0 {
            self.y_text = f(self.y_text + extra);
        }
        let fonts = pdf.fonts();
        self.y_text = f(self.y_text
            + f(f(self.descent(fonts, self.f1) + f(2.0 * self.vertical_padding)) + self.ascent(fonts, self.f2)));
        self.start_new_page = false;
        self.first_row_on_page = true;
        Ok(())
    }

    fn header_extra(&self, fonts: &[Font]) -> f64 {
        if self.header_count <= 1 {
            return 0.0;
        }
        f((self.header_count - 1) as f64 * f(self.ascent(fonts, self.f1) + self.descent(fonts, self.f1)))
    }

    fn starts_on_first_page<P: TablePages>(&self, pdf: &P) -> bool {
        let Some(page) = self.first_page else { return false };
        let fonts = pdf.fonts();
        let mut need = f(self.first_page_y + self.ascent(fonts, self.f1));
        need = f(need + self.descent(fonts, self.f1));
        need = f(need + self.ascent(fonts, self.f2));
        need = f(need + self.descent(fonts, self.f2));
        need = f(need + f(4.0 * self.vertical_padding));
        let extra = self.header_extra(fonts);
        if extra > 0.0 {
            need = f(need + extra);
        }
        let limit = f(pdf.height(page) - self.bottom_margin);
        if need > limit {
            return false;
        }
        if let Some(first) = &self.first_row {
            let (_, lines) = self.wrap_fields(fonts, first, self.f2);
            let line_height = f(self.ascent(fonts, self.f2) + self.descent(fonts, self.f2));
            if lines > 1
                && f(self.first_row_y(fonts, self.first_page_y) + f((lines - 1) as f64 * line_height)) > limit
                && self.fits_new_page(fonts, lines)
            {
                return false;
            }
        }
        true
    }

    /// The lines and the footer of the page, once its last row is drawn
    fn finish_page<P: TablePages>(&mut self, pdf: &mut P) {
        if self.page_finished {
            return;
        }
        self.page_finished = true;
        self.draw_the_vertical_lines(pdf);
        let Some(text) = &self.footer else { return };
        let text =
            text.replace("{page}", &self.page_number.to_string()).replace("{pages}", &self.page_count.to_string());
        let font = self.footer_font.unwrap_or(self.f1);
        let size = self.footer_size.unwrap_or(pdf.fonts()[font].size);
        let offset = self.footer_offset.unwrap_or_else(|| pdf.fonts()[font].get_ascent(size));
        let mut footer = TextLine::new(font, size, &text);
        footer.set_text_color(0);
        footer.set_decoration_color(0);
        footer.draw_as_footer(&mut pdf.page(self.page), offset);
    }

    fn draw_the_vertical_lines<P: TablePages>(&mut self, pdf: &mut P) {
        let rows = std::mem::take(&mut self.row_lines);
        let Some(border_color) = self.border_color else { return };
        let bottom = f(f(self.y_text - self.ascent(pdf.fonts(), self.f2)) - self.vertical_padding);
        let mut p = pdf.page(self.page);
        p.add_artifact_bmc();
        let original = p.pen_color();
        p.set_pen_color_rgb(border_color);
        p.set_pen_width(self.border_width);
        let hw = f(self.border_width / 2.0);
        let last = self.vert_lines.len() - 1;
        for y in rows {
            p.move_to(f(self.vert_lines[0] - hw), y);
            p.line_to(self.vert_lines[last], y);
        }
        for i in (0..=last).filter(|_| self.vertical_lines) {
            p.move_to(self.vert_lines[i], f(self.top - hw));
            p.line_to(self.vert_lines[i], f(bottom + hw));
        }
        p.move_to(f(self.vert_lines[0] - hw), bottom);
        p.line_to(self.vert_lines[last], bottom);
        p.stroke_path();
        p.set_pen_color_rgb(original);
        p.add_emc();
    }

    /// setWrapWidths, of the widths in points or of the percentages: the
    /// width of the text of each column, and each vertical line where the
    /// columns before it end
    fn set_wrap_widths<R: AsRef<[S]>, S: AsRef<str>>(&mut self, fonts: &[Font], rows: &[R]) {
        // A field is measured before it is drawn, but for those of a program
        // that says they fit and those of a JSON document
        let given = self.column_widths.is_some() || !self.percents.is_empty();
        let measured = !self.json && !self.fields_fit;
        let widest = if !given || measured { self.widest_fields(fonts, rows) } else { Vec::new() };
        if !given {
            self.set_widest_widths(fonts, &widest);
        } else if let Some(widths) = &self.column_widths {
            let n = widths.len();
            self.text_widths = vec![0.0; n];
            self.vert_lines = vec![0.0; n + 1];
            let mut x = self.x;
            self.vert_lines[0] = x;
            for (i, &width) in widths.iter().enumerate() {
                self.text_widths[i] = f(width - f(2.0 * self.padding)).max(0.0);
                x = f(x + width);
                self.vert_lines[i + 1] = x;
            }
        } else {
            let n = self.percents.len();
            self.text_widths = vec![0.0; n];
            self.vert_lines = vec![0.0; n + 1];
            let mut x = self.x;
            self.vert_lines[0] = x;
            let mut table_width = f(f(self.page_size.0) - f(2.0 * self.x));
            if table_width.is_nan() || table_width <= 0.0 {
                table_width = 0.0;
            }
            // The shares added up and taken in float64, not float32
            let total: f64 = self.percents.iter().sum();
            for i in 0..n {
                let mut width = f(table_width / n as f64);
                if total > 0.0 {
                    width = f((table_width * self.percents[i]) / total);
                }
                self.text_widths[i] = f(width - f(2.0 * self.padding)).max(0.0);
                x = f(x + width);
                self.vert_lines[i + 1] = x;
            }
        }
        // When every field fits its column, the rows are drawn as they are,
        // without a look at where they wrap
        let narrow: Vec<bool> = widest.iter().zip(&self.text_widths).map(|(&w, &room)| w > room).collect();
        self.one_line = measured && (!self.wrap_text || !narrow.contains(&true));
        self.cut_columns = if self.one_line { narrow } else { Vec::new() };
        let (mut lines, count) = self.wrap_fields(fonts, &self.header_fields, self.f1);
        self.header_whole = self.cut_fields(fonts, &mut lines, self.f1);
        self.header_lines = lines;
        self.header_count = count;
    }

    /// Java's setWrapWidths without widths or percentages: each column as
    /// wide as its widest field, the header's in its font and the rows' in
    /// theirs, when they fit the page; when they do not, the columns
    /// narrower than an equal share of what is left keep their widths, from
    /// the narrowest, and the others share the rest equally (13 December
    /// 2026: the table had no columns, and drew none of its fields)
    fn set_widest_widths(&mut self, fonts: &[Font], widths: &[f64]) {
        let n = widths.len();
        let mut text_widths = widths.to_vec();
        let room = f(f(f(self.page_size.0) - f(2.0 * self.x)) - f(n as f64 * f(2.0 * self.padding)));
        let mut total = widths.iter().fold(0.0, |t, &w| f(t + w));
        if total > room && !self.wrap_text {
            // Cut back from the last column, each to the mark at least
            let mark = |font: FontId| fonts[font].string_width(fonts[font].size, &ELLIPSIS);
            let least = mark(self.f1).max(mark(self.f2));
            for w in text_widths.iter_mut().rev() {
                let cut = f(total - room).min(f(*w - least).max(0.0));
                if total > room && cut > 0.0 {
                    *w = f(*w - cut);
                    total = f(total - cut);
                }
            }
        } else if total > room {
            // From the narrowest column, the columns as wide in their order
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| widths[a].total_cmp(&widths[b]));
            let (mut remaining, mut left, mut share) = (room, n, -1.0f64);
            for i in order {
                if share < 0.0 {
                    let fair = f(remaining / left as f64).max(0.0);
                    if widths[i] <= fair {
                        remaining = f(remaining - widths[i]);
                        left -= 1;
                        continue;
                    }
                    share = fair;
                }
                text_widths[i] = share;
            }
        }
        self.vert_lines = vec![0.0; n + 1];
        let mut x = self.x;
        self.vert_lines[0] = x;
        for (i, &w) in text_widths.iter().enumerate() {
            x = f(f(x + w) + f(2.0 * self.padding));
            self.vert_lines[i + 1] = x;
        }
        self.text_widths = text_widths;
    }

    /// The width of the widest field of each column, the header's in its font
    /// and the rows' in theirs
    fn widest_fields<R: AsRef<[S]>, S: AsRef<str>>(&self, fonts: &[Font], rows: &[R]) -> Vec<f64> {
        let n = self.header_fields.len();
        let mut widths = vec![0.0f64; n];
        let mut text = Vec::new();
        let mut widen = |fields: &[S], m: Measure, widths: &mut Vec<f64>| {
            for (i, field) in fields.iter().take(n).enumerate() {
                field_text_into(field.as_ref(), &mut text);
                widths[i] = widths[i].max(width(fonts, m, &text));
            }
        };
        let header: Vec<&str> = self.header_fields.iter().map(String::as_str).collect();
        for (i, field) in header.iter().enumerate() {
            widths[i] = width(fonts, self.measure_of(self.f1), &field_text(field));
        }
        let m2 = self.measure_of(self.f2);
        for fields in rows {
            let fields = fields.as_ref();
            if fields.len() >= n {
                widen(fields, m2, &mut widths);
            }
        }
        widths
    }

    /// wrapFields: the lines of each field, wrapped to the width of its
    /// column in the font, and the most lines of any of them; the rows'
    /// fields one line each when they fit
    fn wrap_fields<S: AsRef<str>>(&self, fonts: &[Font], fields: &[S], font: FontId) -> (Vec<Vec<Vec<u32>>>, usize) {
        let mut lines = Vec::new();
        let count = self.wrap_fields_into(fonts, fields, font, &mut lines);
        (lines, count)
    }

    /// wrap_fields into the lines given, their vectors used again
    fn wrap_fields_into<S: AsRef<str>>(
        &self,
        fonts: &[Font],
        fields: &[S],
        font: FontId,
        lines: &mut Vec<Vec<Vec<u32>>>,
    ) -> usize {
        let n = self.text_widths.len();
        if self.one_line || self.fields_fit && font == self.f2 {
            lines.resize_with(n, Vec::new);
            for (i, field) in lines.iter_mut().enumerate() {
                field.truncate(1);
                if field.is_empty() {
                    field.push(Vec::new());
                }
                field_text_into(fields[i].as_ref(), &mut field[0]);
            }
            return 1;
        }
        let m = self.measure_of(font);
        let mut count = 1;
        lines.clear();
        for (i, field) in fields.iter().enumerate().take(n) {
            let l = wrap(&field_text(field.as_ref()), fonts, m, self.text_widths[i]);
            count = count.max(l.len());
            lines.push(l);
        }
        count
    }

    /// The fields of the columns that are cut, each to the width of its
    /// column, ending in " ...": the whole of those that did not fit, or None
    fn cut_fields(&self, fonts: &[Font], lines: &mut [Vec<Vec<u32>>], font: FontId) -> Option<Vec<String>> {
        let m = self.measure_of(font);
        let mut whole = None;
        for i in (0..lines.len()).filter(|&i| self.cut_columns.get(i) == Some(&true)) {
            let room = self.text_widths[i];
            if width(fonts, m, &lines[i][0]) > room {
                whole.get_or_insert_with(|| vec![String::new(); lines.len()])[i] = text_of(&lines[i][0]);
                lines[i][0] = cut(&lines[i][0], fonts, m, room);
            }
        }
        whole
    }

    fn first_row_y(&self, fonts: &[Font], top: f64) -> f64 {
        let mut y = f(f(top + self.vertical_padding) + self.ascent(fonts, self.f1));
        let extra = self.header_extra(fonts);
        if extra > 0.0 {
            y = f(y + extra);
        }
        f(y + f(f(self.descent(fonts, self.f1) + f(2.0 * self.vertical_padding)) + self.ascent(fonts, self.f2)))
    }

    fn fits_new_page(&self, fonts: &[Font], lines: usize) -> bool {
        let lh = f(self.ascent(fonts, self.f2) + self.descent(fonts, self.f2));
        f(self.first_row_y(fonts, self.y) + f((lines - 1) as f64 * lh)) <= f(f(self.page_size.1) - self.bottom_margin)
    }

    fn draw_wrapped_row<P: TablePages, S: AsRef<str>>(&mut self, pdf: &mut P, fields: &[S]) -> Result<(), String> {
        if self.start_new_page {
            self.new_page(pdf)?;
        }
        let font = self.f2;
        let lh = f(self.ascent(pdf.fonts(), font) + self.descent(pdf.fonts(), font));
        let mut lines = std::mem::take(&mut self.field_lines);
        let wrapped = self.wrap_fields_into(pdf.fonts(), fields, font, &mut lines);
        let mut whole = self.cut_fields(pdf.fonts(), &mut lines, font);
        let mut count = wrapped;
        let mut limit = f(pdf.height(self.page) - self.bottom_margin);
        if count > 1 && f(self.y_text + f((count - 1) as f64 * lh)) > limit && !self.first_row_on_page {
            self.finish_page(pdf);
            self.new_page(pdf)?;
            limit = f(pdf.height(self.page) - self.bottom_margin);
        }
        if count > 1 && f(self.y_text + f((count - 1) as f64 * lh)) > limit {
            let most = most_lines(self.y_text, limit, lh);
            if most < count {
                let m = self.measure_of(font);
                let mut w = vec![String::new(); lines.len()];
                for i in 0..lines.len() {
                    if lines[i].len() > most {
                        w[i] = text_of(&field_text(fields[i].as_ref()));
                        lines[i].truncate(most);
                        lines[i][most - 1] = mark(&lines[i][most - 1], pdf.fonts(), m, self.text_widths[i]);
                    }
                }
                whole = Some(w);
                count = most;
            }
        }
        self.draw_wrapped_fields(pdf, &lines, count, whole.as_deref(), font, "TD", false);
        self.field_lines = lines;
        self.first_row_on_page = false;
        if count > 1 {
            self.y_text = f(self.y_text + f((count - 1) as f64 * lh));
        }
        let fonts = pdf.fonts();
        self.y_text =
            f(self.y_text
                + f(f(self.descent(fonts, font) + f(2.0 * self.vertical_padding)) + self.ascent(fonts, font)));
        if self.y_text > limit {
            self.finish_page(pdf);
            self.start_new_page = true;
        }
        Ok(())
    }

    /// drawWrappedFields: a row of the lines of its fields, count lines
    /// tall: its background and the line above it artifacts, then the cell
    /// of each field, a TR of TH or TD cells, or, with no cell structure, an
    /// artifact; a cell cut short described by the whole of its text
    #[allow(clippy::too_many_arguments)]
    fn draw_wrapped_fields<P: TablePages>(
        &mut self,
        pdf: &mut P,
        lines: &[Vec<Vec<u32>>],
        count: usize,
        whole: Option<&[String]>,
        font: FontId,
        cell_structure: &str,
        header: bool,
    ) {
        let ascent = self.ascent(pdf.fonts(), font);
        let descent = self.descent(pdf.fonts(), font);
        let lh = f(ascent + descent);
        let extra = if count > 1 { f((count - 1) as f64 * lh) } else { 0.0 };
        let last = self.vert_lines.len() - 1;
        let y_text = self.y_text;
        let m = self.measure_of(font);
        let mut p = pdf.page(self.page);
        // The shading carries no meaning of its own (highlightRows).
        let highlight = if header && (self.json || self.header_color.is_some()) {
            // A header repeated in JSON's table is not one of its rows
            if !self.json || self.page_number == 1 {
                self.shade_row = false;
            }
            self.header_color
        } else {
            let shade = self.shade_row;
            self.shade_row = !shade;
            self.shading_color.filter(|_| shade)
        };
        if let Some(color) = highlight {
            p.add_artifact_bmc();
            let original = p.brush_color();
            p.set_brush_color_rgb(color);
            let mut bottom = f(f(y_text + descent) + self.vertical_padding);
            if extra > 0.0 {
                bottom = f(f(f(y_text + extra) + descent) + self.vertical_padding);
            }
            p.fill_rect_between(
                self.vert_lines[0],
                f(f(y_text - ascent) - self.vertical_padding),
                self.vert_lines[last],
                bottom,
            );
            p.set_brush_color_rgb(original);
            p.add_emc();
        }
        // The line above the text, stroked with the page's other lines, but
        // above the header when set_top_line leaves it out
        if self.top_line || !header {
            self.row_lines.push(f(f(y_text - ascent) - self.vertical_padding));
        }
        p.set_brush_color(0);
        let tagged = self.struct_element.is_some() && !cell_structure.is_empty();
        let parent = p.page.struct_parent;
        let mut row_element = None;
        if tagged {
            row_element = p.add_struct_element(self.struct_element, "TR", "", false);
        }
        for i in 0..last {
            if tagged {
                p.page.struct_parent = row_element;
                let alt = whole.map_or("", |w| w[i].as_str());
                p.add_bdc_with(cell_structure, "", "", alt, if cell_structure == "TH" { TH_ATTRIBUTES } else { "" });
            } else if lines[i].iter().all(|l| l.is_empty()) {
                continue; // An empty field draws nothing
            } else {
                p.add_artifact_bmc();
            }
            let x_left = f(self.vert_lines[i] + self.padding);
            let set = self.alignment.get(i).copied().flatten();
            let right = if self.json {
                !header && self.json_numbers_right && lines[i].len() == 1 && is_number(&lines[i][0])
            } else {
                self.number_columns.get(i).is_some_and(|&n| n)
            };
            let align = set.unwrap_or(if right { Alignment::Right } else { Alignment::Left });
            for (k, line) in lines[i].iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                let x_right = f(self.vert_lines[i + 1] - self.padding);
                let x_text = match align {
                    Alignment::Left => x_left,
                    Alignment::Right => f(x_right - width(p.fonts, m, line)),
                    Alignment::Center => f(x_left + f(f(f(x_right - x_left) - width(p.fonts, m, line)) / 2.0)),
                };
                let mut yt = y_text;
                if k > 0 {
                    yt = f(yt + f(k as f64 * lh));
                }
                // drawText: in the font and its fallback font, if it has one
                match m.fallback {
                    None => p.draw_text_line(font, line, x_text, yt),
                    Some(fallback) => {
                        let size = p.fonts[font].size;
                        p.draw_string_using_fallback_font(font, fallback, size, line, x_text, yt, [0.0; 3]);
                    }
                }
            }
            p.add_emc();
        }
        p.page.struct_parent = parent;
    }

    /// measureOf: the measure of the font, the rows' with their fallback
    /// font, the header's with its own
    fn measure_of(&self, font: FontId) -> Measure {
        Measure { font, fallback: if font == self.f2 { self.fallback2 } else { self.fallback1 } }
    }
}

/// countNumbers: whether most of the values of each column are numbers, as
/// Table's right_align_numbers reads them; empty fields do not count. A field
/// that starts with a letter is not a number, and is not read further, as a
/// table can have a million of them.
fn columns_of_numbers<R: AsRef<[S]>, S: AsRef<str>>(rows: &[R], columns: usize) -> Vec<bool> {
    let mut counts = vec![(0usize, 0usize); columns];
    let mut runes = Vec::new();
    for fields in rows.iter().map(AsRef::as_ref).filter(|f| f.len() >= columns) {
        for (field, (values, numbers)) in fields.iter().zip(&mut counts) {
            let text = field.as_ref();
            let Some(first) = text.bytes().find(|&b| b != b' ') else { continue };
            *values += 1;
            if first.is_ascii_alphabetic() {
                continue;
            }
            runes.clear();
            runes.extend(text.chars().map(u32::from));
            *numbers += is_number(&runes) as usize;
        }
    }
    counts.iter().map(|&(values, numbers)| numbers > values - numbers).collect()
}

fn width(fonts: &[Font], m: Measure, text: &[u32]) -> f64 {
    let size = fonts[m.font].size;
    match m.fallback {
        None => fonts[m.font].string_width(size, text),
        Some(fallback) => string_width_fb(fonts, m.font, fallback, size, size, text),
    }
}

/// The characters of a field, its line breaks drawn as spaces
fn field_text(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    field_text_into(text, &mut out);
    out
}

/// field_text into the vector given, emptied first
fn field_text_into(text: &str, out: &mut Vec<u32>) {
    out.clear();
    if text.is_ascii() && !text.contains(['\r', '\n']) {
        out.extend(text.bytes().map(u32::from));
        return;
    }
    if !text.contains(['\r', '\n']) {
        out.extend(text.chars().map(|c| c as u32));
        return;
    }
    out.extend(text.replace("\r\n", " ").replace(['\r', '\n'], " ").chars().map(|c| c as u32));
}

fn text_of(runes: &[u32]) -> String {
    runes.iter().filter_map(|&c| char::from_u32(c)).collect()
}

/// bigTableWrap: the lines of the text within the width, its words as many
/// on a line as fit, a word wider than the width broken between its
/// characters; an empty text, or one of spaces, is one empty line
fn wrap(text: &[u32], fonts: &[Font], m: Measure, w: f64) -> Vec<Vec<u32>> {
    // The line measured as it grows, a word at a time, by the runs of the
    // font, when it is drawn in the font alone: the same width as the whole
    // line measured again for each word, which made a field cost about the
    // square of its words (9.2.3), as text blocks measure their lines
    let font = &fonts[m.font];
    // A field that needs shaping, a mark or a joiner anywhere in it, is drawn
    // with no ligatures, though a word of it alone would have them
    let by_runs =
        m.fallback.is_none() && font.measures_by_runs() && !(font.ligates() && crate::page::needs_shaping(font, text));
    let space = font.run(&[0x20]);
    let mut line_run = font.run(&[]);
    let run_width = |r, text: &[u32]| {
        let exact = font.run_width(r, font.size);
        if exact != -1.0 { exact } else { width(fonts, m, text) }
    };
    let mut lines = Vec::new();
    let mut line: Vec<u32> = Vec::new();
    let mut start = 0;
    for end in 0..=text.len() {
        if end < text.len() && text[end] != 0x20 {
            continue;
        }
        let word = &text[start..end];
        start = end + 1;
        if word.is_empty() {
            continue;
        }
        let word_run = if by_runs { font.run(word) } else { line_run };
        if !line.is_empty() {
            // The word tried on the line itself, taken off when it does not
            // fit, not on a copy of the line made for each word
            let kept = line.len();
            line.push(0x20);
            line.extend_from_slice(word);
            if by_runs {
                let joined = font.join_runs(font.join_runs(line_run, space), word_run);
                if run_width(joined, &line) <= w {
                    line_run = joined;
                    continue;
                }
            } else if width(fonts, m, &line) <= w {
                continue;
            }
            line.truncate(kept);
            lines.push(std::mem::take(&mut line));
        }
        let fits = if by_runs { run_width(word_run, word) <= w } else { width(fonts, m, word) <= w };
        if fits {
            line = word.to_vec();
            line_run = word_run;
            continue;
        }
        let mut from = 0;
        while from < word.len() {
            let fit = runes_that_fit(word, from, fonts, m, w);
            if from + fit == word.len() {
                line = word[from..].to_vec();
                if by_runs {
                    line_run = font.run(&line);
                }
                break;
            }
            lines.push(word[from..from + fit].to_vec());
            from += fit;
        }
    }
    lines.push(line);
    lines
}

fn runes_that_fit(runes: &[u32], from: usize, fonts: &[Font], m: Measure, w: f64) -> usize {
    let mut end = 1;
    let mut high = runes.len() - from;
    let mut n = 2;
    while n < high {
        if width(fonts, m, &runes[from..from + n]) > w {
            high = n - 1;
            break;
        }
        end = n;
        n *= 2;
    }
    while end < high {
        let middle = end + (high - end).div_ceil(2);
        if width(fonts, m, &runes[from..from + middle]) <= w {
            end = middle;
        } else {
            high = middle - 1;
        }
    }
    end
}

fn most_lines(y: f64, limit: f64, lh: f64) -> usize {
    let mut most = 1;
    while f(y + f(most as f64 * lh)) <= limit {
        most += 1;
    }
    most
}

fn mark(line: &[u32], fonts: &[Font], m: Measure, w: f64) -> Vec<u32> {
    let mut marked = line.to_vec();
    marked.extend_from_slice(&ELLIPSIS);
    if width(fonts, m, &marked) <= w {
        return marked;
    }
    cut(line, fonts, m, w)
}

fn cut(text: &[u32], fonts: &[Font], m: Measure, w: f64) -> Vec<u32> {
    let (mut end, mut high) = (0, text.len());
    while end < high {
        let middle = end + (high - end).div_ceil(2);
        if width(fonts, m, &text[..middle]) <= w {
            end = middle;
        } else {
            high = middle - 1;
        }
    }
    end = end.saturating_sub(ELLIPSIS.len());
    let with = |end: usize| {
        let mut v = text[..end].to_vec();
        v.extend_from_slice(&ELLIPSIS);
        v
    };
    while end > 0 && width(fonts, m, &with(end)) > w {
        end -= 1;
    }
    let font = &fonts[m.font];
    if font.string_width(font.size, &ELLIPSIS) > w {
        return Vec::new();
    }
    with(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    // wrap of 9.2.1, which measured the whole line again for each word: the
    // reference the runs must give the same lines as
    fn wrap_whole(text: &[u32], fonts: &[Font], m: Measure, w: f64) -> Vec<Vec<u32>> {
        let mut lines = Vec::new();
        let mut line: Vec<u32> = Vec::new();
        for word in text.split(|&c| c == 0x20) {
            if word.is_empty() {
                continue;
            }
            if !line.is_empty() {
                let mut candidate = line.clone();
                candidate.push(0x20);
                candidate.extend_from_slice(word);
                if width(fonts, m, &candidate) <= w {
                    line = candidate;
                    continue;
                }
                lines.push(std::mem::take(&mut line));
            }
            if width(fonts, m, word) <= w {
                line = word.to_vec();
                continue;
            }
            let mut from = 0;
            while from < word.len() {
                let fit = runes_that_fit(word, from, fonts, m, w);
                if from + fit == word.len() {
                    line = word[from..].to_vec();
                    break;
                }
                lines.push(word[from..from + fit].to_vec());
                from += fit;
            }
        }
        lines.push(line);
        lines
    }

    // The lines measured by runs are the lines measured whole, to the bit:
    // random fields of words, kerned pairs, long words and spaces, in fonts
    // with and without kerning, at widths where a word decides by a hair
    #[test]
    fn wrap_by_runs_is_the_same_as_measured_whole() {
        let pieces = [
            "AV", "To", "Wa", "y.", "fi", "LT", "word", "Ünïcödé", "Ж", "€12.50", "supercalifragilisticexpialidocious",
            "", "a", "W", "—", "Tj", "7", "ff",
        ];
        let mut state: u64 = 923;
        let mut next = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) % n as u64) as usize
        };
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/");
        let files = [
            "IBMPlexSans/IBMPlexSans-Regular.otf", "IBMPlexSerif/IBMPlexSerif-Regular.otf",
            "CascadiaMono/CascadiaMono-Regular.otf",
        ];
        for file in files {
            for kern in [true, false] {
                let bytes: Arc<[u8]> = std::fs::read(format!("{dir}{file}")).unwrap().into();
                let mut font = Font::new(&[], bytes, 1).unwrap();
                font.set_kern_pairs(kern);
                font.size = 9.5;
                let fonts = [font];
                let m = Measure { font: 0, fallback: None };
                for _ in 0..3000 {
                    let words: Vec<String> =
                        (0..1 + next(40)).map(|_| format!("{}{}", pieces[next(18)], pieces[next(18)])).collect();
                    let text: Vec<u32> = words.join(" ").chars().map(|c| c as u32).collect();
                    let mut w = 0.0;
                    if !text.is_empty() {
                        w = width(&fonts, m, &text[..1 + next(text.len())]);
                    }
                    if next(3) == 0 {
                        w = (1 + next(200)) as f64;
                    }
                    assert_eq!(
                        wrap(&text, &fonts, m, w),
                        wrap_whole(&text, &fonts, m, w),
                        "{file} kern {kern}, {:?} at {w}",
                        text_of(&text)
                    );
                }
            }
        }
    }

    // With ligatures on, TextBlock and BigTable measure a line a word at a
    // time, by runs, when no ligature takes in the space: the same lines, to
    // the bit, as the line measured whole again for each word. Random
    // paragraphs of words with and without ligatures, kerned and not, at
    // widths where a word decides by a hair (TestLigaturesMeasuredByRunsAsWhole)
    #[test]
    fn ligatures_measured_by_runs_as_whole() {
        use crate::line_breaking::text_block_lines;
        use crate::text_block::TextBlock;
        let pieces = [
            "office", "ff", "fi", "fl", "ffi", "ffl", "ft", "fj", "AV", "To", "Wa", "y.", "f", "i", "word", "Ünïcödé",
            "Ж", "€12.50", "a", "W", "—", "\u{ad}fi", "f\u{ad}f", "supercalifragilistic", "", "e\u{301}", "f\u{200c}i",
            "f\u{200b}i",
        ];
        let mut state: u64 = 925;
        let mut next = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) % n as u64) as usize
        };
        let dir = env!("CARGO_MANIFEST_DIR");
        let files =
            ["testdata/fonts/SourceSerif4/SourceSerif4-Regular.ttf", "fonts/IBMPlexSans/IBMPlexSans-Regular.otf"];
        for file in files {
            for kern in [true, false] {
                let bytes: Arc<[u8]> = std::fs::read(format!("{dir}/{file}")).unwrap().into();
                let mut font = Font::new(&[], bytes, 1).unwrap();
                font.set_kern_pairs(kern);
                font.set_ligatures(true);
                font.size = 9.5;
                assert!(font.ligates() && font.measures_by_runs(), "{file}: not measured by runs with ligatures");
                let fonts = [font];
                let by_runs = Measure { font: 0, fallback: None };
                // The font as its own fallback: measured whole
                let whole = Measure { font: 0, fallback: Some(0) };
                for _ in 0..1500 {
                    let words: Vec<String> = (0..1 + next(30))
                        .map(|_| format!("{}{}", pieces[next(pieces.len())], pieces[next(pieces.len())]))
                        .collect();
                    let text: Vec<u32> = words.join(" ").chars().map(|c| c as u32).collect();
                    let mut w = 0.0;
                    if !text.is_empty() {
                        w = width(&fonts, by_runs, &text[..1 + next(text.len())]);
                    }
                    if next(3) == 0 {
                        w = (20 + next(300)) as f64;
                    }
                    let what = format!("{file} kern {kern}, {:?} at {w}", text_of(&text));
                    assert_eq!(wrap(&text, &fonts, by_runs, w), wrap(&text, &fonts, whole, w), "BigTable {what}");
                    let mut block = TextBlock::new(0, 9.5, &text_of(&text));
                    block.set_size(w, 0.0);
                    let lines: Vec<Vec<u32>> = block.layout(&fonts).0.into_iter().map(|l| l.text).collect();
                    let measured = |t: &[u32]| fonts[0].string_width(9.5, t);
                    let measured_whole: Vec<Vec<u32>> =
                        text_block_lines(&text, w, &measured, None).into_iter().map(|l| l.text).collect();
                    assert_eq!(lines, measured_whole, "TextBlock {what}");
                }
            }
        }
    }

    // A text of 700,000 characters with its ligatures measured as the sum
    // of its words and spaces: the glyphs of each ligature were taken out of
    // the text, 66 s for it, the square of its length
    #[test]
    fn ligatures_of_a_long_text() {
        let dir = env!("CARGO_MANIFEST_DIR");
        let bytes: Arc<[u8]> =
            std::fs::read(format!("{dir}/testdata/fonts/SourceSerif4/SourceSerif4-Regular.ttf")).unwrap().into();
        let mut font = Font::new(&[], bytes, 1).unwrap();
        font.set_ligatures(true);
        let runes = |s: &str| -> Vec<u32> { s.chars().map(|c| c as u32).collect() };
        let text = runes(&"office ".repeat(100_000));
        let glyphs = font.ligated_runes(&text).unwrap();
        let word = font.ligated_runes(&runes("office ")).unwrap();
        assert_eq!(glyphs.len(), 100_000 * word.len());
        let units = 100_000 * font.ligated_advance(&word);
        assert_eq!(font.ligated_advance(&glyphs), units);
        assert_eq!(font.string_width(10.0, &text), f(f(units as f64 * 10.0) / font.units_per_em));
    }
}
