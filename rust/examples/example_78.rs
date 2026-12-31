//! A pro forma invoice, Example_78 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_78
mod office;
use office::*;

const NUMBER: &str = "PF-2026-012";
const VALID_UNTIL: &str = "2026-12-02";
const ITEMS: [(&str, i64, i64); 3] = [
    ("Art prints, A3, numbered edition", 40, 3500),
    ("Archival portfolio boxes", 4, 4500),
    ("Shipping, insured", 1, 12000),
];

fn main() {
    let mut d = Office::new(&format!("Pro forma invoice {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let half = width / 2.0;
    d.text(d.semi_bold, 16.0, SELLER, left, 64.0, BLACK, "P");
    d.block(SELLER_ADDRESS, left, 80.0, 250.0);
    d.text_right(d.semi_bold, 22.0, "Pro forma invoice", right, 70.0, BLUE, "H1");
    d.numbers(&format!("No. {NUMBER}\nDate: 2026-11-02\nValid until: {VALID_UNTIL}"), 200.0);
    d.rule(left, right, 148.0, RULE, 0.5);

    // Who pays, on the left, and where the goods go, on the right
    for (heading, address, x) in [
        ("Bill to", "Fabrikam Press\n18 Rue des Lilas\n75011 Paris, France", left),
        ("Ship to", "Fabrikam Press, warehouse\n4 Avenue de l'Europe\n94200 Ivry-sur-Seine, France", left + half),
    ] {
        d.heading(heading, x, 182.0);
        d.block(address, x, 192.0, half - 12.0);
    }

    // Exported, the goods carry no sales tax
    let (rows, total) = items_table(&ITEMS);
    let end = d.table(&rows, &[55.0, 15.0, 15.0, 15.0], &[1, 2, 3], 260.0, MARGIN);

    let y = d.room(end + 22.0, 110.0);
    d.text_right(d.semi_bold, 14.0, &format!("Total: {} CAD", money(total)), right, y + 14.0, BLACK, "P");
    let y = d.block("Country of origin: Canada\nWeight: 18 kg, in 2 parcels", left, y, half);
    let terms = format!(
        "Not a tax invoice: the goods are shipped when this amount is received, by bank transfer, and the invoice \
         is sent with them. Prices are valid until {VALID_UNTIL}."
    );
    d.block(&terms, left, y + 16.0, width);

    d.page_numbers(52.0);
    d.save("Example_78.pdf");
}
