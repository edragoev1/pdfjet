//! Example_01 of PDFjet for Java, with the engine's own objects: a heading,
//! three text blocks (English, Greek, Bulgarian), keywords of the first in
//! colors of their own, and a small square. npm's
//! test.mjs draws it with @pdfjet/core/draw, the classes of TypeScript, and
//! the two PDFs are the same, their date and ID aside.
//!
//!   cargo run --example example_01 english.txt greek.txt bulgarian.txt out.pdf

use std::collections::HashMap;
use std::path::Path;

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::page::TRANSPARENT;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::rect::draw_rect_on;
use pdfjet::text_block::TextBlock;
use pdfjet::text_line::TextLine;

const BLUE: i64 = 0x0000ff;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize| std::fs::read_to_string(&args[i]).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Document containing English, Greek and Bulgarian text blocks.");
    pdf.set_language("en-US");
    let font = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();

    let mut heading = TextLine::new(font, 12.0, "English, Greek and Bulgarian Text");
    heading.structure_type = "H1".into();
    heading.set_font_size(18.0);
    heading.set_location(50.0, 36.0);
    heading.set_text_color(0);
    heading.set_decoration_color(0);
    heading.draw_on(&mut pdf.page(page));

    let block = |text: &str, x: f64, y: f64| {
        let mut b = TextBlock::new(font, 12.0, text);
        b.set_location(x, y);
        b.set_size(473.0, 0.0);
        b.set_padding(10.0);
        b.set_text_color(0);
        b.set_border_color(TRANSPARENT);
        b
    };
    let mut english = block(&read(1), 50.0, 50.0);
    english.set_border_color(BLUE);
    english.set_highlight_colors(HashMap::from([
        ("Everyone".to_string(), 0x8b0000),
        ("Pay".to_string(), 0x006400),
        ("Freedom".to_string(), BLUE),
    ]));
    let (x, y) = english.draw_on(&mut pdf.page(page));

    draw_rect_on(&mut pdf.page(page), x, y, 30.0, 30.0, 0.0, None, Some([0.0, 0.0, 1.0]), 0.5);

    let mut greek = block(&read(2), 50.0, y + 30.0);
    greek.language = "el".into();
    let (_, y) = greek.draw_on(&mut pdf.page(page));

    let mut bulgarian = block(&read(3), 50.0, y + 30.0);
    bulgarian.language = "bg".into();
    bulgarian.set_border_color(BLUE);
    bulgarian.set_corner_radius(10.0);
    bulgarian.underline = true;
    bulgarian.draw_on(&mut pdf.page(page));

    std::fs::write(&args[4], joined(pdf.complete().unwrap())).unwrap();
}
