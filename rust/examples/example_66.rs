//! Forms to update contact details, one for each tenant, Example_66 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_66
mod office;
use office::form::{Form, GAP};
use office::{DIM_GRAY, MARGIN};
use pdfjet::font::f;
use pdfjet::text_block::TextBlock;

const COMPANY: &str = "Oakridge Property Management";
const RETURN_TO: &str = "Please return the form in the envelope enclosed, or to the \
                         office at 310 Queen Street, Fredericton, NB E3B 1B2.";

/// The tenants: the name, the tenant number, and the details on file. In an
/// application they come from the database
const TENANTS: [[&str; 3]; 3] = [
    [
        "Maria Alvarez",
        "T-1042",
        "Unit 4, 55 Charlotte Street, Fredericton, NB E3B 1L4\nmaria.alvarez@example.com, 506-555-0117",
    ],
    [
        "Samuel Okafor",
        "T-1057",
        "Unit 12, 55 Charlotte Street, Fredericton, NB E3B 1L4\ns.okafor@example.com, 506-555-0183",
    ],
    ["Hannah Lindqvist", "T-1103", "88 Waterloo Row, Fredericton, NB E3B 1Y9\nhannah.l@example.com, 506-555-0129"],
];

fn main() {
    let mut form = Form::new("Contact details update", COMPANY, "en-CA", MARGIN);
    for (i, [name, number, on_file]) in TENANTS.into_iter().enumerate() {
        if i > 0 {
            form.office.add_page();
        }
        draw_form(&mut form, name, number, on_file);
    }
    form.save("Example_66.pdf");
}

/// The form of one tenant, on the last page
fn draw_form(form: &mut Form, name: &str, number: &str, on_file: &str) {
    let y =
        form.start("Update your contact details", "Tell us what has changed. Fill in only the details that are new.");
    let (left, right, half) = (form.left, form.right_half(), form.half);

    // Who the form is for, printed in, and what is on file now
    let y = f(y + 40.0);
    form.field_of("Full name *", left, y, half, 1, name);
    let y = form.field_of("Tenant number", right, y, half, 1, number);
    form.label("On file now", left, y);
    let mut current = TextBlock::new(form.office.regular, 11.0, on_file);
    current.set_line_spacing(1.15);
    current.set_text_color(DIM_GRAY);
    current.set_location(left, y + 16.0);
    current.set_size(form.width, 0.0);
    let y = f(current.draw_on(&mut form.office.page()).1 + 12.0);

    // The new details. The address row is split 40, 30 and 30 percent
    let y = form.heading("Your new details", "H2", 14.0, y + 18.0);
    let y = form.lines("Street address", y, 1);
    let rest = form.width - 2.0 * GAP;
    let (city, other) = (f(f(0.4) * rest), f(f(0.3) * rest));
    form.field("City", left, y, city);
    form.field("Province or state", left + city + GAP, y, other);
    let y = form.field("Postal code", f(f(left + f(f(0.7) * rest)) + 2.0 * GAP), y, other);
    let y = form.pair("Email", "Phone", y);
    form.field("These details apply from *", left, y, half);

    // The best way to reach the tenant, beside the date
    form.label("Best way to reach you", right, y);
    form.radios(&["Email", "Phone", "Mail"], right, y + 21.0, 18.0);
    let y = f(y + 64.0);

    // The confirmation, and the signature under it
    form.check("I confirm these details and sign below. *", y);
    form.signature("Signature *", "Date *", y + 30.0);
    form.foot(RETURN_TO, 36.0);
}
