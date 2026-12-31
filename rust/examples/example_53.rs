//! An invoice, Example_53 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_53
use pdfjet::page::Page;
use pdfjet::page::point;
use pdfjet::path::Path as Line;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::table::{Cell, CellAlignment, Side, Table};
use pdfjet::text_block::{Alignment, TextBlock};
use pdfjet::text_line::TextLine;

const NUMBER: &str = "2026-042";
const BLUE: i64 = 0x1f58b0;
const RULE: i64 = 0xdde1e8;
const HEADER: i64 = 0xe3edf9;
const BORDER: i64 = 0x4d4d4d;
const MARGIN: f64 = 48.0;
const FOOTER_ROOM: f64 = 80.0;
/// Description, quantity, unit price in cents
const ITEMS: [(&str, i64, i64); 5] = [
    ("Layout of the annual report, 48 pages", 1, 120000),
    ("Accessible PDF/UA edition", 1, 40000),
    ("Charts redrawn from the spreadsheets", 6, 4500),
    ("Printed copies, saddle stitched", 50, 600),
    ("Courier to Toronto", 1, 3850),
];

fn money(cents: i64) -> String {
    let (d, c) = (cents / 100, cents % 100);
    if d >= 1000 { format!("{},{:03}.{c:02}", d / 1000, d % 1000) } else { format!("{d}.{c:02}") }
}

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title(&format!("Invoice {NUMBER}"));
    pdf.set_language("en-CA");
    let read = |name: &str| std::fs::read(format!("rust/fonts/IBMPlexSans/IBMPlexSans-{name}.otf")).unwrap();
    let regular = pdf.add_font(read("Regular").into()).unwrap();
    let semi_bold = pdf.add_font(read("SemiBold").into()).unwrap();
    let subtotal: i64 = ITEMS.iter().map(|i| i.1 * i.2).sum();
    let tax = (subtotal * 13 + 50) / 100;
    let (left, right) = (MARGIN, 612.0 - MARGIN);

    let page = pdf.new_page(612.0, 792.0).unwrap();
    let line = |font, size, text: &str, x, y, color, tag: &str| {
        let mut t = TextLine::new(font, size, text);
        t.set_location(x, y);
        t.set_text_color(color);
        t.set_decoration_color(color);
        if !tag.is_empty() {
            t.structure_type = tag.into();
        }
        t
    };
    let block = |text: &str, x, y, w, alignment| {
        let mut b = TextBlock::new(regular, 11.0, text);
        b.set_location(x, y);
        b.set_size(w, 0.0);
        b.set_text_color(0);
        b.alignment = alignment;
        b
    };
    line(semi_bold, 16.0, "Northwind Studio", left, 64.0, 0, "").draw_on(&mut pdf.page(page));
    block(
        "12 Harbour Street\nPort Elgin, ON N0H 2C0\nhello@example.com\nHST 81234 5678 RT0001",
        left,
        80.0,
        250.0,
        Alignment::Left,
    )
    .draw_on(&mut pdf.page(page));
    let mut title = line(semi_bold, 26.0, "Invoice", 0.0, 72.0, BLUE, "H1");
    let w = title.get_width(&pdf.fonts);
    title.set_location(right - w, 72.0);
    title.draw_on(&mut pdf.page(page));
    block(&format!("No. {NUMBER}\nDate: 2026-09-25\nDue: 2026-10-25"), right - 200.0, 94.0, 200.0, Alignment::Right)
        .draw_on(&mut pdf.page(page));
    let rule = Line { points: vec![point(left, 148.0), point(right, 148.0)], color: RULE, ..Line::default() };
    rule.draw_on(&mut pdf.page(page));
    line(semi_bold, 12.0, "Bill to", left, 182.0, 0, "H2").draw_on(&mut pdf.page(page));
    block("Contoso Books\n400 King Street West\nToronto, ON M5V 1K4", left, 192.0, 250.0, Alignment::Left)
        .draw_on(&mut pdf.page(page));

    let row = |font, texts: [String; 4]| -> Vec<Cell> {
        texts
            .iter()
            .map(|t| {
                let mut c = Cell::new(font, 11.0, t.chars().map(|c| c as u32).collect());
                for side in [Side::Left, Side::Right] {
                    c.set_padding(side, 4.0);
                }
                for side in [Side::Top, Side::Bottom] {
                    c.set_padding(side, 3.0);
                }
                c.border_width = 0.5;
                c
            })
            .collect()
    };
    let mut rows = vec![row(semi_bold, ["Description", "Quantity", "Price", "Amount"].map(String::from))];
    rows.extend(ITEMS.iter().map(|i| row(regular, [i.0.into(), i.1.to_string(), money(i.2), money(i.1 * i.2)])));
    let mut table = Table::new(rows);
    pdf.fonts[semi_bold].size = 11.0;
    table.set_header_row_style(&pdf.fonts, semi_bold, 0, HEADER);
    table.set_cell_border_color(BORDER);
    table.set_column_widths_in_percent(&[55.0, 15.0, 15.0, 15.0]);
    table.set_width(right - left).unwrap();
    for column in 1..4 {
        table.set_text_alignment(column, CellAlignment::Right);
    }
    table.set_location(left, MARGIN);
    table.set_first_page_top_margin(260.0);
    table.set_bottom_margin(FOOTER_ROOM);
    let mut pages: Vec<Page> = vec![pdf.pages.pop().unwrap()];
    let end = table.draw_on_pages_from(&mut pdf, &mut pages, 0, (612.0, 792.0)).unwrap();
    let mut pages = pages.into_iter();
    pdf.pages.extend(pages.next());
    let mut on = page;
    for p in pages {
        on = pdf.add_page(p);
    }
    let mut y = end + 22.0;
    if y + 90.0 > 792.0 - FOOTER_ROOM {
        on = pdf.new_page(612.0, 792.0).unwrap();
        y = 64.0;
    }
    for (font, size, text, y) in [
        (regular, 11.0, format!("Subtotal: {}", money(subtotal)), y),
        (regular, 11.0, format!("HST 13%: {}", money(tax)), y + 15.0),
        (semi_bold, 14.0, format!("Total: {} CAD", money(subtotal + tax)), y + 43.0),
    ] {
        let mut t = line(font, size, &text, 0.0, y, 0, "");
        let w = t.get_width(&pdf.fonts);
        t.set_location(right - w, y);
        t.draw_on(&mut pdf.page(on));
    }
    block(
        "Payment by bank transfer within 30 days. Thank you for your business.",
        left,
        y + 64.0,
        right - left,
        Alignment::Left,
    )
    .draw_on(&mut pdf.page(on));
    let n = pdf.pages.len();
    for i in 0..n {
        let mut t = line(regular, 10.0, &format!("Page {} of {n}", i + 1), 0.0, 740.0, 0, "");
        let w = t.get_width(&pdf.fonts);
        t.set_location(right - w, 740.0);
        let mut p = pdf.page(i);
        p.add_artifact_bmc();
        t.draw_on(&mut p);
        p.add_emc();
    }
    std::fs::write("Example_53.pdf", joined(pdf.complete().unwrap())).unwrap();
}
