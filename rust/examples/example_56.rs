//! A statement of account, Example_56 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_56
mod office;
use office::*;

/// The date, what it was, the charge and the credit in cents: one is zero
const ENTRIES: [(&str, &str, i64, i64); 4] = [
    ("2026-09-25", "Invoice 2026-042, annual report", 249561, 0),
    ("2026-10-05", "Credit note CN-2026-007", 0, 6780),
    ("2026-10-20", "Payment, thank you", 0, 100000),
    ("2026-10-28", "Invoice 2026-051, display stand", 45200, 0),
];

fn main() {
    let mut d = Office::new("Statement of account, 2026-10-31", SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    d.text(d.semi_bold, 16.0, SELLER, left, 64.0, BLACK, "P");
    d.block(SELLER_ADDRESS, left, 80.0, 250.0);
    d.text_right(d.semi_bold, 26.0, "Statement", right, 72.0, BLUE, "H1");
    d.numbers("Date: 2026-10-31\nPeriod: 2026-09-01 to 2026-10-31", 250.0);
    d.rule(left, right, 148.0, RULE, 0.5);
    d.heading("Account", left, 182.0);
    let y = d.block("Contoso Books\n400 King Street West\nToronto, ON M5V 1K4", left, 192.0, 250.0) + 24.0;

    // The lines, each with the balance after it, the first the balance
    // brought forward, so that the column adds up from the top. A line has a
    // charge or a credit, and the other is left empty rather than 0.00
    let or_empty = |cents| if cents == 0 { String::new() } else { money(cents) };
    let mut balance = 0;
    let mut rows = vec![
        row(["Date", "Description", "Charges", "Credits", "Balance"]),
        row(["2026-09-01", "Balance forward", "", "", &money(balance)]),
    ];
    for (date, text, charge, credit) in ENTRIES {
        balance += charge - credit;
        rows.push(vec![date.into(), text.into(), or_empty(charge), or_empty(credit), money(balance)]);
    }
    let end = d.table(&rows, &[16.0, 36.0, 16.0, 16.0, 16.0], &[2, 3, 4], y, MARGIN);

    let y = d.room(end + 30.0, 70.0);
    d.text_right(d.semi_bold, 14.0, &format!("Balance due: {} CAD", money(balance)), right, y, BLACK, "P");
    let pay = "Please pay the balance by 2026-11-30, by bank transfer. If a payment has crossed with this statement, \
               thank you, and please disregard it.";
    d.paragraph(pay, left, y + 22.0, width);

    d.page_numbers(52.0);
    d.save("Example_56.pdf");
}
