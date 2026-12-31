//! A receipt, Example_55 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_55
mod office;
use office::*;

const NUMBER: &str = "R-2026-118";
const DATE: &str = "2026-10-02";
const ITEMS: [(&str, i64, i64); 3] = [
    ("Logo and business card", 1, 45000),
    ("Business cards, 250", 2, 6000),
    ("Flyers, 500, color, both sides", 1, 18000),
];

fn main() {
    let mut d = Office::new(&format!("Receipt {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let middle = (left + right) / 2.0;
    d.letterhead(SELLER, SELLER_ADDRESS, "Receipt", &format!("No. {NUMBER}\nDate: {DATE}"), 0.5);

    // Who paid, and how, side by side
    d.heading("Received from", left, 182.0);
    let customer = "Juniper & Pine Bakery\n9 Goderich Street\nPort Elgin, ON N0H 2C4";
    let y1 = d.block(customer, left, 192.0, middle - left);
    d.heading("Paid", middle, 182.0);
    let paid = format!("Credit card ending in 4417 on {DATE}\nFor invoice No. 2026-048");
    let y2 = d.block(&paid, middle, 192.0, right - middle);

    let (rows, subtotal) = items_table(&ITEMS);
    let end = d.table(&rows, &[55.0, 15.0, 15.0, 15.0], &[1, 2, 3], y1.max(y2) + 24.0, MARGIN);

    let tax = percent_of(subtotal, 13);
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    let y = d.room(end + 22.0, 90.0);
    d.text_right(regular, 11.0, &format!("Subtotal: {}", money(subtotal)), right, y, BLACK, "P");
    d.text_right(regular, 11.0, &format!("HST 13%: {}", money(tax)), right, y + 15.0, BLACK, "P");
    d.text_right(semi_bold, 14.0, &format!("Paid: {} CAD", money(subtotal + tax)), right, y + 43.0, BLACK, "P");
    d.block("Thank you for your payment. Keep this receipt for your records.", left, y + 64.0, width);

    d.page_numbers(52.0);
    d.save("Example_55.pdf");
}
