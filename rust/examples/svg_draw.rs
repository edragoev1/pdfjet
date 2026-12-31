//! SVGs, as PDFjet for Java's SVGImage draws them, with the engine's own
//! SvgImage: a chart with text, a logo scaled by 2, and shapes drawn twice,
//! once at half the size; their text in Plex Sans and its bold. npm's
//! test.mjs draws the same with @pdfjet/core/draw's SVGImage, and the two
//! PDFs are the same, their date and ID aside.
//!
//!   cargo run --example svg_draw chart.svg logo.svg shapes.svg out.pdf

use std::path::Path;

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_image::{SvgImage, decode_svg};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize| SvgImage::new_with_text(&decode_svg(&std::fs::read(&args[i]).unwrap()).unwrap()).unwrap();
    let (chart, logo, shapes) = (read(1), read(2), read(3));
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("SVG images");
    pdf.set_language("en-US");
    let page = pdf.new_page(612.0, 792.0).unwrap();
    // The fonts as the drawing API adds them: at the first SVG with text
    let regular = pdf.add_font(fonts.face("IBMPlexSans-Regular").unwrap()).unwrap();
    let bold = pdf.add_font(fonts.face("IBMPlexSans-Bold").unwrap()).unwrap();
    let draws = [
        (&chart, 1.0, 50.0, 50.0, "A bar chart"),
        (&logo, 2.0, 50.0, 400.0, "Acme Consulting"),
        (&shapes, 1.0, 350.0, 400.0, "Shapes"),
        (&shapes, 0.5, 350.0, 600.0, "Shapes, smaller"),
    ];
    for (svg, scale, x, y, alt) in draws {
        let mut svg = svg.deep_clone();
        if scale != 1.0 {
            svg.scale_by(scale);
        }
        svg.set_location(x, y);
        draw_svg_on(&mut pdf.page(page), &svg, alt, "en-US", Some(regular), Some(bold)).unwrap();
    }
    std::fs::write(&args[4], joined(pdf.complete().unwrap())).unwrap();
}
