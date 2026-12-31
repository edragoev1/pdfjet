//! A business letter, Example_59 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_59
mod office;
use office::*;
use pdfjet::text_block::{Alignment, TextBlock};

const SUBJECT: &str = "Your annual report, accessible edition";
const PARAGRAPHS: [&str; 3] = [
    "Thank you for choosing us for this year's annual report. The printed copies are on their way, and the \
     accessible PDF edition is on the USB drive enclosed.",
    "The PDF meets the PDF/UA standard, so screen readers read it in the right order, with every picture \
     described. If any of your readers has trouble with it, tell us and we will fix it at no charge.",
    "Our invoice for the work is enclosed. We look forward to working with you again.",
];
/// The space between the parts of the letter, and between its paragraphs
const GAP: f64 = 14.0;

fn main() {
    let mut d = Office::new(SUBJECT, SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    // The text at x and y, its lines a quarter apart; where it ends
    let part = |d: &mut Office, text: &str, y: f64| d.block_of(text, left, y, width, 1.25, Alignment::Left);

    d.text(d.semi_bold, 16.0, SELLER, left, 64.0, BLACK, "P");
    let y = part(&mut d, "12 Harbour Street\nPort Elgin, ON N0H 2C0\nhello@example.com", 80.0) + GAP;
    d.rule(left, right, y, RULE, 0.5);

    // The date in words, so that 10/12 is not read as the 10th of December
    let y = part(&mut d, "September 25, 2026", y + 2.0 * GAP);
    let y = part(&mut d, "Ms. Priya Raman\nContoso Books\n400 King Street West\nToronto, ON M5V 1K4", y + GAP);

    // The subject, the heading of the letter for a screen reader
    let mut subject = TextBlock::new(d.semi_bold, 12.0, SUBJECT);
    subject.structure_type = "H1".into();
    subject.set_location(left, y + GAP);
    subject.set_size(width, 0.0);
    let mut y = subject.draw_on(&mut d.page()).1;

    for text in ["Dear Ms. Raman,"].iter().chain(&PARAGRAPHS).chain(&["Sincerely,"]) {
        y = part(&mut d, text, y + GAP);
    }
    // Room to sign by hand, and the name under it
    y = part(&mut d, "Dana Whitfield\nDesign Lead, Northwind Studio", y + 3.0 * GAP);
    part(&mut d, "Enclosures: Invoice 2026-042, USB drive", y + 2.0 * GAP);
    d.save("Example_59.pdf");
}
