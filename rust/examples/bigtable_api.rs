//! Test tables drawn by the Rust engine's
//! BigTable, as pdfjet.com's CSV to PDF uses it (its setters, a footer on
//! each page by set_on_page, a first page with text above the table):
//! reads <folder>/cases.json and writes each case's <name>.rs.pdf, or its
//! error in <name>.rs.err, to be compared with reference PDFs.
//!
//!   cargo run --release --example bigtable_api <folder>

use pdfjet::big_table::BigTable;
use pdfjet::font::{FontId, f, runes_of};
use pdfjet::page::PageRef;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(num).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

/// The footer of pdfjet.com's tools, with "Page n of N"
fn draw_footer(p: &mut PageRef, font: FontId, number: usize, pages: usize) {
    let y = f(p.page.height - 18.0);
    let mut link = TextLine::new(font, p.fonts[font].size, "Made with pdfjet.com/csv-to-pdf");
    link.set_font_size(9.0);
    link.set_text_color(0x6b7280);
    link.uri = "https://pdfjet.com/csv-to-pdf".into();
    link.set_location(36.0, y);
    link.draw_on(p);
    let text = format!("Page {number} of {pages}");
    let mut count = TextLine::new(font, p.fonts[font].size, &text);
    count.set_font_size(8.0);
    count.set_text_color(0x6b7280);
    let w = p.fonts[font].string_width(8.0, &runes_of(&text));
    count.set_location(f(f(p.page.width - 36.0) - w), y);
    count.draw_on(p);
}

fn draw(
    c: &Value,
    regular_bytes: &Arc<[u8]>,
    bold_bytes: &Arc<[u8]>,
    mono_bytes: &Arc<[u8]>,
) -> Result<Vec<u8>, String> {
    let name = c["name"].as_str().unwrap();
    let size = (num(&c["size"][0]), num(&c["size"][1]));
    let mut pdf = Pdf::new(PdfOptions {
        create_date: Some("2026-01-01T00:00:00Z".into()),
        uuid: Some("0".repeat(32)),
        compliance: Compliance::PdfUa1,
        ..Default::default()
    });
    pdf.set_title(name);
    pdf.set_language("en");
    let bold = pdf.add_font(bold_bytes.clone())?;
    pdf.fonts[bold].set_kern_pairs(true);
    let regular = pdf.add_font(regular_bytes.clone())?;
    pdf.fonts[regular].set_kern_pairs(true);
    pdf.fonts[bold].size = f(num(&c["fontSize"]));
    pdf.fonts[regular].size = f(num(&c["fontSize"]));
    let mut mono = None;
    if c["fallback"].as_bool().unwrap_or(false) {
        let m = pdf.add_font(mono_bytes.clone())?;
        pdf.fonts[m].set_kern_pairs(true);
        pdf.fonts[m].size = f(num(&c["fontSize"]));
        mono = Some(m);
    }
    let rows: Vec<Vec<String>> = c["rows"].as_array().unwrap().iter().map(strings).collect();
    let mut table = BigTable::new(bold, regular, size);
    table.set_table_rows(strings(&c["header"]), rows);
    if c["fieldsFit"].as_bool().unwrap_or(false) {
        table.set_fields_fit();
    }
    if !c["columnWidths"].is_null() {
        table.set_column_widths(&nums(&c["columnWidths"]));
    }
    if !c["percents"].is_null() {
        table.set_column_widths_in_percent(&nums(&c["percents"]));
    }
    if let Some(p) = c["padding"].as_f64() {
        table.set_padding(p);
    }
    if let Some(p) = c["verticalPadding"].as_f64() {
        table.set_vertical_padding(p);
    }
    if let Some(color) = c["headerColor"].as_i64() {
        table.set_header_color(color);
    }
    if let Some(color) = c["borderColor"].as_i64() {
        table.set_border_color(color);
    }
    if let Some(color) = c["shadingColor"].as_i64() {
        table.set_shading_color(color);
    }
    if c["rightAlignNumbers"].as_bool().unwrap_or(false) {
        table.right_align_numbers();
    }
    if mono.is_some() {
        table.set_fallback_fonts(mono, mono);
    }
    let location = (num(&c["location"][0]), num(&c["location"][1]));
    table.set_location(location.0, location.1);
    if let Some(m) = c["bottomMargin"].as_f64() {
        table.set_bottom_margin(m);
    }
    if let Some(first) = c["firstPage"].as_object() {
        let page = pdf.new_page(size.0, size.1)?;
        let mut title = TextLine::new(bold, pdf.fonts[bold].size, first["text"].as_str().unwrap());
        title.set_font_size(14.0);
        title.set_location(location.0, location.1 + 14.0);
        title.draw_on(&mut pdf.page(page));
        table.set_first_page(page, num(&first["y"]));
    }
    if c["onPage"].as_bool().unwrap_or(false) {
        table.set_on_page(move |p, number, pages| draw_footer(p, regular, number, pages));
    }
    table.complete(&mut pdf)?;
    if table.get_pages().is_empty() {
        return Err("no pages".into());
    }
    pdf.complete().map(joined)
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let folder = Path::new(&folder);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The fonts' folder: PDFJET_FONTS, or this repository's fonts
    let fonts_dir =
        std::env::var_os("PDFJET_FONTS").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("fonts"));
    let read = |family: &str, name: &str| -> Arc<[u8]> {
        std::fs::read(fonts_dir.join(format!("{family}/{family}-{name}.otf"))).unwrap().into()
    };
    let (regular, bold, mono) =
        (read("IBMPlexSans", "Regular"), read("IBMPlexSans", "SemiBold"), read("CascadiaMono", "Regular"));
    let cases: Value = serde_json::from_slice(&std::fs::read(folder.join("cases.json")).unwrap()).unwrap();
    for c in cases.as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        match draw(c, &regular, &bold, &mono) {
            Ok(bytes) => std::fs::write(folder.join(format!("{name}.rs.pdf")), bytes).unwrap(),
            Err(e) => std::fs::write(folder.join(format!("{name}.rs.err")), e).unwrap(),
        }
    }
}
