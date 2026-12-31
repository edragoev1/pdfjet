//! Test tables drawn by the Rust engine, on as
//! many pages as they take, as Markdown to PDF draws them: reads
//! <folder>/cases.json, writes each case's <name>.rs.pdf, or its error in
//! <name>.rs.err, and the heights it measured, as the bits of each,
//! in heights.rs.txt, to be compared with reference PDFs.
//!
//!   cargo run --release --example table_pages <folder>

use pdfjet::font::{FontId, f};
use pdfjet::page::Page;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::table::{Cell, CellAlignment, Side, Table};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

const CHECK_MARK: char = '✓';
const CHECK_COLOR: i64 = 0x1a7f37;
const HEADER_BACKGROUND: i64 = 0xf0f2f5;

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

/// The table of the case's rows, as Markdown to PDF makes it
fn make_table(pdf: &Pdf, t: &Value, regular: FontId, bold: FontId, width: f64) -> Table {
    let fonts = &pdf.fonts;
    let rows: Vec<Vec<Cell>> = t["rows"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(r, cells)| {
            cells
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(c, text)| {
                    let text = text.as_str().unwrap();
                    let font = if r == 0 { bold } else { regular };
                    let mut cell = Cell::new(font, fonts[font].size, text.chars().map(|c| c as u32).collect());
                    cell.border_width = 0.5;
                    cell.line_breaks = true;
                    cell.alignment = match t["alignments"][c].as_str().unwrap() {
                        "right" => CellAlignment::Right,
                        "center" => CellAlignment::Center,
                        _ => CellAlignment::Left,
                    };
                    let rise =
                        f(fonts[regular].get_ascent(fonts[regular].size) - fonts[font].get_ascent(fonts[font].size));
                    cell.set_padding(Side::Top, f(2.0 + rise.max(0.0)));
                    if r > 0 && text.starts_with(CHECK_MARK) {
                        cell.set_text_color(CHECK_COLOR);
                    }
                    cell
                })
                .collect()
        })
        .collect();
    let mut table = Table::new(rows);
    table.set_header_row_style(fonts, bold, 0x000000, HEADER_BACKGROUND);
    table.set_cell_border_color(0xc8ccd2);
    table.auto_adjust_column_widths(fonts);
    if t["full"].as_bool().unwrap_or(false) || table.get_width() > width {
        table.fit_to_width(width);
    }
    if let Some(cw) = t["columnWidth"].as_array() {
        table.set_column_width(cw[0].as_u64().unwrap() as usize, num(&cw[1]));
    }
    if t["rightAlignNumbers"].as_bool().unwrap_or(false) {
        table.right_align_numbers();
    }
    table
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let folder = Path::new(&folder);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The fonts' folder: PDFJET_FONTS, or this repository's fonts
    let fonts_dir =
        std::env::var_os("PDFJET_FONTS").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("fonts"));
    let plex = |name: &str| -> Arc<[u8]> {
        std::fs::read(fonts_dir.join(format!("IBMPlexSans/IBMPlexSans-{name}.otf"))).unwrap().into()
    };
    let (regular_bytes, bold_bytes) = (plex("Regular"), plex("Bold"));
    let cases: Value = serde_json::from_slice(&std::fs::read(folder.join("cases.json")).unwrap()).unwrap();
    let mut heights = Vec::new();
    for c in cases.as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let mode = c["mode"].as_str().unwrap();
        let size = (num(&c["size"][0]), num(&c["size"][1]));
        let mut pdf = Pdf::new(PdfOptions {
            create_date: Some("2026-01-01T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            compliance: Compliance::PdfUa1,
            ..Default::default()
        });
        pdf.set_title(name);
        let regular = pdf.add_font(regular_bytes.clone()).unwrap();
        pdf.fonts[regular].set_kern_pairs(true);
        let bold = pdf.add_font(bold_bytes.clone()).unwrap();
        pdf.fonts[bold].set_kern_pairs(true);
        pdf.fonts[regular].size = num(&c["fontSize"]);
        pdf.fonts[bold].size = num(&c["fontSize"]);
        let mut pages: Vec<Page> = Vec::new();
        let mut y = 0.0;
        for t in c["tables"].as_array().unwrap() {
            let mut table = make_table(&pdf, t, regular, bold, t["fitWidth"].as_f64().unwrap_or(1000.0));
            let total = table.get_total_height(&pdf.fonts);
            heights.push(format!(
                "{name} total {:x} header {:x} width {:x} column0 {:x}",
                total.to_bits(),
                table.wrapped_header_height.to_bits(),
                table.get_width().to_bits(),
                table.get_column_width(0).to_bits()
            ));
            table.set_location(num(&t["location"][0]), num(&t["location"][1]));
            table.set_bottom_margin(t["bottomMargin"].as_f64().unwrap_or(0.0));
            match mode {
                "on" => {
                    let page = pdf.new_page(size.0, size.1).unwrap();
                    table.draw_on(&mut pdf.page(page));
                }
                "pages" => pages.extend(table.draw_on_pages(&mut pdf, size).unwrap()),
                _ => {
                    if pages.is_empty() {
                        pages.push(Page::new(size.0, size.1).unwrap());
                    }
                    let top = match t["firstTop"].as_f64() {
                        Some(top) => top,
                        None => f(y + num(&t["gap"])),
                    };
                    table.set_first_page_top_margin(top);
                    let first = pages.len() - 1;
                    y = table.draw_on_pages_from(&mut pdf, &mut pages, first, size).unwrap();
                    heights.push(format!("{name} lastY {:x} pages {}", y.to_bits(), pages.len()));
                }
            }
        }
        for page in pages {
            pdf.add_page(page);
        }
        match pdf.complete() {
            Ok(pieces) => std::fs::write(folder.join(format!("{name}.rs.pdf")), joined(pieces)).unwrap(),
            Err(e) => std::fs::write(folder.join(format!("{name}.rs.err")), e).unwrap(),
        }
    }
    std::fs::write(folder.join("heights.rs.txt"), format!("{}\n", heights.join("\n"))).unwrap();
}
