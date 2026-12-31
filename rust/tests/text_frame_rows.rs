//! A larger word makes its own row taller, not the rows after it (6
//! December 2026: a 24 pt word in 11 pt text left an empty line's room
//! under its row): its row and the row after it are whole lines of the
//! grid apart, the rows after that one line.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;

#[test]
fn a_larger_word_makes_only_its_own_row_taller() {
    let mut pdf = Pdf::new(PdfOptions::default());
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    let mut text = Paragraph::new();
    text.add(TextLine::new(font, 11.0, "Some words of text before the "));
    text.add_joined(TextLine::new(font, 24.0, "BIG"));
    text.add_joined(TextLine::new(
        font,
        11.0,
        " word, and many more words after it, so that the paragraph wraps into several rows of text in a narrow frame.",
    ));
    let mut frame = TextFrame::new(vec![text]);
    frame.set_location(10.0, 100.0);
    frame.set_width(160.0);
    frame.set_height(600.0);
    let rows: Rc<RefCell<Vec<f64>>> = Rc::default();
    let into = rows.clone();
    frame.set_listener(Some(Box::new(move |_, _, y, _| {
        let mut r = into.borrow_mut();
        if r.last() != Some(&y) {
            r.push(y);
        }
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    {
        let mut p = detached(&mut pdf, &mut pages, 0);
        let fonts = p.fonts;
        frame.draw_on(fonts, Some(&mut p));
    }
    let rows = rows.borrow();
    assert!(rows.len() >= 5, "{} rows", rows.len());
    let f = &pdf.fonts[font];
    let advance = f.get_body_height(11.0) + f.get_line_gap(11.0);
    // The word on the second row: that row lowered for it by whole lines of
    // the grid, the third under it by whole lines, the rest one line apart
    let lowered = (rows[1] - rows[0]) / advance;
    assert!(lowered > 1.99 && (lowered - lowered.round()).abs() < 0.002, "lowered {lowered}: {rows:?}");
    let under = (rows[2] - rows[1]) / advance;
    assert!(under > 0.99 && (under - under.round()).abs() < 0.002, "under {under}: {rows:?}");
    for i in 3..rows.len() {
        assert!(
            (rows[i] - rows[i - 1] - advance).abs() < 0.02,
            "rows {} and {i} {} apart, want {advance}",
            i - 1,
            rows[i] - rows[i - 1]
        );
    }
}
