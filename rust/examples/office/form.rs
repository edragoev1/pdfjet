//! What the forms of the examples share: a title with what the form is for,
//! fields of a label and a box to write in, rows of radio buttons and of
//! check boxes, and the line at the foot of the page.
#![allow(dead_code, clippy::too_many_arguments)]

use super::{BLACK, BLUE, DIM_GRAY, LETTER, Office, RULE, font};
use pdfjet::check_box::CheckBox;
use pdfjet::font::f;
use pdfjet::page::color_to_rgb;
use pdfjet::radio_button::RadioButton;
use pdfjet::rect::draw_rect_on;

pub const RED: i64 = 0xb00020;
pub const BOX: i64 = 0x4d4d4d;
/// The gap between two fields of a row
pub const GAP: f64 = 12.0;
/// A box tall enough for a line of handwriting, and the height of each line
/// more
pub const BOX_HEIGHT: f64 = 24.0;
pub const LINE_HEIGHT: f64 = 20.0;

pub struct Form {
    pub office: Office,
    pub italic: usize,
    pub left: f64,
    pub width: f64,
    /// The width of each of two fields in a row
    pub half: f64,
    /// The colors of the headings and of the answers printed on the form
    pub heading_color: i64,
    pub value_color: i64,
}

impl Form {
    /// A form in the language, its margins on the left and the right
    pub fn new(title: &str, author: &str, language: &str, margin: f64) -> Form {
        let mut office = Office::new(title, author, LETTER);
        office.pdf.set_language(language);
        office.left = margin;
        office.right = LETTER.0 - margin;
        let italic = font(&mut office.pdf, "IBMPlexSans", "Italic");
        let width = office.width();
        let half = (width - GAP) / 2.0;
        Form { office, italic, left: margin, width, half, heading_color: BLUE, value_color: BLUE }
    }

    /// The title, what the form is for, a rule, and what * means; where the
    /// rule is
    pub fn start(&mut self, title: &str, intro: &str) -> f64 {
        self.heading(title, "H1", 20.0, 62.0);
        let y = f(self.paragraph(intro, 74.0) + 12.0);
        self.rule(y);
        let italic = self.italic;
        self.office.text(italic, 10.0, "Fields marked * are required.", self.left, y + 20.0, RED, "P");
        y
    }

    /// A heading, its baseline at y; where the field under it starts
    pub fn heading(&mut self, text: &str, tag: &str, size: f64, y: f64) -> f64 {
        self.office.text(self.office.semi_bold, size, text, self.left, y, self.heading_color, tag);
        f(y + 16.0)
    }

    pub fn paragraph(&mut self, text: &str, y: f64) -> f64 {
        self.office.paragraph(text, self.left, y, self.width)
    }

    /// The label of a field, its top at y
    pub fn label(&mut self, text: &str, x: f64, y: f64) {
        let font = self.office.semi_bold;
        let y = y + self.office.pdf.fonts[font].get_ascent(10.0);
        self.office.text(font, 10.0, text, x, y, BLACK, "P");
    }

    /// A field: its label at y and the box under it, with room for the
    /// lines of handwriting, and the value in it when there is one. Where
    /// the next row starts
    pub fn field_of(&mut self, text: &str, x: f64, y: f64, width: f64, lines: u32, value: &str) -> f64 {
        self.label(text, x, y);
        let top = f(y + 16.0);
        let height = BOX_HEIGHT + (lines - 1) as f64 * LINE_HEIGHT;
        draw_rect_on(&mut self.office.page(), x, top, width, height, 0.0, None, Some(color_to_rgb(BOX)), 0.5);
        if !value.is_empty() {
            self.office.text(self.office.regular, 11.0, value, x + 6.0, top + 16.0, self.value_color, "P");
        }
        f(f(top + height) + 12.0)
    }

    /// A field of one line, to fill in
    pub fn field(&mut self, text: &str, x: f64, y: f64, width: f64) -> f64 {
        self.field_of(text, x, y, width, 1, "")
    }

    /// A field as wide as the page, of so many lines
    pub fn lines(&mut self, text: &str, y: f64, lines: u32) -> f64 {
        self.field_of(text, self.left, y, self.width, lines, "")
    }

    /// Two fields side by side, each of half the width
    pub fn pair(&mut self, first: &str, second: &str, y: f64) -> f64 {
        self.field(first, self.left, y, self.half);
        self.field(second, self.right_half(), y, self.half)
    }

    /// Where the second of two fields starts
    pub fn right_half(&self) -> f64 {
        self.left + self.half + GAP
    }

    /// The signature and the date beside it, 60 and 40 percent of the row
    pub fn signature(&mut self, signature: &str, date: &str, y: f64) -> f64 {
        let first = f(f(0.6) * self.width);
        self.field(signature, self.left, y, f(first - GAP / 2.0));
        self.field(date, f(f(self.left + first) + GAP / 2.0), y, f(f(f(0.4) * self.width) - GAP / 2.0))
    }

    /// A radio button, its top at y; where it ends
    pub fn radio(&mut self, answer: &str, x: f64, y: f64) -> (f64, f64) {
        let mut button = RadioButton::new(self.office.regular, 11.0, answer);
        button.set_location(x, y);
        button.draw_on(&mut self.office.page())
    }

    /// Radio buttons in a row, each the gap after the one before it
    pub fn radios(&mut self, answers: &[&str], mut x: f64, y: f64, gap: f64) {
        for answer in answers {
            x = f(self.radio(answer, x, y).0 + gap);
        }
    }

    /// A question of a few answers: its label at y and a row of radio
    /// buttons under it. Where the next row starts
    pub fn choice(&mut self, text: &str, y: f64, answers: &[&str]) -> f64 {
        self.label(text, self.left, y);
        self.radios(answers, self.left, f(y + 20.0), 12.0);
        f(y + 50.0)
    }

    /// A check box, its top at y; where it ends. Its text is 12 points, as
    /// a CheckBox's is unless another size is set
    pub fn check_at(&mut self, text: &str, x: f64, y: f64) -> f64 {
        let mut check_box = CheckBox::new(self.office.regular, 12.0, text);
        check_box.set_border_color(BOX);
        check_box.set_location(x, y);
        check_box.draw_on(&mut self.office.page()).0
    }

    /// A check box at the left margin; where the next one starts
    pub fn check(&mut self, text: &str, y: f64) -> f64 {
        self.check_at(text, self.left, y);
        f(y + LINE_HEIGHT)
    }

    /// A thin line across the page, which a screen reader skips
    pub fn rule(&mut self, y: f64) {
        self.office.rule(self.left, self.left + self.width, y, RULE, 0.5);
    }

    /// Where the form goes, at the foot of the page, its baseline `offset`
    /// above the bottom
    pub fn foot(&mut self, text: &str, offset: f64) {
        let y = self.office.size.1 - offset;
        self.office.text(self.office.regular, 9.0, text, self.left, y, DIM_GRAY, "P");
    }

    pub fn save(self, file: &str) {
        self.office.save(file);
    }
}
