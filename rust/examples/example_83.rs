//! A sign-up sheet to write on by hand, Example_83 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_83
mod office;
use office::*;
use pdfjet::table::{CellAlignment, Table};

const ORGANIZATION: &str = "Harbourview Food Bank";
const INTRO: &str = "Thank you for offering your time. Write your name and how to reach you, and tick the times you \
    are free: the mornings, afternoons and evenings are those of weekdays. Under \"Help with\", write what you would \
    like to do: sorting, the front desk, driving, or anything. Our coordinator calls you within a week.";
const COLUMNS: [&str; 8] =
    ["No.", "Name", "Phone or email", "Mornings", "Afternoons", "Evenings", "Weekends", "Help with"];

fn main() {
    let mut d = Office::new("Volunteer sign-up", ORGANIZATION, (792.0, 612.0));
    let (left, right, width) = (d.left, d.right, d.width());
    d.pdf.fonts[d.semi_bold].size = 10.0;
    d.text(d.semi_bold, 20.0, "Volunteer sign-up", left, 62.0, BLUE, "H1");
    let event = format!("{ORGANIZATION} · Holiday food drive, December 5 to 19, 2026");
    d.text_right(d.regular, 11.0, &event, right, 62.0, BLACK, "P");
    let y = d.paragraph(INTRO, left, 74.0, width) + 12.0;
    d.rule(left, right, y, RULE, 0.5);

    // A header row, and numbered empty rows to write in, about as tall as a
    // box of a form
    let mut rows = vec![COLUMNS.map(|text| cell(d.semi_bold, 10.0, text, 5.0, 4.0)).to_vec()];
    for i in 1..=13 {
        let mut row = vec![cell(d.regular, 11.0, &i.to_string(), 5.0, 7.0)];
        row.resize_with(COLUMNS.len(), || cell(d.regular, 11.0, "", 5.0, 7.0));
        rows.push(row);
    }
    let mut table = Table::new(rows);
    table.set_header_row_style(&d.pdf.fonts, d.semi_bold, BLACK, HEADER);
    table.set_cell_border_color(BORDER);
    table.set_column_widths_in_percent(&[5.0, 22.0, 22.0, 9.0, 9.0, 9.0, 9.0, 15.0]);
    table.set_width(width).unwrap();
    table.set_text_alignment(0, CellAlignment::Right);
    table.set_text_color_in_column(0, DIM_GRAY);
    table.set_location(left, 48.0);
    table.set_first_page_top_margin(y + 16.0);
    table.set_bottom_margin(56.0);
    d.draw_table(&mut table);

    d.page_numbers(30.0);
    d.save("Example_83.pdf");
}
