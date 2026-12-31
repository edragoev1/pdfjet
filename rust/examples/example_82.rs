//! A time off request form, Example_82 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_82
mod office;
use office::form::{Form, GAP};
use office::{MARGIN, SELLER};
use pdfjet::font::f;

const KINDS_OF_LEAVE: [&str; 5] = ["Vacation", "Sick leave", "Personal day", "Parental leave", "Other"];

fn main() {
    let mut form = Form::new("Time off request", SELLER, "en-CA", MARGIN);
    let y = form.start(
        "Time off request",
        "Fill in this form at least two weeks before your time off, sign it and give it to your manager.",
    );
    let (left, right, half) = (form.left, form.right_half(), form.half);
    let quarter = (half - GAP) / 2.0;

    // The employee's part
    let y = form.heading("Your request", "H2", 14.0, y + 46.0);
    let y = form.pair("Your name *", "Department", y);
    let y = form.choice("Type of leave *", y, &KINDS_OF_LEAVE);
    form.field("First day *", left, y, quarter);
    form.field("Last day *", left + quarter + GAP, y, quarter);
    form.field("Working days", right, y, quarter);
    let y = form.field("Phone while away", right + quarter + GAP, y, quarter);
    let y = form.lines("Notes for your manager", y, 2);
    form.check("I confirm this request and sign below. *", y);
    let y = form.signature("Your signature *", "Date *", y + 30.0);

    // The manager's part, below a rule, filled in after the employee's
    form.rule(f(y + 12.0));
    let y = form.heading("For your manager", "H2", 14.0, y + 42.0);
    let y = form.choice("Decision", y, &["Approved", "Not approved"]);
    let y = form.field("Manager's name", left, y, half);
    form.check("I confirm this decision and sign below.", y);
    form.signature("Manager's signature", "Date of decision", y + 30.0);
    form.save("Example_82.pdf");
}
