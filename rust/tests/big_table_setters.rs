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
    let left = text_xs(
        &table(|t| {
            t.set_text_alignment(1, Alignment::Left);
        })
        .unwrap(),
    );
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
fn a_column_most_of_whose_values_are_numbers_is_aligned_to_the_right() {
    let xs = text_xs(&table(|_| {}).unwrap());
    // The numbers and their headers end at the right of their columns
    assert!(xs[4] > 253.0 && xs[1] > 253.0 && xs[5] > 353.0, "{xs:?}");
    assert_eq!((xs[0], xs[3], xs[6]), (52.0, 52.0, 52.0));
    let set = text_xs(
        &table(|t| {
            t.set_text_alignment(2, Alignment::Left);
        })
        .unwrap(),
    );
    assert_eq!((xs[4], set[5]), (set[4], 352.0));
    // Most of the values decide: a price of N/A or none at all leaves the
    // prices on the right, and 500, a model of a car, is with the models.
    // Half of them are not most.
    let xs = text_xs(
        &table(|t| {
            let rows = [["N/A", "Panda", "7"], ["", "500", "A"], ["12.50", "Tipo", ""], ["(3)", "", " "]];
            t.set_table_rows(
                HEADER.iter().map(|s| s.to_string()).collect(),
                rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect(),
            );
        })
        .unwrap(),
    );
    assert!(xs[0] > 52.0 && xs[3] > 52.0, "{xs:?}");
    assert_eq!((xs[1], xs[2]), (252.0, 352.0));
}

/// The pages' contents of a table of `rows` rows
fn pages(rows: usize, setup: impl FnOnce(&mut BigTable)) -> Vec<String> {
    let (mut pdf, font) = pdf();
    pdf.set_title("Rows");
    let mut table = BigTable::new(font, font, (612.0, 200.0));
    let row = |i: usize| vec![format!("row {i}"), i.to_string(), "1".to_string()];
    table.set_table_rows(HEADER.iter().map(|s| s.to_string()).collect(), (0..rows).map(row).collect());
    setup(&mut table);
    table.complete(&mut pdf).unwrap();
    drop(table);
    // Each page is written as the next begins: its content is read back from
    // the finished PDF, the streams that draw text
    let bytes = pdfjet::pdf::joined(pdf.complete().unwrap());
    let text = String::from_utf8_lossy(&bytes).into_owned();
    text.split("endstream").filter(|s| s.contains(" Td\n")).map(str::to_string).collect()
}

#[test]
fn the_shading_starts_again_on_each_page_and_can_be_turned_off() {
    // The y of the shaded rows of each page: the same on all, the header first
    let shaded = |content: &str| -> Vec<String> {
        content.lines().filter(|l| l.ends_with(" re")).map(|l| l.split(' ').nth(1).unwrap().to_string()).collect()
    };
    let drawn = pages(60, |_| {});
    assert!(drawn.len() > 3);
    let first = shaded(&drawn[0]);
    assert!(first.len() > 3, "{first:?}");
    for page in &drawn[..drawn.len() - 1] {
        assert_eq!(shaded(page), first);
    }
    let none = pages(60, |t| {
        t.set_shading_color(pdfjet::page::TRANSPARENT);
    });
    assert!(none.iter().all(|p| shaded(p).is_empty()));
}

#[test]
fn the_footer_is_on_every_page_unless_it_is_left_out() {
    let footers = |pages: Vec<String>| pages.iter().filter(|p| p.contains("/Subtype /Footer")).count();
    let n = pages(60, |_| {}).len();
    assert_eq!(footers(pages(60, |_| {})), n);
    assert_eq!(
        footers(pages(60, |t| {
            t.set_footer("", None);
        })),
        0
    );
    // A drawing of the program's own takes its place
    assert_eq!(
        footers(pages(60, |t| {
            t.set_on_page(|_, _, _| {});
        })),
        0
    );
    assert!(
        table(|t| {
            t.set_footer_font_size(0.0);
        })
        .is_err()
    );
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

#[test]
fn a_field_too_long_wraps_unless_turned_off_and_a_transparent_border_draws_no_lines() {
    let long = |wrap: Option<bool>| {
        table(|t| {
            t.set_table_rows(vec!["Notes".into()], vec![vec!["word ".repeat(80)]]).set_column_widths(&[200.0]);
            if let Some(wrap) = wrap {
                t.set_wrap_text(wrap);
            }
        })
        .unwrap()
    };
    let (unset, cut) = (long(None), long(Some(false)));
    assert_eq!(unset, long(Some(true)));
    // The header, the one line of the row and the footer; the whole of the
    // text is the cell's description
    assert_eq!(text_xs(&cut).len(), 3, "{cut}");
    assert!(cut.contains("/TD <<") && text_xs(&unset).len() > 5, "{cut}");
    let none = table(|t| {
        t.set_border_color(pdfjet::page::TRANSPARENT);
    })
    .unwrap();
    assert_eq!(line_count(&none), 0);
}
