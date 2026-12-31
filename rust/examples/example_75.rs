//! A membership application form, Example_75 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_75
mod office;
use office::MARGIN;
use office::form::{Form, GAP};
use pdfjet::font::f;

const CLUB: &str = "Riverbend Community Garden";
const RETURN_TO: &str = "Please bring the form to the garden shed on a Saturday \
                         morning, or mail it to 85 Mill Road, Elora, ON N0B 1S0.";
/// The kinds of membership and their fees for a year, in dollars
const KINDS: [(&str, i64); 3] = [("Individual", 40), ("Family", 70), ("Student", 20)];

fn main() {
    let mut form = Form::new("Membership application", CLUB, "en-CA", MARGIN);
    let y = form.start(
        "Membership application",
        &format!("Join {CLUB} for a year. Fill in this form and send it back with your first payment."),
    );
    let (left, half) = (form.left, form.half);

    let y = form.heading("About you", "H2", 14.0, y + 46.0);
    let y = form.pair("First name *", "Last name *", y);
    let y = form.lines("Street address", y, 1);
    // City, province and postal code: 40, 30 and 30 percent of the row
    let row = form.width - 2.0 * GAP;
    let (city, rest) = (f(f(0.4) * row), f(f(0.3) * row));
    let second = f(f(left + city) + GAP);
    form.field("City", left, y, city);
    form.field("Province or state", second, y, rest);
    let y = form.field("Postal code", f(second + rest) + GAP, y, rest);
    let y = form.pair("Email *", "Phone", y);

    // The membership: its kind, one of three, with the fee of each
    let y = form.heading("Your membership", "H2", 14.0, y + 18.0);
    form.label("Membership *", left, y);
    let kinds = KINDS.map(|(kind, fee)| format!("{kind}, ${fee}"));
    form.radios(&kinds.each_ref().map(String::as_str), left + 96.0, y - 1.0, 24.0);
    let y = form.field("Start date *", left, y + 30.0, half);
    let y = form.lines("What would you like to take part in?", y, 2);

    // The newsletter, the rules, and the signature under them
    form.check("Send me the monthly newsletter by email", y);
    form.check("I agree to the members' rules and sign below. *", y + 20.0);
    form.signature("Signature *", "Date *", y + 50.0);
    form.foot(RETURN_TO, 36.0);
    form.save("Example_75.pdf");
}
