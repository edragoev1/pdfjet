//! An invoice, Example_53 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_53
mod office;
use office::*;

const NUMBER: &str = "2026-042";
/// Description, quantity, unit price in cents
const ITEMS: [(&str, i64, i64); 5] = [
    ("Layout of the annual report, 48 pages", 1, 120000),
    ("Accessible PDF/UA edition", 1, 40000),
    ("Charts redrawn from the spreadsheets", 6, 4500),
    ("Printed copies, saddle stitched", 50, 600),
    ("Courier to Toronto", 1, 3850),
];

fn main() {
    let mut d = Office::new(&format!("Invoice {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let numbers = format!("No. {NUMBER}\nDate: 2026-09-25\nDue: 2026-10-25");
    d.letterhead(SELLER, SELLER_ADDRESS, "Invoice", &numbers, 0.5);
    d.heading("Bill to", left, 182.0);
    d.block("Contoso Books\n400 King Street West\nToronto, ON M5V 1K4", left, 192.0, 250.0);

    let (rows, subtotal) = items_table(&ITEMS);
    let end = d.table(&rows, &[55.0, 15.0, 15.0, 15.0], &[1, 2, 3], 260.0, MARGIN);

    let tax = percent_of(subtotal, 13);
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    let y = d.room(end + 22.0, 90.0);
    d.text_right(regular, 11.0, &format!("Subtotal: {}", money(subtotal)), right, y, BLACK, "P");
    d.text_right(regular, 11.0, &format!("HST 13%: {}", money(tax)), right, y + 15.0, BLACK, "P");
    d.text_right(semi_bold, 14.0, &format!("Total: {} CAD", money(subtotal + tax)), right, y + 43.0, BLACK, "P");
    d.block("Payment by bank transfer within 30 days. Thank you for your business.", left, y + 64.0, width);

    d.page_numbers(52.0);
    d.save("Example_53.pdf");
}
