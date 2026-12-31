//! A U+3000 IDEOGRAPHIC SPACE where two joined text lines of Korean, or of
//! Latin, meet keeps them apart, as a space does: the text splits into words
//! there. A joined text line of only U+3000, which has no word, does not stop
//! the frame (an index out of range panic in Go's joinedWidth).

use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_line::TextLine;

fn font_bytes() -> Arc<[u8]> {
    std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"))).unwrap().into()
}

/// The paragraph of the texts, one joined to the text before it when it
/// starts with "+"
fn paragraph(font: pdfjet::font::FontId, texts: &[&str]) -> Paragraph {
    let mut p = Paragraph::new();
    for text in texts {
        match text.strip_prefix('+') {
            Some(joined) => p.add_joined(TextLine::new(font, 12.0, joined)),
            None => p.add(TextLine::new(font, 12.0, text)),
        }
    }
    p
}

/// The content of a page with the texts drawn in a frame of the width
fn draw_joined(width: f64, texts: &[&str]) -> Vec<u8> {
    let mut pdf = Pdf::new(PdfOptions::default());
    let font = pdf.add_font(font_bytes()).unwrap();
    let mut frame = pdfjet::text_frame::TextFrame::new(vec![paragraph(font, texts)]);
    frame.set_location(10.0, 10.0);
    frame.set_width(width);
    frame.set_height(500.0);
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    {
        let mut p = detached(&mut pdf, &mut pages, 0);
        let fonts = p.fonts;
        frame.draw_on(fonts, Some(&mut p));
    }
    pages[0].buf.clone()
}

#[test]
fn an_ideographic_space_where_they_meet_keeps_joined_text_lines_apart() {
    for [a, b] in [["\u{c548}\u{b155}", "\u{c138}\u{acc4}"], ["one", "two"]] {
        let apart = draw_joined(300.0, &[a, b]);
        let ends = format!("{a}\u{3000}");
        let starts = format!("+\u{3000}{b}");
        let joined = format!("+{b}");
        for texts in [[ends.as_str(), joined.as_str()], [a, starts.as_str()]] {
            let got = draw_joined(300.0, &texts);
            assert!(
                got == apart,
                "{texts:?} drawn as\n{}\nnot as\n{}",
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(&apart)
            );
        }
    }
    // A joined text line of only U+3000: no word, and no panic
    draw_joined(300.0, &["\u{c548}\u{b155}", "+\u{3000}", "+\u{c138}\u{acc4}"]);
}

/// A next text line of only spaces and U+3000 has no word: the space after
/// the line before it does not move to it
#[test]
fn no_space_moves_to_a_text_line_of_ideographic_spaces() {
    let mut pdf = Pdf::new(PdfOptions::default());
    let font = pdf.add_font(font_bytes()).unwrap();
    for next in [" ", "\u{3000}", " \u{3000} "] {
        let mut p = Paragraph::new();
        let mut line = TextLine::new(font, 12.0, "one");
        line.underline = true;
        p.add(line);
        p.add(TextLine::new(font, 12.0, next));
        assert!(!p.space_moves_to_next(&pdf.fonts, 0), "the space moves to {next:?}");
    }
}
