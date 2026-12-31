//! A delivery note, Example_57 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_57
mod office;
use office::*;

const NUMBER: &str = "D-2026-064";
/// The item, how many were ordered and are delivered, and the weight of one
/// in grams
const ITEMS: [(&str, i64, i64, i64); 2] =
    [("Annual report, printed copy, saddle stitched", 50, 50, 260), ("Display stand for the lobby", 1, 0, 3800)];

fn main() {
    let mut d = Office::new(&format!("Delivery note {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let middle = (left + right) / 2.0;
    d.letterhead(
        SELLER,
        "12 Harbour Street\nPort Elgin, ON N0H 2C0\nhello@example.com",
        "Delivery note",
        &format!("No. {NUMBER}\nDate: 2026-09-24\nYour order: CB-PO-3310"),
        1.0,
    );

    // Where the goods go, and how they travel, side by side
    d.heading("Deliver to", left, 182.0);
    let to = "Contoso Books\nAttn: Receiving\n400 King Street West\nToronto, ON M5V 1K4";
    let y1 = d.block(to, left, 192.0, middle - left);
    d.heading("Shipment", middle, 182.0);
    let grams: i64 = ITEMS.iter().map(|i| i.2 * i.3).sum();
    let shipment = format!("2 boxes, {:.1} kg\nHarbourline Courier, tracking HC 4471 2290", grams as f64 / 1000.0);
    let y2 = d.block(&shipment, middle, 192.0, right - middle);

    let mut rows = vec![row(["Item", "Ordered", "Delivered"])];
    for (item, ordered, delivered, _) in ITEMS {
        let to_follow = ordered - delivered;
        let delivered =
            if to_follow > 0 { format!("{delivered} ({to_follow} to follow)") } else { delivered.to_string() };
        rows.push(vec![item.into(), ordered.to_string(), delivered]);
    }
    let end = d.table(&rows, &[60.0, 15.0, 25.0], &[1, 2], y1.max(y2) + 24.0, MARGIN);

    // The note and the line to sign on stay together
    let y = d.room(end + 22.0, 110.0);
    let check = "Please check the goods on arrival and tell us within 5 days if anything is missing or damaged.";
    let y = d.paragraph(check, left, y, width);
    let received = "Received in good order by (name, signature and date):";
    d.text(d.regular, 11.0, received, left, y + 30.0, BLACK, "P");
    d.rule(left, left + 0.6 * width, y + 74.0, GRAY, 0.75);

    d.page_numbers(52.0);
    d.save("Example_57.pdf");
}
