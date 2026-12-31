//! A credit note, Example_67 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_67
mod office;
use office::*;

const NUMBER: &str = "CN-2026-007";
const INVOICE: &str = "2026-042";
const ITEMS: [(&str, i64, i64); 1] = [("Printed copies returned, damaged in delivery", 10, 600)];

fn main() {
    let mut d = Office::new(&format!("Credit note {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let middle = (left + right) / 2.0;
    let numbers = format!("No. {NUMBER}\nDate: 2026-10-05\nFor invoice {INVOICE}");
    d.letterhead(SELLER, SELLER_ADDRESS, "Credit note", &numbers, 0.5);

    // The customer, and the invoice corrected and why, side by side
    d.heading("Credit to", left, 182.0);
    let y1 = d.block("Contoso Books\n400 King Street West\nToronto, ON M5V 1K4", left, 192.0, middle - left);
    d.heading(&format!("Invoice {INVOICE} of 2026-09-25"), middle, 182.0);
    let reason = "Ten printed copies were damaged in delivery and returned.";
    let y2 = d.block(reason, middle, 192.0, right - middle);

    let (rows, subtotal) = items_table(&ITEMS);
    let end = d.table(&rows, &[55.0, 15.0, 15.0, 15.0], &[1, 2, 3], y1.max(y2) + 24.0, MARGIN);

    let tax = percent_of(subtotal, 13);
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    let y = d.room(end + 22.0, 90.0);
    d.text_right(regular, 11.0, &format!("Subtotal: {}", money(subtotal)), right, y, BLACK, "P");
    d.text_right(regular, 11.0, &format!("HST 13%: {}", money(tax)), right, y + 15.0, BLACK, "P");
    let credit = format!("Total credit: {} CAD", money(subtotal + tax));
    d.text_right(semi_bold, 14.0, &credit, right, y + 43.0, BLACK, "P");
    let then = "This amount is taken off your next invoice, or refunded to you on request. We are sorry for the \
                damaged copies.";
    d.block(then, left, y + 64.0, width);

    d.page_numbers(52.0);
    d.save("Example_67.pdf");
}
