//! A certificate, Example_60 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_60
mod office;
use office::{GRAY, INK, MARGIN, SELLER, font, rule};
use pdfjet::font::f;
use pdfjet::page::color_to_rgb;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::rect::draw_rect_on;
use pdfjet::text_block::{Alignment, TextBlock};
use pdfjet::text_line::TextLine;

const TITLE: &str = "Certificate of completion";
const DATE: &str = "November 14, 2026";
const NAVY: i64 = 0x1d3557;
const WIDTH: f64 = 792.0;
const HEIGHT: f64 = 612.0;
const INNER: f64 = WIDTH - 2.0 * MARGIN;

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title(TITLE);
    pdf.set_author(SELLER);
    pdf.set_language("en-CA");
    let sans = font(&mut pdf, "IBMPlexSans", "SemiBold");
    let serif = font(&mut pdf, "IBMPlexSerif", "Regular");
    let serif_bold = font(&mut pdf, "IBMPlexSerif", "SemiBold");
    let serif_italic = font(&mut pdf, "IBMPlexSerif", "Italic");

    // One certificate; for a class, a page each from the list of names
    let id = pdf.new_page(WIDTH, HEIGHT).unwrap();
    let mut page = pdf.page(id);
    for y in [MARGIN, HEIGHT - MARGIN - 16.0] {
        draw_rect_on(&mut page, MARGIN, y, INNER, 16.0, 0.0, Some(color_to_rgb(NAVY)), None, 0.0);
    }
    // Each centered on the page; the title is its heading
    for (font, size, text, color, y, tag) in [
        (sans, 13.0, SELLER, GRAY, 112.0, "P"),
        (serif_bold, 38.0, TITLE, NAVY, 170.0, "H1"),
        (serif_italic, 15.0, "This certifies that", INK, 214.0, "P"),
        (serif_bold, 30.0, "Robin Brook", INK, 264.0, "P"),
    ] {
        let mut line = TextLine::new(font, size, text);
        line.set_text_color(color);
        line.structure_type = tag.into();
        line.set_location(f(WIDTH - line.get_width(page.fonts)) / 2.0, y);
        line.draw_on(&mut page);
    }
    let half = f(f(0.6) * INNER) / 2.0;
    rule(&mut page, WIDTH / 2.0 - half, WIDTH / 2.0 + half, 286.0, INK, 0.75);

    // What was completed, in a column of seven tenths of the page
    let column = f(f(0.7) * INNER);
    let mut what = TextBlock::new(
        serif,
        14.0,
        &format!(
            "has completed Design with PDF, a hands-on workshop of one day, on {DATE}, in Port Elgin, Ontario: \
             layouts that print the same everywhere, fillable forms, and accessible PDF."
        ),
    );
    what.set_text_color(INK);
    what.set_line_spacing(1.15);
    what.alignment = Alignment::Center;
    what.set_location(WIDTH / 2.0 - column / 2.0, 306.0);
    what.set_size(column, 0.0);
    let y = f(what.draw_on(&mut page).1 + 64.0);

    // The signature and the date, each under its line, in the two halves
    let width = f(f(0.35) * INNER);
    for (start, caption) in [(0.1, "Alex Morgan, instructor"), (0.55, DATE)] {
        let x = f(MARGIN + f(f(start) * INNER));
        rule(&mut page, x, x + width, y, INK, 0.75);
        let mut line = TextLine::new(serif, 11.0, caption);
        line.set_text_color(GRAY);
        line.set_location(x + f(width - line.get_width(page.fonts)) / 2.0, y + 22.0);
        line.draw_on(&mut page);
    }
    std::fs::write("Example_60.pdf", joined(pdf.complete().unwrap())).unwrap();
}
