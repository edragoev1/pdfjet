//! The SVGs of testdata/svg_text.json read with their text and drawn as
//! pdfjet.com's Markdown to PDF draws them, to be compared with reference
//! PDFs:
//!
//!     cargo run --release --example svg_text -- <fonts folder> <svg_text.json> <out folder>
//!
//! Each SVG makes <name>.rs.pdf, or <name>.rs.err with the words of its
//! refusal.

use pdfjet::font::f;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_with_fonts;
use pdfjet::svg_image::SvgImage;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("usage: svg_text <fonts folder> <svg_text.json> <out folder>");
        std::process::exit(2);
    }
    let read = |name: &str| -> Arc<[u8]> {
        std::fs::read(format!("{}/IBMPlexSans/{name}.otf", args[0])).expect("the font").into()
    };
    let (regular, bold) = (read("IBMPlexSans-Regular"), read("IBMPlexSans-Bold"));
    let cases: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&std::fs::read(&args[1]).expect("the cases")).expect("JSON");
    for (name, svg) in &cases {
        let out = match draw(svg.as_str().unwrap(), name, &regular, &bold) {
            Ok(bytes) => (format!("{}/{name}.rs.pdf", args[2]), bytes),
            Err(e) => (format!("{}/{name}.rs.err", args[2]), e.into_bytes()),
        };
        std::fs::write(&out.0, &out.1).expect("written");
    }
}

fn draw(text: &str, name: &str, regular: &Arc<[u8]>, bold: &Arc<[u8]>) -> Result<Vec<u8>, String> {
    let mut pdf = Pdf::new(PdfOptions {
        create_date: Some("2026-01-01T00:00:00Z".into()),
        uuid: Some("0".repeat(32)),
        compliance: Compliance::PdfUa1,
        ..PdfOptions::default()
    });
    let r = pdf.add_font(regular.clone())?;
    pdf.fonts[r].set_kern_pairs(true);
    pdf.fonts[r].size = 11.0;
    let b = pdf.add_font(bold.clone())?;
    pdf.fonts[b].set_kern_pairs(true);
    pdf.fonts[b].size = 11.0;
    pdf.set_title(&format!("SVG {name}"));
    let page = pdf.new_page(612.0, 792.0)?;
    let mut svg = SvgImage::new_with_text(text)?;
    let (w, h) = (svg.width(), svg.height());
    if w > 0.0 && h > 0.0 {
        svg.scale_by(f(468.0 / w).min(f(648.0 / h)).min(1.0));
    }
    // Drawn twice, the second time placed again
    let alt = format!("The {name} image");
    svg.set_location(72.0, 72.0);
    draw_svg_with_fonts(&mut pdf, page, &svg, &alt, r, b)?;
    svg.set_location(72.0, 420.0);
    draw_svg_with_fonts(&mut pdf, page, &svg, &alt, r, b)?;
    Ok(joined(pdf.complete()?))
}
