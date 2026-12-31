//! TextFrame's listener: told of each
//! piece drawn with its source, of a list's label with none, and never of
//! measuring.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::{Paragraph, ParagraphAlignment};
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;

type Drawn = Rc<RefCell<Vec<(String, f64, f64, Option<(usize, usize)>)>>>;

fn pdf() -> (Pdf, pdfjet::font::FontId) {
    let mut pdf = Pdf::new(PdfOptions::default());
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    (pdf, font)
}

fn listened(frame: &mut TextFrame) -> Drawn {
    let drawn: Drawn = Rc::default();
    let into = drawn.clone();
    frame.set_listener(Some(Box::new(move |line, x, y, source| {
        into.borrow_mut().push((line.text.clone(), x, y, source))
    })));
    drawn
}

fn draw(pdf: &mut Pdf, frame: &mut TextFrame) {
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(pdf, &mut pages, 0);
    let fonts = p.fonts;
    frame.draw_on(fonts, Some(&mut p));
}

// Two text lines in a frame 70 wide, at x 10
fn words(font: pdfjet::font::FontId) -> TextFrame {
    let mut text = Paragraph::new();
    text.add(TextLine::new(font, 12.0, "Some words, "));
    text.add(TextLine::new(font, 12.0, "then more words"));
    let mut frame = TextFrame::new(vec![text]);
    frame.set_width(70.0);
    frame.set_height(500.0);
    frame.set_location(10.0, 10.0);
    frame
}

#[test]
fn told_of_each_piece_drawn_with_its_source_and_not_of_measuring() {
    let (mut pdf, font) = pdf();
    let mut measured = words(font);
    let drawn = listened(&mut measured);
    measured.draw_on(&pdf.fonts, None);
    assert!(drawn.borrow().is_empty(), "told of measuring");
    let mut frame = words(font);
    let drawn = listened(&mut frame);
    draw(&mut pdf, &mut frame);
    let d = drawn.borrow();
    let of =
        |line: usize| d.iter().filter(|p| p.3 == Some((0, line))).map(|p| p.0.replace(' ', "")).collect::<String>();
    assert_eq!(of(0), "Somewords,");
    assert_eq!(of(1), "thenmorewords");
    assert!((d[0].1 - 10.0).abs() < 0.01, "the first piece's x: {}", d[0].1);
    // More than one row, each piece on the baseline of its row
    let rows: std::collections::BTreeSet<i64> = d.iter().map(|p| (p.2 * 100.0) as i64).collect();
    assert!(rows.len() > 1, "{d:?}");
}

#[test]
fn a_lists_label_has_no_source() {
    let (mut pdf, font) = pdf();
    let mut item = Paragraph::new();
    item.set_list_label(TextLine::new(font, 12.0, "1."), 20.0);
    item.add(TextLine::new(font, 12.0, "An item"));
    let mut frame = TextFrame::new(vec![item]);
    frame.set_width(300.0);
    frame.set_height(500.0);
    frame.set_location(40.0, 10.0);
    let drawn = listened(&mut frame);
    draw(&mut pdf, &mut frame);
    let d = drawn.borrow();
    assert_eq!(d[0].0, "1.");
    assert_eq!(d[0].3, None);
    assert!((d[0].1 - 20.0).abs() < 0.01);
    assert!(d[1..].iter().all(|p| p.3 == Some((0, 0))), "{d:?}");
}

/// With set_word_processor_layout, a list's items are in from the left, the
/// second row under the first, the label at the left of the frame; and
/// after the list the text is at the left again.
#[test]
fn a_lists_items_hang_in_a_word_processors_layout() {
    let (mut pdf, font) = pdf();
    let item = |label: &str, text: &str| {
        let mut p = Paragraph::new();
        if !label.is_empty() {
            p.set_list_label(TextLine::new(font, 12.0, label), 20.0);
        }
        p.add(TextLine::new(font, 12.0, text));
        p
    };
    let long = "An item of more words than one row of the frame holds, so on two";
    let mut frame = TextFrame::new(vec![item("9.", long), item("", long), item("•", "Last")]);
    frame.set_word_processor_layout(true);
    frame.set_width(250.0);
    frame.set_height(500.0);
    frame.set_location(40.0, 10.0);
    let drawn = listened(&mut frame);
    draw(&mut pdf, &mut frame);
    let d = drawn.borrow();
    let xs = |source: Option<(usize, usize)>| d.iter().filter(|p| p.3 == source).map(|p| p.1).collect::<Vec<_>>();
    assert_eq!(xs(None), [40.0, 40.0], "{d:?}");
    assert_eq!(xs(Some((0, 0))), [60.0, 60.0], "{d:?}");
    assert_eq!(xs(Some((1, 0))), [40.0, 40.0], "{d:?}");
    assert_eq!(xs(Some((2, 0))), [60.0], "{d:?}");
}

/// An item whose first row in a column holds only its spaces, its first word
/// too wide for the rest of the row, has its label once all the same, also
/// when the word goes on in the next column.
#[test]
fn an_items_label_is_drawn_once_wherever_its_text_starts() {
    let (mut pdf, font) = pdf();
    let word = "w".repeat(60);
    for align in [ParagraphAlignment::Justify, ParagraphAlignment::Left] {
        for height in 10..60 {
            let mut item = Paragraph::new();
            item.set_text_alignment(align);
            item.set_list_label(TextLine::new(font, 12.0, "1."), 20.0);
            let mut line = TextLine::new(font, 12.0, &format!("   {word} end"));
            line.keep_spaces = true;
            item.add(line);
            let mut frame = TextFrame::new(vec![item]);
            frame.set_word_processor_layout(true);
            frame.set_width(200.0);
            frame.set_height(height as f64);
            let drawn = listened(&mut frame);
            for _ in 0..20 {
                draw(&mut pdf, &mut frame);
                // Measuring between draws changes nothing
                frame.draw_on(&pdf.fonts, None);
            }
            let labels = drawn.borrow().iter().filter(|p| p.3.is_none()).count();
            assert_eq!(labels, 1, "{height}");
        }
    }
}
