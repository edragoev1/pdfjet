//! The text of an SVG image of a Markdown document in the document's fonts,
//! in the style it asks for, as PDFjet's Go draws it (markdown.go's
//! setMarkdownFonts): its italic, bold italic and monospace text in the
//! italic, bold italic and code fonts, not all of it in the regular and bold
//! ones (pdfjet-worker's markdown_pdf.sh, 13 December 2026).

use pdfjet::markdown::Markdown;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions};
use std::collections::HashMap;
use std::sync::Arc;

#[test]
fn an_svg_of_markdown_draws_its_text_in_the_style_it_asks_for() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_title("SVG text in the Markdown's fonts");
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
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="60">
  <text x="10" y="30" font-size="12">upright <tspan font-weight="bold">bold</tspan>
    <tspan font-style="italic">italic</tspan>
    <tspan font-style="italic" font-weight="bold">both</tspan>
    <tspan font-family="monospace">code</tspan></text>
</svg>"#;
    let mut markdown = Markdown::new(&pdf.fonts, fonts[0], fonts[1], fonts[2], fonts[3], fonts[4]);
    markdown.set_images(HashMap::from([("text.svg".to_string(), svg.to_vec())]));
    let (pages, _) = markdown.draw_on_pages(&mut pdf, "![The styles](text.svg)\n", (612.0, 792.0));
    assert_eq!(pages.len(), 1);
    // The only text of the document is the SVG's: each font drew some of it
    let names = ["regular", "bold", "italic", "bold italic", "code"];
    for (font, name) in fonts.iter().zip(names) {
        // Glyph 0, .notdef, is in every font's subset: the glyphs after it
        let used = pdf.fonts[*font].program.borrow().used.iter().skip(1).filter(|&&u| u == 1).count();
        assert!(used > 0, "the {name} font drew none of the SVG's text");
    }
}
