//! A customer feedback card, Example_68 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_68
mod office;
use office::BLACK;
use office::form::{Form, GAP};
use pdfjet::font::f;

const SHOP: &str = "Harbor Lane Bicycles";
const RETURN_TO: &str = "Leave the card at the counter, or mail it to Harbor Lane \
                         Bicycles, 72 Harbor Lane, Mystic, CT 06355. Thank you.";
/// The questions of the rating grid, each rated from 1 to 5
const RATINGS: [&str; 4] = [
    "Quality of the work or the product", "Service: friendly, clear, on time", "Value for money",
    "Your visit overall *",
];
/// Where the grid's first column of buttons starts, after the margin, and
/// how far apart the columns are
const SCALE_LEFT: f64 = 250.0;
const SCALE_STEP: f64 = 54.0;

fn main() {
    let mut form = Form::new("Customer feedback", SHOP, "en-US", 44.0);
    let y =
        form.start("How did we do?", "Two minutes of your time help us do better. Every card is read by the owner.");
    let (left, regular, italic) = (form.left, form.office.regular, form.italic);

    // Your visit: the date, and what it was for, any of three
    let y = form.heading("Your visit", "H2", 14.0, y + 46.0);
    let third = f((form.width - 2.0 * GAP) / 3.0);
    form.field("Date of your visit", left, y, third);
    let mut x = f(f(left + third) + GAP);
    form.label("What did you come for?", x, y);
    for reason in ["A purchase", "A repair or a service", "Advice"] {
        x = f(form.check_at(reason, x, y + 21.0) + 12.0);
    }
    let y = f(y + 64.0);

    // Your ratings: what 1 and 5 mean, then a row for each question
    let y = form.heading("Your ratings", "H2", 14.0, y + 18.0);
    let ascent = form.office.pdf.fonts[italic].get_ascent(10.0);
    form.office.text(italic, 10.0, "1 is poor, 5 is excellent.", left, y + ascent, BLACK, "P");
    let mut y = f(y + 22.0);
    let ascent = form.office.pdf.fonts[regular].get_ascent(11.0);
    for question in RATINGS {
        form.office.text(regular, 11.0, question, left, y + ascent, BLACK, "P");
        for i in 0..5 {
            form.radio(&(i + 1).to_string(), left + SCALE_LEFT + i as f64 * SCALE_STEP, y);
        }
        form.rule(y + 21.0);
        y = f(y + 28.0);
    }

    form.label("Would you recommend us to a friend?", left, y + 6.0);
    form.radios(&["Yes, gladly", "Probably", "Not sure", "No"], left, y + 24.0, 18.0);
    let y = f(y + 56.0);

    // In the customer's words
    let y = form.lines("What did we do well?", y, 2);
    let y = form.lines("What could we do better?", y, 2);
    form.check("You may quote me, without my name", y);
    form.check_at("Please contact me about my answers", form.right_half(), y);
    form.pair("Name", "Email or phone", y + 30.0);
    form.foot(RETURN_TO, 36.0);
    form.save("Example_68.pdf");
}
