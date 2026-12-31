//! TextFrame's skip: past what fits, as DrawOn with a
//! page goes, drawing nothing, so that the next DrawOn goes on from the same
//! place; measuring keeps the place, skipping does not.

use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;

fn frame(font: pdfjet::font::FontId, text: &str, width: f64, height: f64) -> TextFrame {
    let paragraphs = (0..2)
        .map(|_| {
            let mut p = Paragraph::new();
            p.add(TextLine::new(font, 12.0, text));
            p
        })
        .collect();
    let mut frame = TextFrame::new(paragraphs);
    frame.set_location(10.0, 10.0);
    frame.set_width(width);
    frame.set_height(height);
    frame
}

#[test]
fn skip_goes_on_as_draw_on_does() {
    let mut pdf = Pdf::new(PdfOptions::default());
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    let words = "Words of a column, a line of them, and more words after. ".repeat(12);
    let mut drawn = frame(font, &words, 150.0, 80.0);
    let mut skipped = frame(font, &words, 150.0, 80.0);
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut columns = 0;
    while drawn.has_more_text() {
        let mut p = detached(&mut pdf, &mut pages, 0);
        let fonts = p.fonts;
        let a = drawn.draw_on(fonts, Some(&mut p));
        let b = skipped.skip(&pdf.fonts);
        assert!((a.1 - b.1).abs() < 0.001);
        assert!((drawn.get_text_bottom() - skipped.get_text_bottom()).abs() < 0.001);
        assert_eq!(drawn.has_more_text(), skipped.has_more_text());
        columns += 1;
    }
    assert!(columns > 3, "the text in {columns} columns");
    // Measuring keeps the place; skipping does not
    let mut measured = frame(font, "one two three", 300.0, 100.0);
    measured.draw_on(&pdf.fonts, None);
    assert!(measured.has_more_text());
    measured.skip(&pdf.fonts);
    assert!(!measured.has_more_text());
}
