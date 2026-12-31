//! A radio button and its label, printed on the page: pdfjet's RadioButton.
//! It is drawn, not a field that a reader fills in.

use crate::check_box::Label;
use crate::font::{Font, FontId, f};
use crate::page::PageRef;

/// A radio button, its top left corner at its location, its label after it
#[derive(Clone, Debug)]
pub struct RadioButton {
    pub x: f64,
    pub y: f64,
    pub selected: bool,
    pub label: Label,
}

impl RadioButton {
    pub fn new(font: FontId, size: f64, label: &str) -> RadioButton {
        RadioButton { x: 0.0, y: 0.0, selected: false, label: Label::new(font, size, label) }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn set_font_size(&mut self, size: f64) {
        self.label.font_size = f(size);
    }

    pub fn select(&mut self, selected: bool) {
        self.selected = selected;
    }

    /// Makes the label, in blue, a link to the address
    pub fn set_uri_action(&mut self, uri: &str) {
        self.label.uri = uri.into();
    }

    /// What a screen reader says of the button
    pub fn set_alt_description(&mut self, text: &str) {
        self.label.alt_description = text.into();
    }

    /// What a screen reader reads in place of the label
    pub fn set_actual_text(&mut self, text: &str) {
        self.label.actual_text = text.into();
    }

    /// Where it ends, drawn or not: its right, with room after the label
    /// for another button, and its bottom
    pub fn end(&self, fonts: &[Font]) -> (f64, f64) {
        let r = f(fonts[self.label.font].get_ascent(self.label.font_size) / 2.0);
        self.label.end(fonts, f(self.x + f(6.0 * r)), self.y)
    }

    /// Draws it, and says where it ends
    pub fn draw_on(&self, p: &mut PageRef) -> (f64, f64) {
        let (x, y) = (self.x, self.y);
        let r = f(p.fonts[self.label.font].get_ascent(self.label.font_size) / 2.0);
        let pen = f(r / 10.0);
        let (cx, cy) = (f(f(x + r) + pen), f(f(y + r) + pen));
        let link = self.label.begin(p);
        // The pen of the button is its own, and the page is left with the
        // one it had
        p.save_graphics_state();
        p.set_pen_width(1.0);
        p.set_pen_color(0);
        p.set_stroke_dash_pattern("[] 0");
        p.set_brush_color(0);
        p.draw_circle(cx, cy, r);
        if self.selected {
            p.fill_circle(cx, cy, f(r / 2.0));
        }
        self.label.finish(p, f(x + f(3.0 * r)), y, link);
        self.end(p.fonts)
    }
}
