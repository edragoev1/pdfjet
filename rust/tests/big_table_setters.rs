//! BigTable's setters of the other ports: a column's text alignment, the
//! vertical lines, the line above the header and the width of the lines
//! (12 December 2026: the benchmark's Rust statement had vertical lines the
//! other ports' did not).

use std::sync::Arc;

use pdfjet::big_table::BigTable;
use pdfjet::pdf::{Pdf, PdfOptions};
use pdfjet::text_block::Alignment;

const HEADER: [&str; 3] = ["Name", "Qty", "Total"];

fn pdf() -> (Pdf, pdfjet::font::FontId) {
    let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    pdf.fonts[font].size = 10.0;
    (pdf, font)
}

/// The table of HEADER and two rows at 50, 50 on a Letter page, set up by
/// `setup`: the first page's content, or what complete refused
fn table(setup: impl FnOnce(&mut BigTable)) -> Result<String, String> {
    let (mut pdf, font) = pdf();
    let mut table = BigTable::new(font, font, (612.0, 792.0));
    table.set_table_rows(
        HEADER.iter().map(|s| s.to_string()).collect(),
        vec![vec!["apples".into(), "3".into(), "12.50".into()], vec!["pears".into(), "10".into(), "7.25".into()]],
    );
    table.set_column_widths(&[200.0, 100.0, 100.0]).set_location(50.0, 50.0);
    setup(&mut table);
    table.complete(&mut pdf)?;
    drop(table);
    Ok(String::from_utf8_lossy(&pdf.pages[0].buf).into_owned())
}

/// The x of each text drawn, in the order drawn
fn text_xs(content: &str) -> Vec<f64> {
    content.lines().filter(|l| l.ends_with(" Td")).map(|l| l.split(' ').next().unwrap().parse().unwrap()).collect()
}

/// The count of the lines stroked: each a moveto and a lineto
fn line_count(content: &str) -> usize {
    content.lines().filter(|l| l.ends_with(" l")).count()
}

#[test]
fn a_column_is_aligned_as_set_in_its_header_and_its_rows() {
    let left = text_xs(&table(|_| {}).unwrap());
    let right = text_xs(
        &table(|t| {
            t.set_text_alignment(1, Alignment::Right);
        })
        .unwrap(),
    );
    let center = text_xs(
        &table(|t| {
            t.set_text_alignment(1, Alignment::Center);
        })
        .unwrap(),
    );
    // Three fields a row, the header first: the second column's texts are
    // 1, 4 and 7, and nothing else moves
    for i in 0..9 {
        if i % 3 == 1 {
            assert!(right[i] > center[i] && center[i] > left[i], "{i}: {left:?} {center:?} {right:?}");
        } else {
            assert_eq!(left[i], right[i], "{i}");
            assert_eq!(left[i], center[i], "{i}");
        }
    }
    // The column is 250 to 350, padded 2 on each side
    assert_eq!(left[1], 252.0);
    // Centered: half way between the two
    for i in [1, 4, 7] {
        assert!((center[i] - (left[i] + right[i]) / 2.0).abs() < 0.01, "{i}: {center:?}");
    }
}

#[test]
fn right_align_numbers_is_the_default_of_a_column_not_set() {
    let numbers = text_xs(
        &table(|t| {
            t.right_align_numbers();
        })
        .unwrap(),
    );
    let set = text_xs(
        &table(|t| {
            t.right_align_numbers().set_text_alignment(2, Alignment::Left);
        })
        .unwrap(),
    );
    // The quantities stay to the right; the totals are to the left, as set
    assert_eq!(numbers[4], set[4]);
    assert_eq!(set[5], 352.0);
    assert!(numbers[5] > set[5]);
}

#[test]
fn without_the_vertical_lines_the_rows_lines_alone_are_drawn() {
    let with = line_count(&table(|_| {}).unwrap());
    let without = line_count(
        &table(|t| {
            t.set_vertical_lines(false);
        })
        .unwrap(),
    );
    // The four lines at the sides and between the three columns
    assert_eq!(with - without, 4);
}

#[test]
fn without_the_top_line_the_header_has_no_line_above_it() {
    let with = line_count(&table(|_| {}).unwrap());
    let without = line_count(
        &table(|t| {
            t.set_top_line(false);
        })
        .unwrap(),
    );
    assert_eq!(with - without, 1);
}

#[test]
fn the_border_width_is_the_width_of_the_lines() {
    let content = table(|t| {
        t.set_border_width(1.5);
    })
    .unwrap();
    assert!(content.contains("1.5 w\n"), "{content}");
    // The lines end half the width of the pen past the corners: the left
    // side's horizontal lines start at 50 - 0.75
    assert!(content.contains("49.25 "), "{content}");
    assert!(!table(|_| {}).unwrap().contains("1.5 w\n"));
}

#[test]
fn a_column_the_table_does_not_have_and_a_negative_width_are_refused() {
    let err = table(|t| {
        t.set_text_alignment(3, Alignment::Right);
    })
    .unwrap_err();
    assert!(err.contains("no column 3"), "{err}");
    let err = table(|t| {
        t.set_border_width(-1.0);
    })
    .unwrap_err();
    assert!(err.contains("border width"), "{err}");
    for width in [f64::NAN, f64::INFINITY, 1e39] {
        assert!(
            table(|t| {
                t.set_border_width(width);
            })
            .is_err(),
            "{width}"
        );
    }
}
