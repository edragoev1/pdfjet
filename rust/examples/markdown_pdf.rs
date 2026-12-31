//! The Markdown of testdata/markdown drawn by the Rust engine as pdfjet.com's
//! Markdown to PDF draws it (the five fonts, the colors, Markdown's
//! draw_on_pages, the footer of each page): reads <folder>/cases.json and
//! writes each case's <name>.rs.pdf, or its error in <name>.rs.err, to be
//! compared with reference PDFs.
//!
//!   cargo run --release --example markdown_pdf <folder> <markdown folder> <images folder>

use pdfjet::font::{FontId, f, runes_of};
use pdfjet::markdown::{Markdown, detached};
use pdfjet::page::Page;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

/// The footer of pdfjet.com's tools
fn draw_footer(pdf: &mut Pdf, pages: &mut [Page], index: usize, font: FontId, tool: &str, number: usize, count: usize) {
    let (width, height) = (pages[index].width, pages[index].height);
    let y = f(height - 18.0);
    let mut link = TextLine::new(font, pdf.fonts[font].size, &format!("Made with pdfjet.com/{tool}"));
    link.set_font_size(9.0);
    link.set_text_color(0x6b7280);
    link.uri = format!("https://pdfjet.com/{tool}");
    link.set_location(36.0, y);
    let text = format!("{number} of {count}");
    let mut numbers = TextLine::new(font, pdf.fonts[font].size, &text);
    numbers.set_font_size(8.0);
    numbers.set_text_color(0x6b7280);
    let w = pdf.fonts[font].string_width(8.0, &runes_of(&text));
    numbers.set_location(f(f(width - 36.0) - w), y);
    let mut p = detached(pdf, pages, index);
    link.draw_on(&mut p);
    numbers.draw_on(&mut p);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = Path::new(&args[1]);
    let markdown_dir = Path::new(&args[2]);
    // The SVGs of the images, by their names under the images folder, as
    // the tool has the SVGs pasted in the text
    let images_dir = Path::new(&args[3]);
    let mut images = std::collections::HashMap::new();
    let mut folders = vec![images_dir.to_path_buf()];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "svg") {
                let name = path.strip_prefix(images_dir).unwrap().to_string_lossy().replace('\\', "/");
                images.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The fonts' folder: PDFJET_FONTS, or this repository's fonts
    let fonts_dir =
        std::env::var_os("PDFJET_FONTS").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("fonts"));
    let read = |family: &str, name: &str| -> Arc<[u8]> {
        std::fs::read(fonts_dir.join(format!("{family}/{family}-{name}.otf"))).unwrap().into()
    };
    let cases: Value = serde_json::from_slice(&std::fs::read(folder.join("cases.json")).unwrap()).unwrap();
    for c in cases.as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let file = c["file"].as_str().unwrap();
        let serif = c["serif"].as_bool().unwrap();
        let size = (c["size"][0].as_f64().unwrap(), c["size"][1].as_f64().unwrap());
        let mut pdf = Pdf::new(PdfOptions {
            create_date: Some("2026-01-01T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            compliance: Compliance::PdfUa1,
            ..Default::default()
        });
        pdf.set_title(name);
        pdf.set_language("en-US");
        let family = if serif { "IBMPlexSerif" } else { "IBMPlexSans" };
        let font_size = f(11.0);
        let mut font = |data: Arc<[u8]>, s: f64, kerned: bool| -> FontId {
            let id = pdf.add_font(data).unwrap();
            pdf.fonts[id].size = s;
            if kerned {
                pdf.fonts[id].set_kern_pairs(true);
            }
            id
        };
        let regular = font(read(family, "Regular"), font_size, true);
        let bold = font(read(family, "Bold"), font_size, true);
        let italic = font(read(family, "Italic"), font_size, true);
        let bold_italic = font(read(family, "BoldItalic"), font_size, true);
        let code = font(read("CascadiaMono", "Regular"), f(font_size * f(0.9)), false);
        let mut markdown = Markdown::new(&pdf.fonts, regular, bold, italic, bold_italic, code);
        markdown.set_heading_color(0x1f3a5f);
        markdown.set_link_color(0x0969da);
        markdown.set_check_color(0x1a7f37);
        markdown.set_images(images.clone());
        let text = std::fs::read_to_string(markdown_dir.join(file)).unwrap();
        let (mut pages, _) = markdown.draw_on_pages(&mut pdf, &text, size);
        let count = pages.len();
        for n in 0..count {
            draw_footer(&mut pdf, &mut pages, n, regular, "markdown-to-pdf", n + 1, count);
        }
        for page in pages {
            pdf.add_page(page);
        }
        match pdf.complete() {
            Ok(pieces) => std::fs::write(folder.join(format!("{name}.rs.pdf")), joined(pieces)).unwrap(),
            Err(e) => std::fs::write(folder.join(format!("{name}.rs.err")), e).unwrap(),
        }
    }
}
