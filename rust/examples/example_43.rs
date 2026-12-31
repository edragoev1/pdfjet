//! A customer survey: check boxes and radio buttons, Example_43 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_43
mod office;
use pdfjet::check_box::{CheckBox, Mark};
use pdfjet::font::f;
use pdfjet::page::{PageRef, color_to_rgb};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::radio_button::RadioButton;
use pdfjet::rect::draw_rect_on;
use pdfjet::text_line::TextLine;

const LEFT: f64 = 70.0;
const BLUE: i64 = 0x0000ff;
const RED: i64 = 0xff0000;
const LIGHT_GRAY: i64 = 0xd3d3d3;

fn main() {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Customer Survey");
    let regular = office::font(&mut pdf, "IBMPlexSans", "Regular");
    let semi_bold = office::font(&mut pdf, "IBMPlexSans", "SemiBold");
    let id = pdf.new_page(612.0, 792.0).unwrap();
    let mut page = pdf.page(id);

    let question = |page: &mut PageRef, text: &str, y: f64| {
        let mut line = TextLine::new(semi_bold, 12.0, text);
        line.set_location(LEFT, y);
        line.draw_on(page);
    };
    // A radio button, its text 11 points; where the next one starts
    let radio = |page: &mut PageRef, text: &str, x: f64, y: f64, selected: bool| {
        let mut button = RadioButton::new(regular, 11.0, text);
        button.set_location(x, y);
        button.select(selected);
        f(button.draw_on(page).0 + 20.0)
    };

    let mut title = TextLine::new(semi_bold, 22.0, "Customer Survey");
    title.structure_type = "H1".into();
    title.set_location(LEFT, 90.0);
    title.draw_on(&mut page);

    // Check boxes, one below the other
    question(&mut page, "Which PDFjet ports do you use?", 140.0);
    for (i, (port, mark)) in
        [("Java", Mark::Check), ("C#", Mark::Check), ("Swift", Mark::Uncheck), ("Go", Mark::Uncheck)]
            .into_iter()
            .enumerate()
    {
        let mut check_box = CheckBox::new(regular, 12.0, port);
        check_box.set_location(LEFT, 155.0 + 25.0 * i as f64);
        check_box.set_checkmark_color(BLUE);
        check_box.check(mark);
        check_box.draw_on(&mut page);
    }

    // Radio buttons in a row. Each one starts where the one before it ends
    question(&mut page, "How did you hear about PDFjet?", 280.0);
    let x = radio(&mut page, "Web search", LEFT, 295.0, true);
    let x = radio(&mut page, "A colleague", x, 295.0, false);
    radio(&mut page, "Other", x, 295.0, false);
    question(&mut page, "Would you recommend PDFjet?", 345.0);
    let x = radio(&mut page, "Yes", LEFT, 360.0, true);
    radio(&mut page, "No", x, 360.0, false);

    // A check box marked with an X, and one with a link
    question(&mut page, "Stay in touch", 410.0);
    let mut news = CheckBox::new(regular, 12.0, "Send me news about new releases");
    news.set_location(LEFT, 425.0);
    news.set_checkmark_color(RED);
    news.check(Mark::X);
    news.draw_on(&mut page);
    let mut visit = CheckBox::new(regular, 12.0, "Visit https://pdfjet.com");
    visit.set_location(LEFT, 450.0);
    visit.set_uri_action("https://pdfjet.com");
    let (_, bottom) = visit.draw_on(&mut page);

    // A border around the survey
    let border = Some(color_to_rgb(LIGHT_GRAY));
    draw_rect_on(&mut page, 50.0, 50.0, 512.0, f(bottom + 25.0) - 50.0, 0.0, None, border, 0.5);
    std::fs::write("Example_43.pdf", joined(pdf.complete().unwrap())).unwrap();
}
