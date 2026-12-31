//! A photo and video consent form, Example_65 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_65
mod office;
use office::MARGIN;
use office::form::{Form, GAP, LINE_HEIGHT};
use pdfjet::font::f;

const ORGANIZER: &str = "Lakeside Arts Collective";
const ADDRESS: &str = "Lakeside Arts Collective, 18 Shore Road, Collingwood, \
                       ON L9Y 1A1. Please hand the form in at the door.";
const EVENT: &str = "Winter concert, Saturday, December 12, 2026";
const CHANGE_OF_MIND: &str = "You can change your mind at any time by writing to \
    photos@example.com. We then stop using the photos and videos you appear in, and \
    take them off our website and social media within two weeks; copies already \
    printed stay as they are.";

fn main() {
    let mut form = Form::new("Photo and video consent", ORGANIZER, "en-CA", MARGIN);
    let y = form.start(
        "Photo and video consent",
        "During the event we take photos and short videos. Tell us how we may use those you appear in.",
    );
    // The rows of this form are split two thirds to one third
    let left = form.left;
    let third = (form.width - GAP) / 3.0;

    // The consent: the event, printed in, and the use of the photos
    let y = form.heading("Your consent", "H2", 14.0, y + 46.0);
    let y = form.field_of("Event", left, y, 2.0 * third, 1, EVENT);
    form.label("How may we use them? *", left, y);
    let mut y = f(y + 18.0);
    for answer in ["Anywhere: our website, social media and print", "Only inside our organization", "Not at all"] {
        form.radio(answer, left, y);
        y = f(y + LINE_HEIGHT);
    }
    let y = form.check("You may name me beside a photo of me", y + 10.0);
    let y = form.check("I sign for a child in my care", y);
    let y = form.field("Child's name, if you sign for one", left, y + 10.0, 2.0 * third);
    let y = form.paragraph(CHANGE_OF_MIND, y) + 12.0;

    // The signature, under the confirmation it signs
    let y = form.heading("Your signature", "H2", 14.0, y + 18.0);
    form.field("Full name *", left, y, 2.0 * third);
    let y = form.field("Date *", left + 2.0 * third + GAP, y, third);
    let y = form.check("I agree to the above and sign below. *", y);
    form.field("Signature *", left, y + 10.0, 2.0 * third);
    form.foot(ADDRESS, 36.0);
    form.save("Example_65.pdf");
}
