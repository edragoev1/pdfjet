//! A page the list goes on from is left outside it: a footer drawn there
//! afterwards is not in the list (PDF/UA-1, 7.2-19: md2pdf's footer was a P
//! inside the L, 17 December 2026).

use pdfjet::markdown::Markdown;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions};
use std::sync::Arc;

#[test]
fn a_page_the_list_goes_on_from_is_left_outside_it() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_title("A list over pages");
    pdf.set_language("en-US");
    let root = env!("CARGO_MANIFEST_DIR");
    let mut font = |family: &str, name: &str| {
        let data: Arc<[u8]> = std::fs::read(format!("{root}/fonts/{family}/{family}-{name}.otf")).unwrap().into();
        pdf.add_font(data).unwrap()
    };
    let fonts = [
        font("IBMPlexSans", "Regular"),
        font("IBMPlexSans", "Bold"),
        font("IBMPlexSans", "Italic"),
        font("IBMPlexSans", "BoldItalic"),
        font("CascadiaMono", "Regular"),
    ];
    let text: String = (0..80).map(|i| format!("- item {i}\n")).collect();
    let mut markdown = Markdown::new(&pdf.fonts, fonts[0], fonts[1], fonts[2], fonts[3], fonts[4]);
    let (pages, _) = markdown.draw_on_pages(&mut pdf, &text, (612.0, 792.0));
    assert!(pages.len() >= 2, "{} pages", pages.len());
    for (i, page) in pages.iter().enumerate() {
        assert!(page.struct_parent.is_none(), "page {} is still inside a structure element", i + 1);
    }
}
