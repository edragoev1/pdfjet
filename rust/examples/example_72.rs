//! A job application form, Example_72 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_72
mod office;
use office::form::{Form, GAP};
use office::{MARGIN, SELLER};

const RETURN_TO: &str = "Please return the form to Northwind Studio, \
                         12 Harbour Street, Port Elgin, ON N0H 2C0, or scan it to jobs@example.com.";
const POSITION: &str = "Junior graphic designer (opening 2026-17)";

fn main() {
    let mut form = Form::new("Job application", SELLER, "en-CA", MARGIN);
    let y = form.start(
        "Job application",
        &format!(
            "{SELLER} thanks you for your interest in working with us. \
             We read every application and answer within two weeks."
        ),
    );
    let (left, right, half) = (form.left, form.right_half(), form.half);

    let y = form.heading("Your contact details", "H2", 14.0, y + 46.0);
    let y = form.pair("First name *", "Last name *", y);
    let y = form.pair("Email *", "Phone *", y);
    let y = form.lines("Street address", y, 2);
    let quarter = (half - GAP) / 2.0;
    form.field("City", left, y, half);
    form.field("State or province", right, y, quarter);
    let y = form.field("Postal code", right + quarter + GAP, y, quarter);

    // The position, and its hours, one of three, beside their label
    let y = form.heading("The position", "H2", 14.0, y + 18.0);
    form.field_of("Position you apply for *", left, y, half, 1, POSITION);
    let y = form.field("Available from", right, y, half);
    form.label("Hours", left, y);
    form.radios(&["Full time", "Part time", "Either"], left + 70.0, y - 1.0, 24.0);
    let y = form.lines("Your experience for this position *", y + 30.0, 4);

    // The consent, and the signature under it
    form.check("You may keep my application for other positions for six months", y);
    form.check("I confirm the above is correct and sign below. *", y + 20.0);
    form.signature("Signature *", "Date *", y + 50.0);
    form.foot(RETURN_TO, 36.0);
    form.save("Example_72.pdf");
}
