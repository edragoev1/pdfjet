//! Check boxes and radio buttons, as PDFjet for Java's CheckBox and RadioButton
//! draw them, with the engine's own. npm's test.mjs draws the same with
//! @pdfjet/core/draw's, and the two PDFs are the same, their date and ID
//! aside.
//!
//!   cargo run --example buttons_draw out.pdf

use std::path::Path;

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::check_box::{CheckBox, Mark};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::radio_button::RadioButton;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Buttons");
    pdf.set_language("en-US");
    let font = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let id = pdf.new_page(612.0, 792.0).unwrap();
    let mut page = pdf.page(id);

    let mut java = CheckBox::new(font, 12.0, "Java");
    java.set_location(50.0, 50.0);
    java.check(Mark::Check);
    java.set_checkmark_color(0x0000ff);
    java.draw_on(&mut page);

    let mut go = CheckBox::new(font, 18.0, "Go");
    go.set_location(50.0, 75.0);
    go.check(Mark::X);
    go.set_border_color(0x4d4d4d);
    go.draw_on(&mut page);

    let mut site = CheckBox::new(font, 12.0, "pdfjet.com");
    site.set_location(50.0, 110.0);
    site.set_uri_action("https://pdfjet.com");
    site.set_alt_description("The site");
    site.set_actual_text("The site");
    site.draw_on(&mut page);

    // With no label it is decoration, which a screen reader skips
    let mut bare = CheckBox::new(font, 12.0, "");
    bare.set_location(50.0, 135.0);
    bare.draw_on(&mut page);

    for (text, y, selected) in [("Yes", 160.0, true), ("No", 185.0, false)] {
        let mut button = RadioButton::new(font, 11.0, text);
        button.set_location(50.0, y);
        button.select(selected);
        button.draw_on(&mut page);
    }
    std::fs::write(&args[1], joined(pdf.complete().unwrap())).unwrap();
}
