//! A quote, Example_54 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_54
mod office;
use office::*;

const NUMBER: &str = "Q-2026-017";
const DAY_RATE: i64 = 80000;
/// What is done, and in how many days
const WORK: [(&str, i64); 4] = [
    ("Discovery and a plan of the content", 1),
    ("Design of the layout and the cover", 3),
    ("Layout of 40 pages, two rounds of changes", 4),
    ("Accessible PDF/UA edition, checked page by page", 1),
];
const GAP: f64 = 14.0;

fn main() {
    let mut d = Office::new(&format!("Quote {NUMBER}"), SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    d.letterhead(
        SELLER,
        SELLER_ADDRESS,
        "Quote",
        &format!("No. {NUMBER}\nDate: 2026-10-05\nValid until: 2026-11-04"),
        1.0,
    );

    // Who the quote is for, and the project, side by side: the taller of the
    // two decides where the next part starts
    let middle = (left + right) / 2.0;
    d.heading("Prepared for", left, 182.0);
    let customer = "Tamarack Hill Community Theatre\n27 Mill Street\nOwen Sound, ON N4K 2A1";
    let y1 = d.paragraph(customer, left, 192.0, middle - left - GAP);
    d.heading("Project", middle, 182.0);
    let project =
        "The program book of the 2027 season: its design, a layout of 40 pages, and an accessible PDF/UA edition.";
    let y2 = d.paragraph(project, middle, 192.0, right - middle);
    let thanks =
        "Thank you for asking us. Below is what we propose, and what it costs. Prices are in Canadian dollars.";
    let y = d.paragraph(thanks, left, y1.max(y2) + GAP, width);

    let mut rows = vec![row(["Work", "Days", "Rate", "Amount"])];
    rows.extend(WORK.iter().map(|w| vec![w.0.into(), w.1.to_string(), money(DAY_RATE), money(w.1 * DAY_RATE)]));
    let end = d.table(&rows, &[55.0, 15.0, 15.0, 15.0], &[1, 2, 3], y + GAP, MARGIN);

    // The tax is rounded to the cent once, on the subtotal, and the deposit
    // is a share of the total with tax. All of it stays together, about 300
    // points, on a page of its own when it no longer fits under the table
    let subtotal = WORK.iter().map(|w| w.1 * DAY_RATE).sum();
    let tax = percent_of(subtotal, 13);
    let total = subtotal + tax;
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    let y = d.room(end + 22.0, 300.0);
    d.text_right(regular, 11.0, &format!("Subtotal: {}", money(subtotal)), right, y, BLACK, "P");
    d.text_right(regular, 11.0, &format!("HST 13%: {}", money(tax)), right, y + 15.0, BLACK, "P");
    d.text_right(semi_bold, 14.0, &format!("Total: {} CAD", money(total)), right, y + 43.0, BLACK, "P");
    let deposit = format!("Deposit, 30%: {}", money(percent_of(total, 30)));
    d.text_right(regular, 11.0, &deposit, right, y + 62.0, BLACK, "P");

    d.heading("Terms", left, y + 100.0);
    let terms = format!(
        "This quote is valid for 30 days. A deposit of 30% starts the work, and the rest is due on delivery. \
         Two rounds of changes are included; more are {} a day. The work takes about four weeks from the deposit.",
        money(DAY_RATE)
    );
    let y = d.paragraph(&terms, left, y + 110.0, width) + 2.0 * GAP + 6.0;
    d.heading("Acceptance", left, y);
    let accept = "To accept this quote, sign below and send it back to us, with the deposit.";
    let y = d.paragraph(accept, left, y + 10.0, width) + 48.0;

    // A line to sign on and one to date, each with its label under it
    let date_x = left + 0.6 * width;
    d.rule(left, date_x - GAP, y, GRAY, 0.75);
    d.rule(date_x, right, y, GRAY, 0.75);
    d.text(regular, 10.0, "Name and signature", left, y + 14.0, GRAY, "P");
    d.text(regular, 10.0, "Date", date_x, y + 14.0, GRAY, "P");

    d.page_numbers(52.0);
    d.save("Example_54.pdf");
}
