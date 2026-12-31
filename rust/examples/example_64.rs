//! A new client form, Example_64 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_64
mod office;
use office::MARGIN;
use office::form::{BOX, Form, LINE_HEIGHT};
use pdfjet::font::f;

const STUDIO: &str = "Tidewater Studio";
const RETURN_TO: &str = "Please bring the form to our first meeting at 240 Front \
                         Street, Kingston, or scan it to hello@example.com.";

fn main() {
    let mut form = Form::new("New client form", STUDIO, "en-CA", MARGIN);
    let y = form.start(
        "New client form",
        "Tell us about you and your project, so that we can prepare for our first meeting. \
         It takes about five minutes.",
    );

    let y = form.heading("About you", "H2", 14.0, y + 46.0);
    let y = form.pair("Full name *", "Company", y);
    let y = form.pair("Email *", "Phone", y);

    // The two lists are side by side, and the row under them starts below
    // the longer one
    let y = form.heading("Your project", "H2", 14.0, y + 18.0);
    let needs = ["Brand identity", "Website", "Print design", "Photography", "Something else"];
    let budgets = ["Under $1,000", "$1,000 to $5,000", "$5,000 to $15,000", "Over $15,000"];
    let (left, right) = (form.left, form.right_half());
    let end = choice(&mut form, "What do you need? *", left, y, &needs);
    let y = end.max(choice(&mut form, "Budget", right, y, &budgets));
    let y = form.pair("Ideal start date", "Deadline", y);
    let y = form.lines("What should the project achieve? *", y, 4);
    let y = form.lines("How did you hear about us?", y, 1);
    form.check("Send me occasional news about our work", y);
    form.foot(RETURN_TO, 36.0);
    form.save("Example_64.pdf");
}

/// A question of several answers, a radio button each, one a line; after
/// "Something else" a line to write what. Where the next row starts
fn choice(form: &mut Form, text: &str, x: f64, y: f64, answers: &[&str]) -> f64 {
    form.label(text, x, y);
    let mut top = f(y + 18.0);
    for answer in answers {
        let end = form.radio(answer, x, top);
        if *answer == "Something else" {
            form.office.rule(end.0, x + form.half, end.1, BOX, 0.5);
        }
        top = f(top + LINE_HEIGHT);
    }
    f(top + 10.0)
}
