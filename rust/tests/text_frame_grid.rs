//! The lines of a TextFrame are on a grid of its main text: one empty line
//! separates two paragraphs, a heading in a larger size takes whole lines,
//! and so the rows of two frames side by side line up (11 December 2026:
//! the columns of Example_17 did not line up).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pdfjet::markdown::detached;
use pdfjet::page::Page;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;

fn pdf() -> (Pdf, pdfjet::font::FontId) {
    let mut pdf = Pdf::new(PdfOptions::default());
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    (pdf, font)
}

fn paragraph(line: TextLine) -> Paragraph {
    let mut p = Paragraph::new();
    p.add(line);
    p
}

/// Draws the frame at each x, all at y 50, and returns the baselines of its rows.
fn baselines(pdf: &mut Pdf, frame: &mut TextFrame, xs: &[f64]) -> Vec<f64> {
    let rows: Rc<RefCell<Vec<f64>>> = Rc::default();
    let into = rows.clone();
    frame.set_listener(Some(Box::new(move |_, _, y, _| {
        let mut r = into.borrow_mut();
        if r.last() != Some(&y) {
            r.push(y);
        }
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(pdf, &mut pages, 0);
    let fonts = p.fonts;
    for &x in xs {
        frame.set_location(x, 50.0);
        frame.draw_on(fonts, Some(&mut p));
    }
    rows.borrow().clone()
}

#[test]
fn the_gap_between_paragraphs_is_one_line() {
    let (mut pdf, font) = pdf();
    let mut frame =
        TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, "one")), paragraph(TextLine::new(font, 12.0, "two"))]);
    frame.set_width(300.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let f = &pdf.fonts[font];
    let line = f.get_body_height(12.0) + f.get_line_gap(12.0);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[1] - rows[0] - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}

#[test]
fn the_lines_of_frames_side_by_side_line_up() {
    let (mut pdf, font) = pdf();
    let text = "The rows of the text are on the grid of its lines, so that the columns line up. ";
    let mut paragraphs = vec![paragraph(TextLine::new(font, 24.0, "Heading"))];
    for i in 0..6 {
        paragraphs.push(paragraph(TextLine::new(font, 12.0, &text.repeat(i % 3 + 1))));
    }
    let mut frame = TextFrame::new(paragraphs);
    frame.set_width(150.0);
    frame.set_height(200.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0, 200.0]);
    assert!(rows.len() >= 15, "{} rows", rows.len());
    let f = &pdf.fonts[font];
    let step = f.get_body_height(12.0) + f.get_line_gap(12.0);
    let first = 50.0 + f.get_ascent(12.0);
    for (i, y) in rows.iter().enumerate() {
        let lines = (y - first) / step;
        assert!(
            (lines - lines.round()).abs() <= 0.001 && lines >= -0.001,
            "row {i}: baseline {y} is {lines} lines of the grid below the first"
        );
    }
    // The heading lower than the first line of the grid, as it is taller
    assert!((rows[0] - (first + step)).abs() < 0.01, "the heading at {}", rows[0]);
}

/// A paragraph that starts with smaller inline code is one empty line below
/// the one before, as any other: its row was placed for the code and lowered
/// a whole line of the grid for the text after it (11 December 2026,
/// Example_18's list)
#[test]
fn a_paragraph_that_starts_with_code_is_one_line_below() {
    let (mut pdf, font) = pdf();
    let mut second = Paragraph::new();
    second.add(TextLine::new(font, 10.8, "code"));
    second.add_joined(TextLine::new(font, 12.0, " and text"));
    let mut frame = TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, "one")), second]);
    frame.set_width(300.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let f = &pdf.fonts[font];
    let line = f.get_body_height(12.0) + f.get_line_gap(12.0);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[1] - rows[0] - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}

/// The PDF of pdf(), with Cascadia Mono for code.
fn with_code(pdf: &mut Pdf) -> pdfjet::font::FontId {
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/CascadiaMono/CascadiaMono-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    pdf.add_font(bytes).unwrap()
}

/// Draws the frame at 10, 10 and returns the baselines of its rows, and the
/// deepest descent of the text drawn on each.
fn rows_of(pdf: &mut Pdf, frame: &mut TextFrame) -> Vec<(f64, f64)> {
    let rows: Rc<RefCell<Vec<(f64, f64)>>> = Rc::default();
    let into = rows.clone();
    let descents: Vec<f64> = pdf.fonts.iter().map(|f| f.get_descent(1.0)).collect();
    frame.set_listener(Some(Box::new(move |line, _, y, _| {
        let descent = descents[line.font] * line.font_size;
        let mut r = into.borrow_mut();
        if r.last().map(|row| row.0) != Some(y) {
            r.push((y, descent));
        }
        let last = r.len() - 1;
        r[last].1 = r[last].1.max(descent);
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(pdf, &mut pages, 0);
    let fonts = p.fonts;
    frame.set_location(10.0, 10.0);
    frame.draw_on(fonts, Some(&mut p));
    rows.borrow().clone()
}

fn step(pdf: &Pdf, font: pdfjet::font::FontId, size: f64) -> f64 {
    let f = &pdf.fonts[font];
    f.get_body_height(size) + f.get_line_gap(size)
}

/// The rows of a paragraph of mostly inline code are one line of its text
/// apart: the code, at 0.9 of the size, counts for the text, which sets the
/// grid (the review of 11 December 2026: two lines each).
#[test]
fn the_rows_of_mostly_code_are_one_line_apart() {
    let (mut pdf, font) = pdf();
    let code = with_code(&mut pdf);
    let mut p = Paragraph::new();
    p.add(TextLine::new(code, 10.8, "TextFrame.setLineSpacing(float) and TextFrame.setLocation(float, float)"));
    p.add_joined(TextLine::new(font, 12.0, " are two of the setters"));
    let mut frame = TextFrame::new(vec![p]);
    frame.set_width(120.0);
    let rows = rows_of(&mut pdf, &mut frame);
    let line = step(&pdf, font, 12.0);
    assert!(rows.len() >= 4, "{rows:?}");
    for i in 1..rows.len() {
        assert!((rows[i].0 - rows[i - 1].0 - line).abs() < 0.01, "{rows:?}, a line {line}");
    }
}

/// A paragraph that starts with a long code span is one empty line below the
/// one before (the review of 11 December 2026: two).
#[test]
fn a_paragraph_that_starts_with_long_code_is_one_line_below() {
    let (mut pdf, font) = pdf();
    let code = with_code(&mut pdf);
    let mut second = Paragraph::new();
    second.add(TextLine::new(code, 10.8, "someLongFunctionName()"));
    second.add_joined(TextLine::new(font, 12.0, " is it"));
    let mut frame = TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, "one")), second]);
    frame.set_width(300.0);
    let rows = rows_of(&mut pdf, &mut frame);
    let line = step(&pdf, font, 12.0);
    assert!((rows[1].0 - rows[0].0 - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}

/// At a line spacing below 1 one empty line of that spacing separates two
/// paragraphs: two lines of the grid, not three (the review of 11 December
/// 2026).
#[test]
fn a_line_spacing_below_one_keeps_one_empty_line() {
    for spacing in [0.8, 0.9, 0.99, 1.0, 1.5] {
        let (mut pdf, font) = pdf();
        let mut frame = TextFrame::new(vec![
            paragraph(TextLine::new(font, 12.0, "one")),
            paragraph(TextLine::new(font, 12.0, "two")),
        ]);
        frame.set_width(300.0);
        frame.set_line_spacing(spacing);
        let rows = rows_of(&mut pdf, &mut frame);
        let line = step(&pdf, font, 12.0) * spacing;
        assert!((rows[1].0 - rows[0].0 - 2.0 * line).abs() < 0.01, "spacing {spacing}: {rows:?}");
    }
}

fn wrapping(font: pdfjet::font::FontId, large: &str) -> Paragraph {
    let mut p = Paragraph::new();
    p.add(TextLine::new(font, 10.0, &"one two three four five ".repeat(6)));
    p.add_joined(TextLine::new(font, 20.0, large));
    p
}

/// A larger text that wraps takes the lines it needs on each row once: 20
/// point rows in a frame of 10 point text are two lines apart, not three
/// (the fuzz of 11 December 2026).
#[test]
fn a_larger_text_that_wraps_takes_its_lines_once() {
    let (mut pdf, font) = pdf();
    let mut frame = TextFrame::new(vec![wrapping(font, "Big words wrap onto several rows here")]);
    frame.set_width(200.0);
    let rows = rows_of(&mut pdf, &mut frame);
    let line = step(&pdf, font, 10.0);
    let last = rows.len() - 1;
    assert!((rows[last].0 - rows[last - 1].0 - 2.0 * line).abs() < 0.01, "{rows:?}, a line {line}");
}

/// No row is drawn past the bottom of a frame of a height, also one a larger
/// text wraps onto (the fuzz of 11 December 2026: up to 172 points past it).
#[test]
fn no_row_is_drawn_past_the_bottom() {
    let mut height = 40.0;
    while height <= 160.0 {
        let (mut pdf, font) = pdf();
        let mut frame = TextFrame::new(vec![wrapping(font, "Big words wrap onto several rows here and more")]);
        frame.set_width(200.0);
        frame.set_height(height);
        for _ in 0..20 {
            if !frame.has_more_text() {
                break;
            }
            let rows = rows_of(&mut pdf, &mut frame);
            for (r, &(y, descent)) in rows.iter().enumerate().skip(1) {
                assert!(y + descent <= 10.0 + height + 1e-3, "height {height}, row {r} ends at {}", y + descent);
            }
        }
        height += 7.0;
    }
}

/// The baselines of a long text are on the grid to the last: found from the
/// number of the line, not added up row by row.
#[test]
fn the_lines_of_a_long_text_are_on_the_grid() {
    let (mut pdf, font) = pdf();
    let mut frame = TextFrame::new(vec![paragraph(TextLine::new(font, 12.0, &"word ".repeat(20000)))]);
    frame.set_width(30.0);
    let rows = rows_of(&mut pdf, &mut frame);
    let f = |x: f64| x as f32 as f64;
    let line = f(step(&pdf, font, 12.0));
    let origin = f(10.0 + pdf.fonts[font].get_ascent(12.0));
    for (i, &(y, _)) in rows.iter().enumerate() {
        assert_eq!(y, f(origin + f(i as f64 * line)), "row {i}");
    }
}

/// Draws the text in a frame 22.5 points wide and returns the pieces drawn,
/// each with a bar after it.
fn pieces_of(text: &str) -> String {
    let (mut pdf, font) = pdf();
    let mut frame = TextFrame::new(vec![paragraph(TextLine::new(font, 10.0, text))]);
    frame.set_width(22.5);
    let pieces: Rc<RefCell<String>> = Rc::default();
    let into = pieces.clone();
    frame.set_listener(Some(Box::new(move |line, _, _, _| {
        let mut p = into.borrow_mut();
        p.push_str(&line.text);
        p.push('|');
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(&mut pdf, &mut pages, 0);
    let fonts = p.fonts;
    frame.set_location(10.0, 10.0);
    frame.draw_on(fonts, Some(&mut p));
    pieces.borrow().clone()
}

/// Text in Japanese that ends in spaces, or has spaces where a row breaks, is
/// drawn as it is without them: no row of spaces after it, no row starting
/// with spaces (the fuzz of 11 December 2026). The line breaking of Chinese
/// and Japanese starts from the text, not the font: IBM Plex Sans has no
/// Japanese, and each character is measured as its missing glyph.
#[test]
fn japanese_text_ending_in_spaces() {
    let plain = pieces_of("日本語のテキスト");
    assert!(plain.matches('|').count() > 1, "one row only: {plain}");
    assert_eq!(pieces_of("日本語のテキスト  "), plain);
    assert_eq!(pieces_of("日本語の  テキスト"), plain);
}

/// Draws a paragraph of 10 pt text, one of the size, and one of 10 pt text
/// again, each one line, and returns their baselines and the step of the grid.
fn three_rows(size: f64, gap: Option<f64>) -> (Vec<f64>, f64) {
    let (mut pdf, font) = pdf();
    let text = "The text of the paragraph, longer than the name";
    let mut frame = TextFrame::new(vec![
        paragraph(TextLine::new(font, 10.0, text)),
        paragraph(TextLine::new(font, size, "Name")),
        paragraph(TextLine::new(font, 10.0, text)),
    ]);
    frame.set_width(400.0);
    if let Some(gap) = gap {
        frame.set_paragraph_gap(gap);
    }
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let f = &pdf.fonts[font];
    (rows, f.get_body_height(10.0) + f.get_line_gap(10.0))
}

/// A paragraph a little larger than the text, a name of 13 points among
/// paragraphs of 10, is on the next line but one, as a paragraph of the text
/// is: the empty lines above and below it take what it rises above the text
/// and reaches below it. Each such paragraph took two lines more, so a notice
/// of eight names ran past the bottom of the page (the benchmark of 12
/// December 2026).
#[test]
fn a_slightly_larger_paragraph_takes_no_more_lines() {
    let (rows, step) = three_rows(13.0, None);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!((rows[1] - rows[0] - 2.0 * step).abs() < 0.01, "{rows:?}, a line {step}");
    assert!((rows[2] - rows[1] - 2.0 * step).abs() < 0.01, "{rows:?}, a line {step}");
}

/// A heading much larger than the text still goes lower by whole lines, for
/// what it rises above the text past half the empty line, the rows on the
/// grid; the text after it is on the next line but one.
#[test]
fn a_much_larger_paragraph_takes_whole_lines() {
    let (rows, step) = three_rows(30.0, None);
    assert_eq!(rows.len(), 3, "{rows:?}");
    // Four lines above, as in Go's test: whole lines for what the empty line
    // does not take
    assert!((rows[1] - rows[0] - 4.0 * step).abs() < 0.01, "{rows:?}, a line {step}");
    assert!((rows[2] - rows[1] - 2.0 * step).abs() < 0.01, "{rows:?}, a line {step}");
}

/// set_paragraph_gap sets the space from the bottom of the text of a
/// paragraph to the top of the text of the next, off the grid; a larger
/// paragraph goes lower by as much as it rises above the text, not by whole
/// lines.
#[test]
fn set_paragraph_gap_is_the_space_between_the_paragraphs() {
    let (rows, _) = three_rows(13.0, Some(6.0));
    let (pdf, font) = pdf();
    let f = &pdf.fonts[font];
    let apart = f.get_descent(10.0) + 6.0 + f.get_ascent(10.0);
    let rise = f.get_ascent(13.0) - f.get_ascent(10.0);
    let deeper = f.get_descent(13.0) - f.get_descent(10.0);
    assert!((rows[1] - rows[0] - (apart + rise)).abs() < 0.01, "{rows:?}");
    assert!((rows[2] - rows[1] - (apart + deeper)).abs() < 0.01, "{rows:?}");
    let (rows, _) = three_rows(10.0, Some(-5.0));
    let zero = f.get_descent(10.0) + f.get_ascent(10.0);
    assert!((rows[1] - rows[0] - zero).abs() < 0.01, "a negative gap: {rows:?}");
}

/// With set_paragraph_gap, the gap is from the text of the paragraphs, in any
/// font and size: a paragraph in a font taller or deeper than the main
/// text's, or smaller, is as far from its neighbors as the gap. It was
/// measured from the main text's ascent and descent, so a deeper font
/// overlapped the next paragraph at a gap of 0, and smaller text was further
/// away (the review of 12 December 2026).
#[test]
fn set_paragraph_gap_is_from_the_text_in_any_font_and_size() {
    let (mut pdf, plex) = pdf();
    let font = |name: &str| -> Arc<[u8]> {
        std::fs::read(format!("{}/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap().into()
    };
    let serif = pdf.add_font(font("IBMPlexSerif/IBMPlexSerif-Regular.otf")).unwrap();
    let mono = pdf.add_font(font("CascadiaMono/CascadiaMono-Regular.otf")).unwrap();
    let text = "The main text of the frame, in Plex Sans at 10 points, the most of its characters. ";
    let main = text.repeat(3);
    for gap in [0.0, 6.0] {
        let mut frame = TextFrame::new(vec![
            paragraph(TextLine::new(plex, 10.0, &main)),
            paragraph(TextLine::new(serif, 10.0, "Plex Serif at 10")),
            paragraph(TextLine::new(plex, 8.0, "Plex Sans at 8")),
            paragraph(TextLine::new(mono, 10.0, "Cascadia Mono at 10")),
            paragraph(TextLine::new(plex, 7.0, "Plex Sans at 7")),
            paragraph(TextLine::new(plex, 10.0, text)),
        ]);
        frame.set_width(300.0);
        frame.set_paragraph_gap(gap);
        baselines(&mut pdf, &mut frame, &[10.0]);
        let ps = &frame.paragraphs;
        for i in 1..ps.len() {
            let space = ps[i].y1 - ps[i - 1].y2;
            assert!((space - gap).abs() < 0.01, "the gap above paragraph {i}: {space}, not {gap}");
        }
    }
}

/// set_word_processor_layout: the first row of a
/// frame just under its top, as low as its largest text needs, at every
/// size; the rows after it back on the grid, under it
#[test]
fn a_hanging_first_row_moves_with_its_size_and_the_rest_stay_on_the_grid() {
    let (mut pdf, font) = pdf();
    let f = &pdf.fonts[font];
    let (ascent, descent) = (|s: f64| f.get_ascent(s), |s: f64| f.get_descent(s));
    let step = f.get_body_height(12.0) + f.get_line_gap(12.0);
    let grid_first = 50.0 + ascent(12.0);
    let (a, d) = (
        [12.0, 20.0, 30.0, 36.0, 48.0, 60.0, 72.0].map(ascent),
        [12.0, 20.0, 30.0, 36.0, 48.0, 60.0, 72.0].map(descent),
    );
    let mut last = 0.0;
    for (k, big) in [12.0, 20.0, 30.0, 36.0, 48.0, 60.0, 72.0].into_iter().enumerate() {
        let mut first = paragraph(TextLine::new(font, 12.0, "Hello "));
        first.add(TextLine::new(font, big, "This"));
        let mut frame =
            TextFrame::new(vec![first, paragraph(TextLine::new(font, 12.0, "The text under it, on the grid."))]);
        frame.set_width(400.0);
        frame.set_word_processor_layout(true);
        let rows = baselines(&mut pdf, &mut frame, &[10.0]);
        assert_eq!(rows.len(), 2, "{big}: {rows:?}");
        // Just under the top: at the ascent of the largest text, never lower
        let want = 50.0 + a[k].max(a[0]);
        assert!((rows[0] - want).abs() < 0.01, "{big}: {} not {want}", rows[0]);
        assert!(rows[0] >= last, "{big}: moves down as the size grows");
        last = rows[0];
        // The next paragraph on a line of the grid, below the first row's
        // text but for the room fonts keep for accents, 0.15 of the size
        let lines = (rows[1] - grid_first) / step;
        assert!((lines - lines.round()).abs() < 0.001, "{big}: {} off the grid", rows[1]);
        assert!(rows[1] - a[0] >= rows[0] + d[k] - 0.15 * 12.0 - 0.01, "{big}: {rows:?}");
    }
    // Off, as before: a first row of larger text goes lower by whole lines
    let mut first = paragraph(TextLine::new(font, 12.0, "Hello "));
    first.add(TextLine::new(font, 36.0, "This"));
    let mut frame = TextFrame::new(vec![first]);
    frame.set_width(400.0);
    let rows = baselines(&mut pdf, &mut frame, &[10.0]);
    let lines = (rows[0] - grid_first) / step;
    assert!((lines - lines.round()).abs() < 0.001 && lines >= 1.0, "{rows:?}");
}

/// set_first_row_ascent: the first rows of two frames side by side on one
/// baseline, the larger text's, the rows after them as much lower; no
/// effect on a first row that is lower, or on one that does not hang.
#[test]
fn first_rows_of_frames_side_by_side_are_level() {
    let (mut pdf, font) = pdf();
    let two = |size: f64| {
        let first = paragraph(TextLine::new(font, size, "First"));
        let mut frame = TextFrame::new(vec![first, paragraph(TextLine::new(font, 12.0, "A longer text under it"))]);
        frame.set_width(400.0);
        frame.set_word_processor_layout(true);
        frame
    };
    for large in [14.0, 20.0, 36.0, 60.0] {
        let (mut left, mut right) = (two(large), two(12.0));
        let own = baselines(&mut pdf, &mut left, &[10.0]);
        let needs = left.get_first_row_ascent();
        assert!((needs - pdf.fonts[font].get_ascent(large)).abs() < 0.01, "{large}: {needs}");
        baselines(&mut pdf, &mut right, &[10.0]);
        assert!((right.get_first_row_ascent() - pdf.fonts[font].get_ascent(12.0)).abs() < 0.01);
        let (mut left, mut right) = (two(large), two(12.0));
        left.set_first_row_ascent(needs);
        right.set_first_row_ascent(needs);
        let (l, r) = (baselines(&mut pdf, &mut left, &[10.0]), baselines(&mut pdf, &mut right, &[10.0]));
        assert_eq!(l[0], own[0], "{large}: the larger as it was");
        assert!((l[0] - r[0]).abs() < 0.01, "{large}: {l:?} {r:?}");
        // Its own need told still; the row under it on the next line, no
        // line skipped, and level with the other's or whole lines above
        assert!((right.get_first_row_ascent() - pdf.fonts[font].get_ascent(12.0)).abs() < 0.01);
        let step = pdf.fonts[font].get_body_height(12.0) + pdf.fonts[font].get_line_gap(12.0);
        let mut plain = two(12.0);
        let p = baselines(&mut pdf, &mut plain, &[10.0]);
        assert!(((r[1] - r[0]) - (p[1] - p[0])).abs() < 0.01, "{large}: {r:?} {p:?}");
        let lines = (l[1] - r[1]) / step;
        assert!((lines - lines.round()).abs() < 0.001, "{large}: {l:?} {r:?}");
        let mut off = two(12.0);
        off.set_word_processor_layout(false);
        off.set_first_row_ascent(needs);
        assert!(baselines(&mut pdf, &mut off, &[10.0])[0] < r[0] - 0.5, "{large}");
    }
}

/// set_word_processor_layout:
/// the next paragraph on the next line of the grid, as a wrapped line, an
/// empty paragraph the empty line, a larger heading on whole lines, and so
/// every row on the grid at every line spacing
#[test]
fn without_the_empty_line_the_rows_stay_on_the_grid() {
    let (mut pdf, font) = pdf();
    for spacing in [1.0, 1.5, 2.0] {
        let f = &pdf.fonts[font];
        let step = (f.get_body_height(12.0) + f.get_line_gap(12.0)) * spacing;
        let grid_first = 50.0 + f.get_ascent(12.0);
        let mut frame = TextFrame::new(vec![
            paragraph(TextLine::new(font, 12.0, "one")),
            paragraph(TextLine::new(font, 12.0, "two")),
            paragraph(TextLine::new(font, 12.0, "")),
            paragraph(TextLine::new(font, 12.0, "four, after the empty line")),
            paragraph(TextLine::new(font, 30.0, "Heading")),
            paragraph(TextLine::new(font, 12.0, "under the heading")),
        ]);
        frame.set_width(400.0);
        frame.set_line_spacing(spacing);
        frame.set_word_processor_layout(true);
        let rows = baselines(&mut pdf, &mut frame, &[10.0]);
        let lines: Vec<f64> = rows.iter().map(|y| (y - grid_first) / step).collect();
        for l in &lines {
            assert!((l - l.round()).abs() < 0.001, "{spacing}: off the grid {lines:?}");
        }
        let at: Vec<i64> = lines.iter().map(|l| l.round() as i64).collect();
        // one, two, (the empty line), four: lines 0, 1, 3
        assert_eq!(&at[..3], &[0, 1, 3], "{spacing}: {at:?}");
        // The heading lower than the next line by whole lines, for its
        // larger text; the text under it a line or two lower, for its descent
        assert!(at[3] >= 5 && (1..=2).contains(&(at[4] - at[3])), "{spacing}: {at:?}");
        assert_eq!(rows.len(), 5, "{spacing}: {rows:?}");
    }
}

fn heading(line: TextLine, tag: &str) -> Paragraph {
    let mut p = paragraph(line);
    p.structure_type = tag.into();
    p
}

/// set_word_processor_layout: an empty
/// line of the grid above a heading, none at the top or after an empty
/// paragraph, the text under it on the next line, a word a little larger
/// on its line; every row on the grid but the first, which hangs
#[test]
fn headings_sit_with_their_text_on_the_grid() {
    let (mut pdf, font) = pdf();
    for spacing in [1.0, 1.15, 1.5, 2.0] {
        let f = &pdf.fonts[font];
        let step = (f.get_body_height(12.0) + f.get_line_gap(12.0)) * spacing;
        let grid_first = 50.0 + f.get_ascent(12.0);
        let mut slightly = paragraph(TextLine::new(font, 12.0, "text with "));
        slightly.add(TextLine::new(font, 13.0, "a word a little larger"));
        let mut frame = TextFrame::new(vec![
            heading(TextLine::new(font, 13.0, "At the top"), "H3"),
            paragraph(TextLine::new(font, 12.0, "the text of the paragraph")),
            heading(TextLine::new(font, 16.0, "A heading"), "H2"),
            paragraph(TextLine::new(font, 12.0, "its text, in the main size")),
            paragraph(TextLine::new(font, 12.0, "")),
            heading(TextLine::new(font, 13.0, "After an empty line"), "H3"),
            slightly,
            paragraph(TextLine::new(font, 12.0, "the last line, in the main size")),
        ]);
        frame.set_width(400.0);
        frame.set_line_spacing(spacing);
        frame.set_word_processor_layout(true);
        let rows = baselines(&mut pdf, &mut frame, &[10.0]);
        let lines: Vec<f64> = rows.iter().map(|y| (y - grid_first) / step).collect();
        for l in &lines[1..] {
            assert!((l - l.round()).abs() < 0.001, "{spacing}: off the grid {lines:?}");
        }
        let at: Vec<i64> = lines.iter().map(|l| l.round() as i64).collect();
        // H3 at the top, its text; an empty line, H2, its text; the empty
        // paragraph, H3 with no more; the larger word's row, the last
        assert_eq!(at, vec![0, 1, 3, 4, 6, 7, 8], "{spacing}");
    }
}

/// No empty line above a heading all smaller than the main text (Write's
/// page of 23 December 2026: a Heading 1 of 13 points in text of 24): it is
/// on the next line, and the text after it on the next. One of the text's
/// size has its line, one with a word as large too, and a smaller heading
/// under a title longer than all the text.
#[test]
fn a_heading_smaller_than_the_text_has_no_empty_line_above_it() {
    let (mut pdf, font) = pdf();
    let line = |size: f64, text: &str| TextLine::new(font, size, text);
    let mut rows_of = |size: f64, headings: Vec<Paragraph>| -> Vec<i64> {
        let f = &pdf.fonts[font];
        let step = f.get_body_height(size) + f.get_line_gap(size);
        let grid_first = 50.0 + f.get_ascent(size);
        let mut frame = TextFrame::new(headings);
        frame.set_width(500.0);
        frame.set_word_processor_layout(true);
        let rows = baselines(&mut pdf, &mut frame, &[10.0]);
        rows.iter().map(|y| ((y - grid_first) / step).round() as i64).collect()
    };
    let mut with = |h: Paragraph| {
        rows_of(24.0, vec![paragraph(line(24.0, "some of the text")), h, paragraph(line(24.0, "more of the text"))])
    };
    assert_eq!(with(heading(line(13.0, "Smaller"), "H1")), [0, 1, 2]);
    assert_eq!(with(heading(line(24.0, "As large"), "H1")), [0, 2, 3]);
    let mut mixed = heading(line(13.0, "Smaller, "), "H1");
    mixed.add(line(24.0, "not all"));
    assert_eq!(with(mixed), [0, 2, 3]);
    let title = heading(line(22.0, "A title longer than its text"), "H1");
    let short = vec![title, paragraph(line(12.0, "Few words")), heading(line(16.0, "Then"), "H2")];
    assert_eq!(rows_of(22.0, short), [0, 1, 3]);
}

/// With set_word_processor_layout, a row of text smaller than the grid's
/// under larger text takes no line more when its own height fits (Write's
/// page of 23 December 2026: 32, 12 and 20 points); one of the grid's size,
/// or with a word of it, still does. A
/// first row of smaller text hangs no higher than it did.
#[test]
fn smaller_text_under_larger_takes_no_line_it_does_not_need() {
    let (mut pdf, font) = pdf();
    let f = &pdf.fonts[font];
    let step = f.get_body_height(20.0) + f.get_line_gap(20.0);
    let grid_first = 50.0 + f.get_ascent(20.0);
    let mut lines_under = |sizes: &[f64], large: f64| -> i64 {
        let mut under = paragraph(TextLine::new(font, sizes[0], "under"));
        for size in &sizes[1..] {
            under.add(TextLine::new(font, *size, "it"));
        }
        let mut frame = TextFrame::new(vec![
            paragraph(TextLine::new(font, 12.0, "small")),
            paragraph(TextLine::new(font, large, "Large")),
            under,
            paragraph(TextLine::new(font, 20.0, "Most of the text, the grid's")),
        ]);
        frame.set_width(400.0);
        frame.set_word_processor_layout(true);
        let rows = baselines(&mut pdf, &mut frame, &[10.0]);
        assert_eq!(rows.len(), 4, "{rows:?}");
        let at: Vec<f64> = rows.iter().map(|y| (y - grid_first) / step).collect();
        assert!(at.iter().all(|l| (l - l.round()).abs() < 0.001), "off the grid {at:?}");
        assert_eq!(at[0].round(), 0.0, "the first row: {at:?}");
        assert_eq!((at[3] - at[2]).round(), 1.0, "the row after: {at:?}");
        (at[2] - at[1]).round() as i64
    };
    assert_eq!(lines_under(&[12.0], 32.0), 1, "12 under 32");
    assert_eq!(lines_under(&[20.0], 32.0), 2, "20 under 32");
    assert_eq!(lines_under(&[12.0, 20.0], 32.0), 2, "12 and 20 under 32");
    // Text so large that 12 points do not fit under it on the next line
    assert_eq!(lines_under(&[12.0], 72.0), 2, "12 under 72");
}

/// With set_word_processor_layout, a heading that would be the last
/// row of a column goes on in the next with the first line of its text
#[test]
fn a_heading_never_ends_a_column_alone() {
    let (mut pdf, font) = pdf();
    let f = &pdf.fonts[font];
    let step = f.get_body_height(12.0) + f.get_line_gap(12.0);
    let descent = f.get_descent(12.0);
    let grid_first = f.get_ascent(12.0);
    let mut ps: Vec<Paragraph> =
        (0..4).map(|i| paragraph(TextLine::new(font, 12.0, &format!("paragraph {i} in the main size")))).collect();
    ps.push(heading(TextLine::new(font, 12.0, "The heading"), "H2"));
    ps.extend((0..4).map(|i| paragraph(TextLine::new(font, 12.0, &format!("its text {i} in the main size")))));
    let mut frame = TextFrame::new(ps);
    frame.set_width(250.0);
    frame.set_word_processor_layout(true);
    // Room for six lines: four paragraphs, the empty line, the heading
    frame.set_height(grid_first + 5.0 * step + descent + 0.5);
    let drawn: Rc<RefCell<Vec<(String, f64)>>> = Rc::default();
    let into = drawn.clone();
    frame.set_listener(Some(Box::new(move |l, x, _, _| into.borrow_mut().push((l.text.clone(), x)))));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(&mut pdf, &mut pages, 0);
    let fonts = p.fonts;
    for x in [10.0, 300.0] {
        frame.set_location(x, 50.0);
        frame.draw_on(fonts, Some(&mut p));
    }
    let drawn = drawn.borrow();
    let column_of = |t: &str| drawn.iter().find(|(s, _)| s.starts_with(t)).map(|(_, x)| *x >= 300.0);
    assert_eq!(column_of("paragraph 3"), Some(false), "{drawn:?}");
    assert_eq!(column_of("The heading"), Some(true), "{drawn:?}");
    assert_eq!(column_of("its text 0"), Some(true), "{drawn:?}");
}

/// The rows of the frame at 10, 10, each the text drawn on it.
fn row_texts(pdf: &mut Pdf, frame: &mut TextFrame) -> Vec<String> {
    let rows: Rc<RefCell<Vec<(f64, String)>>> = Rc::default();
    let into = rows.clone();
    frame.set_listener(Some(Box::new(move |line, _, y, _| {
        let mut r = into.borrow_mut();
        match r.last_mut() {
            Some(row) if row.0 == y => row.1.push_str(&line.text),
            _ => r.push((y, line.text.clone())),
        }
    })));
    let mut pages = vec![Page::new(612.0, 792.0).unwrap()];
    let mut p = detached(pdf, &mut pages, 0);
    let fonts = p.fonts;
    frame.set_location(10.0, 10.0);
    frame.draw_on(fonts, Some(&mut p));
    rows.borrow().iter().map(|r| r.1.clone()).collect()
}

#[test]
fn a_long_word_of_joined_lines_fills_its_rows() {
    // A word longer than a row, of text lines joined with no space between
    // (words of three languages): set_word_processor_layout breaks it as the
    // same word of one text line, each row full; unset, broken between lines
    let (mut pdf, font) = pdf();
    let word = "m".repeat(30) + "αβψabc" + &"n".repeat(30) + " end";
    let pieces = ["m".repeat(30), "αβψ".into(), "abc".into(), "n".repeat(30), " end".into()];
    let frame_of = |texts: &[String], fill: bool| {
        let mut p = Paragraph::new();
        for (i, t) in texts.iter().enumerate() {
            let line = TextLine::new(font, 12.0, t);
            if i == 0 { p.add(line) } else { p.add_joined(line) }
        }
        let mut frame = TextFrame::new(vec![p]);
        frame.set_width(400.0);
        frame.set_height(500.0);
        frame.set_word_processor_layout(fill);
        frame
    };
    let one = row_texts(&mut pdf, &mut frame_of(&[word], false));
    assert_eq!(one.len(), 2, "{one:?}");
    let filled = row_texts(&mut pdf, &mut frame_of(&pieces, true));
    assert_eq!(filled, one);
    let unset = row_texts(&mut pdf, &mut frame_of(&pieces, false));
    assert_eq!(unset[0], "m".repeat(30), "as it was, broken between the lines: {unset:?}");
    // Short, the joined lines stay together on one row either way
    let short = ["hello".to_string(), "αβψ".into(), " and more".into()];
    assert_eq!(row_texts(&mut pdf, &mut frame_of(&short, true)).len(), 1);
}

/// A word of joined lines whose first is more than 64 characters and narrower
/// than the frame, begun in the middle of a row, fills that row too
#[test]
fn a_long_word_begun_in_a_row_fills_it() {
    let (mut pdf, font) = pdf();
    let run = "i".repeat(100);
    let width = pdf.fonts[font].string_width(12.0, &format!("{run}wwwww").chars().map(u32::from).collect::<Vec<_>>());
    let mut p = paragraph(TextLine::new(font, 12.0, &format!("wwwwwwwwwwwwwwwwwwww {run}")));
    p.add_joined(TextLine::new(font, 12.0, "wwwwwwwwww end"));
    let mut frame = TextFrame::new(vec![p]);
    frame.set_width(width);
    frame.set_word_processor_layout(true);
    let rows = row_texts(&mut pdf, &mut frame);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].starts_with("wwwwwwwwwwwwwwwwwwww iiiiiiiiii"), "{rows:?}");
}
