//! A workshop registration form, its payment page in a QR code, Example_84 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_84
mod office;
use office::form::{BOX, Form, GAP};
use office::{BLACK, HEADER, MARGIN, cell, font, row};
use pdfjet::font::f;
use pdfjet::qrcode::{LEVEL_M, draw_qr_code_in, qr_modules};
use pdfjet::table::Table;

const ORGANIZER: &str = "Lantern Hill Design School";
const WORKSHOP: &str = "Better PDFs: a hands-on workshop, Saturday, January 16, \
    2027, 9 a.m. to 4 p.m. Fill in this form and send it back to reserve your place. \
    Lunch and coffee are included.";
const PAYMENT_PAGE: &str = "https://example.com/workshops/2027-01-16/pay";

fn main() {
    let mut form = Form::new("Workshop registration", ORGANIZER, "en-US", MARGIN);
    let semi_bold = font(&mut form.office.pdf, "IBMPlexSans", "SemiBold");
    form.office.pdf.fonts[semi_bold].size = 11.0;
    let y = form.start("Workshop registration", WORKSHOP);
    let (left, width) = (form.left, form.width);

    let y = form.heading("About you", "H2", 14.0, y + 46.0);
    let y = form.pair("Full name *", "Email *", y);
    let y = form.pair("Company", "Phone", y);

    // The sessions of the day: the time, the title and the room, and an
    // empty column to tick the ones they attend
    let y = form.heading("Sessions", "H2", 14.0, y + 18.0);
    let rows = [
        row(["Time", "Session", "Room", "I attend"]),
        row(["9 a.m.", "Layouts that print the same everywhere", "A", ""]),
        row(["10:30 a.m.", "Forms your clients fill in online", "A", ""]),
        row(["1 p.m.", "Barcodes and QR codes", "B", ""]),
        row(["2:30 p.m.", "Archival and accessible: PDF/A and PDF/UA", "B", ""]),
    ];
    let regular = form.office.regular;
    let cells = rows
        .iter()
        .enumerate()
        .map(|(i, texts)| {
            let font = if i == 0 { semi_bold } else { regular };
            texts.iter().map(|text| cell(font, 11.0, text, 5.0, 5.0)).collect()
        })
        .collect();
    let mut table = Table::new(cells);
    table.set_header_row_style(&form.office.pdf.fonts, semi_bold, BLACK, HEADER);
    table.set_cell_border_color(BOX);
    table.set_column_widths_in_percent(&[17.0, 58.0, 10.0, 15.0]);
    table.set_width(width).unwrap();
    table.set_location(left, y);
    let y = f(form.office.draw_table(&mut table) + 16.0);

    form.check("I need a vegetarian lunch", y);
    form.check("I agree to be photographed during the workshop", y + 20.0);

    // The payment: the text on the left, the QR code of the payment page on
    // the right, its top at the top of the text
    let y = form.heading("Payment", "H2", 14.0, f(y + 50.0) + 18.0);
    let size = 2.0 * qr_modules(PAYMENT_PAGE, LEVEL_M).unwrap().len() as f64;
    let alt = format!("QR code of the payment page, {PAYMENT_PAGE}");
    let x = left + width - size;
    draw_qr_code_in(&mut form.office.page(), PAYMENT_PAGE, x, y, 2.0, &alt, LEVEL_M, BLACK).unwrap();
    let text = format!(
        "The fee is $120, lunch included. Pay with your phone: scan the code. Or open {PAYMENT_PAGE} on a \
         computer. Your seat is kept once we have your form and your payment."
    );
    let end = form.office.paragraph(&text, left, y, width - size - 2.0 * GAP);
    form.signature("Signature *", "Date *", f(end.max(y + size) + 16.0));
    form.save("Example_84.pdf");
}
