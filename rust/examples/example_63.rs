//! An appointment request form, Example_63 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_63
mod office;
use office::MARGIN;
use office::form::{Form, GAP, LINE_HEIGHT};
use pdfjet::font::f;
use pdfjet::page::color_to_rgb;
use pdfjet::radio_button::RadioButton;
use pdfjet::rect::draw_rect_on;

const OFFICE: &str = "Maple Lane Accounting";
const CONTACT: &str = "Maple Lane Accounting, 85 Mill Street, Elora, ON N0B 1S0. \
                       Phone 519-555-0142, or email appointments@example.com.";
const SHADE: i64 = 0xf1f3f6;

fn main() {
    let mut form = Form::new("Appointment request", OFFICE, "en-CA", MARGIN);
    let y = form.start(
        "Book an appointment",
        "Tell us when suits you, and we will confirm by email or phone within one working day.",
    );
    let (left, right, half, width) = (form.left, form.right_half(), form.half, form.width);

    // Who you are and how to reach you
    let y = form.heading("Your details", "H2", 14.0, y + 46.0);
    let y = form.lines("Full name *", y, 1);
    let y = form.pair("Email *", "Phone", y);

    // The appointment. The two choices share a row, and the next row starts
    // under the one that took more lines
    let y = form.heading("The appointment", "H2", 14.0, y + 18.0);
    let reasons = ["First consultation", "Follow-up", "Review of a document", "Other"];
    let end = choice(&mut form, "What is it for? *", left, y, half, &reasons);
    let y = end.max(choice(&mut form, "Preferred time", right, y, half, &["Morning", "Afternoon", "Evening"]));
    let y = form.pair("Preferred date *", "Another date that works", y);
    let ways = ["In person", "Video call", "Phone call"];
    let y = choice(&mut form, "How would you like to meet?", left, y, width, &ways);
    let y = form.lines("Anything we should know before we meet", y, 3);
    form.check("Send me a reminder the day before", y);

    // The office fills in the rest when it books the time, so its part is at
    // the foot of the page, on a shade, an artifact, that sets it apart
    let office = form.office.size.1 - 132.0;
    let shade = Some(color_to_rgb(SHADE));
    draw_rect_on(&mut form.office.page(), left - 8.0, office - 8.0, width + 16.0, 84.0, 0.0, shade, None, 0.0);
    form.heading("For office use", "H2", 12.0, office + 8.0);
    let third = (width - 2.0 * GAP) / 3.0;
    for (i, text) in ["Booked for", "With", "Confirmed by, and how"].iter().enumerate() {
        form.field(text, left + i as f64 * (third + GAP), office + 18.0, third);
    }
    form.foot(CONTACT, 36.0);
    form.save("Example_63.pdf");
}

/// A question of a few answers: its label at y and a radio button for each
/// answer under it, left to right. A button that would pass the width goes
/// to the start of the next line. Where the next row starts
fn choice(form: &mut Form, text: &str, x: f64, y: f64, width: f64, answers: &[&str]) -> f64 {
    form.label(text, x, y);
    let (mut left, mut top) = (x, f(y + 18.0));
    for answer in answers {
        let mut button = RadioButton::new(form.office.regular, 11.0, answer);
        button.set_location(left, top);
        if button.end(&form.office.pdf.fonts).0 > x + width && left > x {
            left = x;
            top = f(top + LINE_HEIGHT);
        }
        left = f(form.radio(answer, left, top).0 + 12.0);
    }
    f(top + LINE_HEIGHT + 10.0)
}
