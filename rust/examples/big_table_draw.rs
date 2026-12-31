//! A BigTable drawn with the engine's own objects, as Example_51 of PDFjet
//! for Java sets it, with shading, numbers on the right, a first page with a
//! title above the table and "Page n of N" at the foot of each: npm's test.mjs
//! draws it with @pdfjet/core/draw's BigTable, and the two PDFs are the
//! same, their date and ID aside.
//!
//!   cargo run --example big_table_draw table.json out.pdf [narrow]
//!
//! With "narrow", the columns' widths in percent, narrow enough for long
//! fields to wrap, onto pages the footer's count counts.
//!
//! table.json: { "header": [...], "rows": [[...], ...] }

use std::path::Path;

use pdfjet::big_table::BigTable;
use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;
use serde_json::Value;

fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data: Value = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let fonts = BuiltinFonts::from_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts")).unwrap();

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Electric vehicles");
    pdf.set_language("en-US");
    let f1 = pdf.add_font(fonts.face("IBMPlexSans-SemiBold").unwrap()).unwrap();
    let f2 = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let first = pdf.new_page(612.0, 792.0).unwrap();
    let mut title = TextLine::new(f1, 16.0, "Electric vehicles");
    title.structure_type = "H1".into();
    title.set_location(20.0, 40.0);
    title.set_text_color(0);
    title.set_decoration_color(0);
    title.draw_on(&mut pdf.page(first));

    pdf.fonts[f1].size = 9.0;
    pdf.fonts[f2].size = 8.0;
    let rows: Vec<Vec<String>> = data["rows"].as_array().unwrap().iter().map(strings).collect();
    let mut table = BigTable::new(f1, f2, (612.0, 792.0));
    table.set_table_rows(strings(&data["header"]), rows);
    table.set_vertical_padding(2.0);
    table.set_shading_color(0xf0f0f0);
    table.right_align_numbers();
    if args.get(3).is_some_and(|a| a == "narrow") {
        table.set_column_widths_in_percent(&[12.0, 6.0, 10.0, 5.0, 8.0, 6.0, 12.0, 6.0, 8.0]);
    }
    table.set_location(20.0, 20.0);
    table.set_bottom_margin(30.0);
    table.set_first_page(first, 60.0);
    let ascent = pdf.fonts[f2].get_ascent(8.0);
    table.set_on_page(move |p, number, pages| {
        let mut footer = TextLine::new(f2, 8.0, &format!("Page {number} of {pages}"));
        footer.set_text_color(0);
        footer.set_decoration_color(0);
        footer.draw_as_footer(p, ascent);
    });
    table.complete(&mut pdf).unwrap();
    std::fs::write(&args[2], joined(pdf.complete().unwrap())).unwrap();
}
