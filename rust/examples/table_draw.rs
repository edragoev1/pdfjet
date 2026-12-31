//! A table, as PDFjet for Java's Table draws it, with the engine's own
//! Table: a title, then 90 rows of items under a styled header, shaded
//! every other row, one description long enough to wrap, the numbers on
//! the right and a total as the footer row, on as many pages as it takes;
//! a line of text under it on its last page. npm's test.mjs draws the same
//! with @pdfjet/core/draw's Table and Cell, and the two PDFs are the same,
//! their date and ID aside.
//!
//!   cargo run --example table_draw out.pdf

use std::path::Path;

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::font::FontId;
use pdfjet::page::TRANSPARENT;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::table::{Cell, CellAlignment, FOOTER, Table};
use pdfjet::text_line::TextLine;

const WORDS: [&str; 6] = ["Bolts", "Washers, steel", "Hinges", "Brackets, angled", "Screws, wood", "Rivets"];

/// The rows of the table, as test.mjs makes them
pub fn rows() -> Vec<[String; 4]> {
    let mut rows = vec![["Item".into(), "Description".into(), "Quantity".into(), "Price".into()]];
    let mut total = 0;
    for i in 0..90 {
        let (quantity, cents) = ((i * 7) % 13 + 1, ((i * 37) % 900 + 100) * 10 + i % 10);
        total += quantity * cents;
        let description = if i == 4 {
            "Brackets, angled, galvanized, for shelves and frames, in boxes of fifty".to_string()
        } else {
            WORDS[i % WORDS.len()].to_string()
        };
        let price = format!("{}.{:02}", cents / 100, cents % 100);
        rows.push([format!("Item {}", i + 1), description, quantity.to_string(), price]);
    }
    rows.push(["Total".into(), String::new(), String::new(), format!("{}.{:02}", total / 100, total % 100)]);
    rows
}

fn cell(font: FontId, text: &str, background: i64) -> Cell {
    let mut cell = Cell::new(font, 9.0, text.chars().map(|c| c as u32).collect());
    cell.line_breaks = true;
    cell.set_text_color(0);
    cell.set_background_color(background);
    cell.alignment = CellAlignment::Left;
    cell
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Items");
    pdf.set_language("en-US");
    let regular = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let semibold = pdf.add_font(fonts.face("IBMPlexSans-SemiBold").unwrap()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();

    let mut title = TextLine::new(semibold, 16.0, "Items");
    title.structure_type = "H1".into();
    title.set_location(50.0, 60.0);
    title.set_text_color(0);
    title.set_decoration_color(0);
    title.draw_on(&mut pdf.page(page));

    let all = rows();
    let last = all.len() - 1;
    let data: Vec<Vec<Cell>> = all
        .iter()
        .enumerate()
        .map(|(r, row)| {
            let shade = if r > 0 && r % 2 == 0 { 0xf0f0f0 } else { TRANSPARENT };
            let font = if r == last { semibold } else { regular };
            let mut cells: Vec<Cell> = row.iter().map(|t| cell(font, t, shade)).collect();
            if r == last {
                cells.iter_mut().for_each(|c| c.properties |= FOOTER);
            }
            cells
        })
        .collect();
    let mut table = Table::new(data);
    // The header in the font at 9 points, as the drawing API sizes it
    let before = std::mem::replace(&mut pdf.fonts[semibold].size, 9.0);
    table.set_header_row_style(&pdf.fonts, semibold, 0xffffff, 0x000080);
    pdf.fonts[semibold].size = before;
    table.auto_adjust_column_widths(&pdf.fonts);
    table.set_column_width(1, 200.0);
    table.right_align_numbers();
    table.set_cell_border_color(0xc0c0c0);
    table.set_location(50.0, 50.0);
    table.set_first_page_top_margin(90.0);
    table.set_bottom_margin(50.0);
    let first = pdf.pages.pop().unwrap();
    let mut pages = vec![first];
    let end = table.draw_on_pages_from(&mut pdf, &mut pages, 0, (612.0, 792.0)).unwrap();
    let mut pages = pages.into_iter();
    pdf.pages.extend(pages.next());
    let mut on = page;
    for p in pages {
        on = pdf.add_page(p);
    }
    let mut after = TextLine::new(regular, 9.0, "Prices in dollars, before tax.");
    after.set_location(50.0, end + 20.0);
    after.set_text_color(0);
    after.set_decoration_color(0);
    after.draw_on(&mut pdf.page(on));
    std::fs::write(&args[1], joined(pdf.complete().unwrap())).unwrap();
}
