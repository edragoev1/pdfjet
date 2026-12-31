//! An incident report of two pages, Example_70 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_70
mod office;
use office::form::{Form, GAP};
use office::{DIM_GRAY, MARGIN};
use pdfjet::font::f;
use pdfjet::text_line::TextLine;

const COMPANY: &str = "Granite Bay Logistics";
const FORM_NUMBER: &str = "Form HS-04, revised September 2026";

fn main() {
    let mut form = Form::new("Incident report", COMPANY, "en-CA", MARGIN);
    let third = (form.width - 2.0 * GAP) / 3.0;
    let left = form.left;

    // The first page, for the person who reports
    let y = form.start(
        "Incident report",
        "Report any accident, injury, damage or near miss as soon as you can, while the details are fresh.",
    );
    let y = form.pair("Your name *", "Phone", y + 40.0);
    form.field("Date of the incident *", left, y, third);
    form.field("Time", left + third + GAP, y, third);
    let y = form.field("Where it happened *", left + 2.0 * (third + GAP), y, third);
    form.label("What happened? *", left, y);
    form.radios(&["Injury", "Damage to property", "Near miss", "Other"], left, y + 18.0, 18.0);
    let y = form.lines("Describe what happened, step by step *", y + 48.0, 4);
    let y = form.lines("Was anyone hurt? Who, and how?", y, 2);
    let y = form.check("First aid or medical care was given", y);
    let y = form.lines("Witnesses: names and phone numbers", y + 10.0, 2);
    let y = form.lines("What was done right away?", y, 2);
    let y = form.check("I confirm this report is true to the best of my knowledge and sign below. *", y);
    form.signature("Signature *", "Date *", y + 10.0);

    // The second page, for the supervisor
    form.office.add_page();
    let y = form.heading("For the supervisor", "H2", 14.0, 62.0);
    let y = form.pair("Received by", "Date received", y);
    let y = form.lines("What caused it?", y, 3);
    let y = form.lines("What will be done so that it does not happen again, by whom and by when?", y, 4);
    form.label("Reported to", left, y);
    let mut y = f(y + 18.0);
    for to in ["The health and safety committee", "Our insurer", "The owner of the building"] {
        y = form.check(to, y);
    }
    let y = form.field("Closed on", left, y + 10.0, third);
    form.signature("Supervisor's signature", "Date", y);

    // The footer of each page, now that their number is known
    let office = &mut form.office;
    let (count, bottom) = (office.pages.len(), office.size.1 - 36.0);
    for i in 0..count {
        let mut page = office.pdf.detached_page(&mut office.pages, i);
        page.add_artifact_bmc();
        for text in [format!("{COMPANY}, {FORM_NUMBER}"), format!("Page {} of {count}", i + 1)] {
            let mut line = TextLine::new(office.regular, 9.0, &text);
            line.set_text_color(DIM_GRAY);
            let x = if text.starts_with("Page") { office.right - line.get_width(page.fonts) } else { left };
            line.set_location(x, bottom);
            line.draw_on(&mut page);
        }
        page.add_emc();
    }
    form.save("Example_70.pdf");
}
