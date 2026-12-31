//! What the business documents of the examples share: the fonts, the header
//! and its rule, headings, paragraphs, tables that go on to more pages, and
//! "Page 1 of 2" at the foot. The fonts are read from the repository's folder.
#![allow(dead_code, clippy::too_many_arguments)]

pub mod form;

use pdfjet::font::f;
use pdfjet::page::{BUTT, Page, PageRef};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::table::{Cell, CellAlignment, Side, Table};
use pdfjet::text_block::{Alignment, TextBlock};
use pdfjet::text_line::TextLine;

pub const BLACK: i64 = 0;
pub const BLUE: i64 = 0x1f58b0;
pub const RULE: i64 = 0xdde1e8;
pub const HEADER: i64 = 0xe3edf9;
pub const BORDER: i64 = 0x4d4d4d;
pub const GRAY: i64 = 0x4d4d4d;
pub const INK: i64 = 0x333333;
pub const DIM_GRAY: i64 = 0x696969;
pub const MARGIN: f64 = 48.0;
/// The bottom margin, clear of "Page 1 of 2"
pub const FOOTER_ROOM: f64 = 80.0;
pub const LETTER: (f64, f64) = (612.0, 792.0);

pub const SELLER: &str = "Northwind Studio";
pub const SELLER_ADDRESS: &str = "12 Harbour Street\nPort Elgin, ON N0H 2C0\nhello@example.com\nHST 81234 5678 RT0001";

/// A document whose pages are kept until the end, when their number is known
pub struct Office {
    pub pdf: Pdf,
    pub pages: Vec<Page>,
    pub size: (f64, f64),
    pub regular: usize,
    pub semi_bold: usize,
    pub left: f64,
    pub right: f64,
}

impl Office {
    pub fn new(title: &str, author: &str, size: (f64, f64)) -> Office {
        let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
        pdf.set_title(title);
        pdf.set_author(author);
        pdf.set_language("en-CA");
        let regular = font(&mut pdf, "IBMPlexSans", "Regular");
        let semi_bold = font(&mut pdf, "IBMPlexSans", "SemiBold");
        pdf.fonts[regular].size = 11.0;
        pdf.fonts[semi_bold].size = 11.0;
        let mut office =
            Office { pdf, pages: Vec::new(), size, regular, semi_bold, left: MARGIN, right: size.0 - MARGIN };
        office.add_page();
        office
    }

    pub fn add_page(&mut self) {
        self.pages.push(Page::new(self.size.0, self.size.1).unwrap());
    }

    /// The last page, to draw on
    pub fn page(&mut self) -> PageRef<'_> {
        let last = self.pages.len() - 1;
        self.pdf.detached_page(&mut self.pages, last)
    }

    /// Where the text goes on: y, or the top of a new page when the points
    /// needed no longer fit above the footer
    pub fn room(&mut self, y: f64, needed: f64) -> f64 {
        if f(y + needed) <= self.size.1 - FOOTER_ROOM {
            return y;
        }
        self.add_page();
        64.0
    }

    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    /// A line of text, its baseline at y; the tag "P", or "H1" of a heading
    pub fn text(&mut self, font: usize, size: f64, text: &str, x: f64, y: f64, color: i64, tag: &str) {
        let mut line = TextLine::new(font, size, text);
        line.set_text_color(color);
        line.structure_type = tag.into();
        line.set_location(x, y);
        line.draw_on(&mut self.page());
    }

    pub fn text_width(&self, font: usize, size: f64, text: &str) -> f64 {
        TextLine::new(font, size, text).get_width(&self.pdf.fonts)
    }

    /// A line of text that ends at x, as the amounts line up on their right
    pub fn text_right(&mut self, font: usize, size: f64, text: &str, x: f64, y: f64, color: i64, tag: &str) {
        let x = x - self.text_width(font, size, text);
        self.text(font, size, text, x, y, color, tag);
    }

    /// A line of text in the middle of the page
    pub fn text_center(&mut self, font: usize, size: f64, text: &str, y: f64, color: i64, tag: &str) {
        let x = f(self.size.0 - self.text_width(font, size, text)) / 2.0;
        self.text(font, size, text, x, y, color, tag);
    }

    /// The heading of a part, its baseline at y
    pub fn heading(&mut self, text: &str, x: f64, y: f64) {
        self.text(self.semi_bold, 12.0, text, x, y, BLACK, "H2");
    }

    /// The text wrapped to the width, its top at y; where it ends
    pub fn block(&mut self, text: &str, x: f64, y: f64, width: f64) -> f64 {
        self.block_of(text, x, y, width, 1.0, Alignment::Left)
    }

    /// The same, its lines a little apart
    pub fn paragraph(&mut self, text: &str, x: f64, y: f64, width: f64) -> f64 {
        self.block_of(text, x, y, width, 1.15, Alignment::Left)
    }

    pub fn block_of(&mut self, text: &str, x: f64, y: f64, width: f64, spacing: f64, alignment: Alignment) -> f64 {
        let mut block = TextBlock::new(self.regular, 11.0, text);
        block.alignment = alignment;
        block.set_line_spacing(spacing);
        block.set_location(x, y);
        block.set_size(width, 0.0);
        block.draw_on(&mut self.page()).1
    }

    /// The header of a business document: who sends it on the left, what it
    /// is and its numbers on the right, a rule of the width under them
    pub fn letterhead(&mut self, name: &str, address: &str, title: &str, numbers: &str, rule: f64) {
        self.text(self.semi_bold, 16.0, name, self.left, 64.0, BLACK, "P");
        self.block(address, self.left, 80.0, 250.0);
        self.text_right(self.semi_bold, 26.0, title, self.right, 72.0, BLUE, "H1");
        self.numbers(numbers, 200.0);
        self.rule(self.left, self.right, 148.0, RULE, rule);
    }

    pub fn numbers(&mut self, numbers: &str, width: f64) {
        self.block_of(numbers, self.right - width, 94.0, width, 1.0, Alignment::Right);
    }

    /// A line across, decoration or a line to sign on that the text beside
    /// it names, which a screen reader skips
    pub fn rule(&mut self, x1: f64, x2: f64, y: f64, color: i64, width: f64) {
        rule(&mut self.page(), x1, x2, y, color, width);
    }

    /// Rows of text, the first the header, repeated on every page the table
    /// goes on to, the columns in percent of the width, those of `right`
    /// aligned to the right: from y on this page, from `top` on the next
    /// ones. Where the last row ends
    pub fn table(&mut self, rows: &[Vec<String>], percents: &[f64], right: &[usize], y: f64, top: f64) -> f64 {
        let cells = rows
            .iter()
            .enumerate()
            .map(|(i, texts)| {
                let font = if i == 0 { self.semi_bold } else { self.regular };
                texts.iter().map(|text| cell(font, 11.0, text, 4.0, 3.0)).collect()
            })
            .collect();
        let mut table = Table::new(cells);
        table.set_header_row_style(&self.pdf.fonts, self.semi_bold, BLACK, HEADER);
        table.set_cell_border_color(BORDER);
        table.set_column_widths_in_percent(percents);
        table.set_width(self.width()).unwrap();
        for &column in right {
            table.set_text_alignment(column, CellAlignment::Right);
        }
        table.set_location(self.left, top);
        table.set_first_page_top_margin(y);
        table.set_bottom_margin(FOOTER_ROOM);
        self.draw_table(&mut table)
    }

    pub fn draw_table(&mut self, table: &mut Table) -> f64 {
        let last = self.pages.len() - 1;
        table.draw_on_pages_from(&mut self.pdf, &mut self.pages, last, self.size).unwrap()
    }

    /// "Page 1 of 2" at the foot of every page, its baseline `offset` above
    /// the bottom
    pub fn page_numbers(&mut self, offset: f64) {
        let count = self.pages.len();
        for i in 0..count {
            let mut line = TextLine::new(self.regular, 10.0, &format!("Page {} of {count}", i + 1));
            line.set_location(self.right - line.get_width(&self.pdf.fonts), self.size.1 - offset);
            let mut page = self.pdf.detached_page(&mut self.pages, i);
            page.add_artifact_bmc();
            line.draw_on(&mut page);
            page.add_emc();
        }
    }

    pub fn save(mut self, file: &str) {
        for page in self.pages {
            self.pdf.add_page(page);
        }
        std::fs::write(file, joined(self.pdf.complete().unwrap())).unwrap();
    }
}

pub fn font(pdf: &mut Pdf, family: &str, style: &str) -> usize {
    pdf.add_font(std::fs::read(format!("rust/fonts/{family}/{family}-{style}.otf")).unwrap().into()).unwrap()
}

pub fn rule(page: &mut PageRef, x1: f64, x2: f64, y: f64, color: i64, width: f64) {
    page.add_artifact_bmc();
    page.save_graphics_state();
    page.set_pen_color(color);
    page.set_pen_width(width);
    page.set_line_cap_style(BUTT);
    page.set_stroke_dash_pattern("[] 0");
    page.draw_line(x1, y, x2, y);
    page.restore_graphics_state();
    page.add_emc();
}

/// A cell of a table, its text clear of its sides and of its top and bottom
pub fn cell(font: usize, size: f64, text: &str, sides: f64, top_and_bottom: f64) -> Cell {
    let mut cell = Cell::new(font, size, text.chars().map(|c| c as u32).collect());
    for side in [Side::Left, Side::Right] {
        cell.set_padding(side, sides);
    }
    for side in [Side::Top, Side::Bottom] {
        cell.set_padding(side, top_and_bottom);
    }
    cell.border_width = 0.5;
    cell
}

/// A row of a table
pub fn row<const N: usize>(texts: [&str; N]) -> Vec<String> {
    texts.map(String::from).to_vec()
}

/// The amount in cents as dollars, two decimals and commas between the
/// thousands: 2,495.61. Cents add up to the cent, which floats do not
pub fn money(cents: i64) -> String {
    let (dollars, cents) = (cents / 100, cents % 100);
    if dollars >= 1000 {
        format!("{},{:03}.{cents:02}", dollars / 1000, dollars % 1000)
    } else {
        format!("{dollars}.{cents:02}")
    }
}

/// The share of the amount in percent, rounded to the cent
pub fn percent_of(cents: i64, percent: i64) -> i64 {
    (cents * percent + 50) / 100
}

/// The items of an invoice, a line each: description, quantity, unit price
/// in cents; and what they come to
pub fn items_table(items: &[(&str, i64, i64)]) -> (Vec<Vec<String>>, i64) {
    let mut rows = vec![row(["Description", "Quantity", "Price", "Amount"])];
    rows.extend(items.iter().map(|i| vec![i.0.into(), i.1.to_string(), money(i.2), money(i.1 * i.2)]));
    (rows, items.iter().map(|i| i.1 * i.2).sum())
}
