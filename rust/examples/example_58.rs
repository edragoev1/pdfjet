//! A purchase order, Example_58 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_58
mod office;
use office::*;

const NUMBER: &str = "2026-017";
const ADDRESS: &str = "12 Harbour Street\nPort Elgin, ON N0H 2C0";
/// The item, the vendor's code of it, how many, and the price in cents
const ITEMS: [(&str, &str, i64, i64); 4] = [
    ("Recycled paper, letter, 500 sheets", "PP-2201", 20, 850),
    ("Kraft envelopes, 9 x 12 in", "EN-0912", 200, 35),
    ("Shipping boxes, medium", "BX-0400", 50, 120),
    ("Packing tape, 48 mm x 50 m", "TP-4850", 12, 395),
];

fn main() {
    let mut d = Office::new(&format!("Purchase order {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let middle = (left + right) / 2.0;
    d.letterhead(
        SELLER,
        &format!("{ADDRESS}\nhello@example.com"),
        "Purchase order",
        &format!("PO No. {NUMBER}\nDate: 2026-10-05\nDeliver by: 2026-10-20"),
        0.5,
    );

    // The vendor, and where to ship, side by side
    d.heading("Vendor", left, 182.0);
    let vendor = "Harbour Paper Supply\n88 Dock Road\nOwen Sound, ON N4K 3T2";
    let y1 = d.block(vendor, left, 192.0, middle - left);
    d.heading("Ship to", middle, 182.0);
    let y2 = d.block(&format!("{SELLER}\n{ADDRESS}"), middle, 192.0, right - middle);

    let mut rows = vec![row(["Item", "Code", "Quantity", "Price", "Amount"])];
    rows.extend(ITEMS.iter().map(|i| vec![i.0.into(), i.1.into(), i.2.to_string(), money(i.3), money(i.2 * i.3)]));
    let end = d.table(&rows, &[45.0, 15.0, 12.0, 13.0, 15.0], &[2, 3, 4], y1.max(y2) + 24.0, MARGIN);

    let subtotal = ITEMS.iter().map(|i| i.2 * i.3).sum();
    let tax = percent_of(subtotal, 13);
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    let y = d.room(end + 22.0, 130.0);
    d.text_right(regular, 11.0, &format!("Subtotal: {}", money(subtotal)), right, y, BLACK, "P");
    d.text_right(regular, 11.0, &format!("HST 13%: {}", money(tax)), right, y + 15.0, BLACK, "P");
    d.text_right(semi_bold, 14.0, &format!("Total: {} CAD", money(subtotal + tax)), right, y + 43.0, BLACK, "P");
    let terms = "Please quote the PO number on your invoice and packing slip. Payment within 30 days of delivery.";
    let y = d.paragraph(terms, left, y + 64.0, width);
    d.text(regular, 11.0, "Approved by: Dana Whitfield, Design Lead", left, y + 28.0, BLACK, "P");

    d.page_numbers(52.0);
    d.save("Example_58.pdf");
}
