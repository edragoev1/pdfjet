//! Barcodes, as PDFjet for Java's Barcode and QRCode draw them, with the engine's
//! own functions: an EAN-13, a UPC-A and a Code 128 with their digits under
//! them, a taller Code 128 in navy without them, and a QR code. npm's
//! test.mjs draws the same with @pdfjet/core/draw's Barcode and QRCode, and
//! the two PDFs are the same, their date and ID aside.
//!
//!   cargo run --example barcodes_draw out.pdf

use std::path::Path;

use pdfjet::barcode::{BAR_HEIGHT, Kind, digits_size, draw_linear, linear, linear_height};
use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::qrcode::{LEVEL_H, draw_qr_code_in};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Barcodes");
    pdf.set_language("en-US");
    let font = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();

    // (kind, text, x, y, module, bar height factor, digits, color)
    let codes = [
        (Kind::Ean13, "012345678901", 50.0, 50.0, 0.75, BAR_HEIGHT, true, 0),
        (Kind::UpcA, "01234567890", 250.0, 50.0, 1.0, BAR_HEIGHT, true, 0),
        (Kind::Code128, "PDFjet 9.2.7", 50.0, 200.0, 1.0, 40.0, true, 0),
        (Kind::Code128, "Hello, World!", 300.0, 200.0, 0.75, 80.0, false, 0x000080),
    ];
    for (kind, text, x, y, module, factor, with_digits, color) in codes {
        let code = linear(kind, text).unwrap();
        let h = module * factor;
        let digits = with_digits.then(|| (font, digits_size(kind, &code, module, &pdf.fonts[font])));
        let height = linear_height(&code, module, h, digits.map(|(font, size)| (&pdf.fonts[font], size)));
        assert!(height >= h);
        draw_linear(&mut pdf.page(page), &code, x, y, module, h, digits, color, text);
    }
    draw_qr_code_in(&mut pdf.page(page), "https://pdfjet.com", 50.0, 350.0, 3.0, "pdfjet.com", LEVEL_H, 0x000080)
        .unwrap();
    std::fs::write(&args[1], joined(pdf.complete().unwrap())).unwrap();
}
