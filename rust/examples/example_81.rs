//! A rental application of two pages, Example_81 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_81
mod office;
use office::form::{Form, GAP};
use office::{INK, MARGIN, money};
use pdfjet::font::f;

const LANDLORD: &str = "Cedar Row Rentals";
const RETURN_TO: &str = "Please return both pages to Cedar Row Rentals, \
                         40 Woolwich Street, Guelph, ON N1H 3V1, or scan them to rent@example.com.";
/// The property the form is printed for, and its rent in cents
const PROPERTY: &str = "Unit 4, 118 Elm Street, Guelph, ON N1H 3T2";
const RENT: i64 = 185_000;
const MAROON: i64 = 0x800000;

fn main() {
    let mut form = Form::new("Rental application", LANDLORD, "en-CA", MARGIN);
    form.heading_color = INK;
    form.value_color = MAROON;
    let (left, right, half) = (form.left, form.right_half(), form.half);
    let third = (form.width - 2.0 * GAP) / 3.0;
    let (second, last) = (left + third + GAP, left + 2.0 * (third + GAP));

    // Page 1: the title, the property and the applicant
    let y = form.start(
        "Rental application",
        "Thank you for your interest in the property. Fill in both pages, sign at the end and \
         send the form back to us; we answer within three working days.",
    );
    let y = form.heading("The property", "H2", 14.0, y + 46.0);
    let y = form.field_of("Address of the property *", left, y, form.width, 1, PROPERTY);
    form.field("Move-in date *", left, y, half);
    let y = form.field_of("Monthly rent", right, y, half, 1, &format!("${}", money(RENT)));
    let y = form.choice("Length of the lease", y, &["12 months", "6 months", "Month to month"]);

    let y = form.heading("About you", "H2", 14.0, y + 18.0);
    let y = form.pair("First name *", "Last name *", y);
    let y = form.pair("Email *", "Phone *", y);
    let y = form.lines("Current address *", y, 2);
    let years = ["Less than a year", "1 to 3 years", "More than 3 years"];
    let y = form.choice("How long have you lived there?", y, &years);
    form.pair("Current landlord's name", "Current landlord's phone", y);

    // Page 2: the household, the income, the references and the agreement
    form.office.add_page();
    let y = form.heading("Who will live there", "H2", 14.0, 62.0);
    form.field("Adults *", left, y, third);
    let y = form.field("Children", second, y, third);
    let y = form.choice("Pets", y, &["No pets", "Cat", "Dog", "Other"]);
    let y = form.lines("About your pets, if any", y, 1);

    let y = form.heading("Work and income", "H2", 14.0, y + 18.0);
    let y = form.pair("Employer", "Position", y);
    form.field("Years there", left, y, third);
    form.field("Monthly income", second, y, third);
    let y = form.field("Employer's phone", last, y, third);

    let y = form.heading("References", "H2", 14.0, y + 18.0);
    let mut y = f(form
        .paragraph("Two people who know you, not related to you: a former landlord, an employer or a colleague.", y)
        + 10.0);
    for which in ["First", "Second"] {
        form.field(&format!("{which} reference"), left, y, third);
        form.field("Phone", second, y, third);
        y = form.field("How they know you", last, y, third);
    }

    let y = form.heading("Agreement", "H2", 14.0, y + 18.0);
    let y = f(form.paragraph(
        "I confirm that what I have written in this application is true, and I allow you to \
         contact my landlord, my employer and my references to check it. Sending this \
         application does not commit either of us to a lease.",
        y,
    ) + 12.0);
    form.check("I have read and agree to the above and sign below. *", y);
    form.signature("Signature *", "Date *", y + 30.0);
    form.foot(RETURN_TO, 52.0);
    form.office.page_numbers(36.0);
    form.save("Example_81.pdf");
}
