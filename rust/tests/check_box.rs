//! Check boxes and radio buttons: what is drawn of the box and its mark,
//! what a screen reader is told, and where they end.
use pdfjet::check_box::{CheckBox, Mark};
use pdfjet::page::TRANSPARENT;
use pdfjet::pdf::{Pdf, PdfOptions, joined};
use pdfjet::radio_button::RadioButton;

/// The PDF, not compressed, of what is drawn on its page
fn drawn(draw: impl FnOnce(&mut Pdf, usize, usize)) -> String {
    let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
    pdf.set_title("Buttons");
    pdf.set_language("en-US");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/IBMPlexSans/IBMPlexSans-Regular.otf");
    let font = pdf.add_font(std::fs::read(file).unwrap().into()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();
    draw(&mut pdf, font, page);
    String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned()
}

fn check_box(mark: Mark, set: impl FnOnce(&mut CheckBox)) -> String {
    drawn(|pdf, font, page| {
        let mut check_box = CheckBox::new(font, 12.0, "Java");
        check_box.set_location(50.0, 50.0);
        check_box.check(mark);
        set(&mut check_box);
        let measured = check_box.end(&pdf.fonts);
        assert_eq!(measured, check_box.draw_on(&mut pdf.page(page)));
        assert!(measured.0 > 50.0 && measured.1 > 50.0);
    })
}

fn count(pdf: &str, operator: &str) -> usize {
    pdf.lines().filter(|line| *line == operator || line.ends_with(&format!(" {operator}"))).count()
}

#[test]
fn a_mark_is_two_lines_joined_or_crossed() {
    let (none, check, x) =
        (check_box(Mark::Uncheck, |_| {}), check_box(Mark::Check, |_| {}), check_box(Mark::X, |_| {}));
    assert_eq!(count(&check, "m") - count(&none, "m"), 1);
    assert_eq!(count(&check, "l") - count(&none, "l"), 2);
    assert_eq!(count(&x, "m") - count(&none, "m"), 2);
    assert_eq!(count(&x, "l") - count(&none, "l"), 2);
}

#[test]
fn transparent_leaves_the_colors_as_they_are() {
    let colored = |c: &mut CheckBox| {
        c.set_border_color(0xff0000);
        c.set_checkmark_color(0x0000ff);
    };
    let red_and_blue = check_box(Mark::Check, colored);
    assert!(red_and_blue.contains("1 0 0 RG") && red_and_blue.contains("0 0 1 RG"), "{red_and_blue}");
    let kept = check_box(Mark::Check, |c| {
        colored(c);
        c.set_border_color(TRANSPARENT);
        c.set_checkmark_color(TRANSPARENT);
    });
    assert!(kept.contains("1 0 0 RG") && kept.contains("0 0 1 RG"));
}

#[test]
fn a_box_is_a_paragraph_or_a_link_or_with_nothing_to_read_an_artifact() {
    let plain = check_box(Mark::Uncheck, |_| {});
    assert!(plain.contains("/P <</MCID 0>>") && !plain.contains("/Subtype /Link"));
    let link = check_box(Mark::Uncheck, |c| c.set_uri_action("https://pdfjet.com"));
    // The address, in hex
    assert!(link.contains("/Link <</MCID 0>>") && link.to_lowercase().contains("68747470733a2f2f7064666a65742e636f6d"));
    assert!(link.contains("/Subtype /Link"));
    let bare = |alt: &str| {
        drawn(|pdf, font, page| {
            let mut check_box = CheckBox::new(font, 12.0, "");
            check_box.set_alt_description(alt);
            check_box.draw_on(&mut pdf.page(page));
        })
    };
    assert!(bare("").contains("/Artifact") && !bare("").contains("/MCID 0"));
    assert!(bare("Not checked").contains("/P <</MCID 0>>"));
}

#[test]
fn a_selected_button_has_a_filled_circle_in_it() {
    let button = |selected: bool| {
        drawn(|pdf, font, page| {
            let mut button = RadioButton::new(font, 12.0, "Yes");
            button.set_location(50.0, 50.0);
            button.select(selected);
            let measured = button.end(&pdf.fonts);
            assert_eq!(measured, button.draw_on(&mut pdf.page(page)));
        })
    };
    let (on, off) = (button(true), button(false));
    assert_eq!(count(&off, "c"), 4);
    assert_eq!(count(&on, "c"), 8);
    assert_eq!(count(&on, "f") - count(&off, "f"), 1);
}
