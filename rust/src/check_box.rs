//! A check box and its label, printed on the page: pdfjet's CheckBox. It is
//! drawn, not a field that a reader fills in.

use crate::font::{Font, FontId, f};
use crate::page::{PageRef, Rgb, TRANSPARENT, color_to_rgb};
use crate::pdf::{ElemId, link_annotation};

/// What is in the box
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    Uncheck,
    Check,
    X,
}

/// A check box, its top left corner at its location, its label after it
#[derive(Clone, Debug)]
pub struct CheckBox {
    pub x: f64,
    pub y: f64,
    pub mark: Mark,
    pub label: Label,
    border_color: Rgb,
    checkmark_color: Rgb,
}

impl CheckBox {
    pub fn new(font: FontId, size: f64, label: &str) -> CheckBox {
        CheckBox {
            x: 0.0,
            y: 0.0,
            mark: Mark::Uncheck,
            label: Label::new(font, size, label),
            border_color: color_to_rgb(0),
            checkmark_color: color_to_rgb(0),
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn set_font_size(&mut self, size: f64) {
        self.label.font_size = f(size);
    }

    /// The color of the box; TRANSPARENT leaves it as it is
    pub fn set_border_color(&mut self, color: i64) {
        if color != TRANSPARENT {
            self.border_color = color_to_rgb(color);
        }
    }

    /// The color of the mark; TRANSPARENT leaves it as it is
    pub fn set_checkmark_color(&mut self, color: i64) {
        if color != TRANSPARENT {
            self.checkmark_color = color_to_rgb(color);
        }
    }

    pub fn check(&mut self, mark: Mark) {
        self.mark = mark;
    }

    /// Makes the label, in blue, a link to the address
    pub fn set_uri_action(&mut self, uri: &str) {
        self.label.uri = uri.into();
    }

    /// What a screen reader says of the box
    pub fn set_alt_description(&mut self, text: &str) {
        self.label.alt_description = text.into();
    }

    /// What a screen reader reads in place of the label
    pub fn set_actual_text(&mut self, text: &str) {
        self.label.actual_text = text.into();
    }

    /// Where it ends, drawn or not: its right, with room after the label
    /// for another box, and its bottom
    pub fn end(&self, fonts: &[Font]) -> (f64, f64) {
        let w = fonts[self.label.font].get_ascent(self.label.font_size);
        self.label.end(fonts, f(self.x + f(3.0 * w)), self.y)
    }

    /// Draws it, and says where it ends
    pub fn draw_on(&self, p: &mut PageRef) -> (f64, f64) {
        let (x, y) = (self.x, self.y);
        let w = p.fonts[self.label.font].get_ascent(self.label.font_size);
        let pen = f(w / 15.0);
        let check = f(w / 5.0);
        let link = self.label.begin(p);
        p.save_graphics_state();
        p.set_pen_width(pen);
        p.set_pen_color_rgb(self.border_color);
        p.set_stroke_dash_pattern("[] 0");
        p.draw_rect(f(x + pen), f(y + pen), w, w);
        if self.mark != Mark::Uncheck {
            p.set_pen_width(check);
            p.set_pen_color_rgb(self.checkmark_color);
            let left = f(f(x + check) + pen);
            let right = f(f(f(x + w) - check) + pen);
            let top = f(f(y + check) + pen);
            let bottom = f(f(f(y + w) - check) + pen);
            if self.mark == Mark::Check {
                p.move_to(left, f(f(y + f(w / 2.0)) + pen));
                p.line_to(f(f(f(x + f(w / 6.0)) + check) + pen), f(f(f(y + w) - f(f(4.0 * check) / 3.0)) + pen));
                p.line_to(right, top);
            } else {
                p.move_to(left, top);
                p.line_to(right, bottom);
                p.move_to(right, top);
                p.line_to(left, bottom);
            }
            p.stroke_path();
        }
        self.label.finish(p, f(x + f(f(3.0 * w) / 2.0)), y, link);
        self.end(p.fonts)
    }
}

/// The label of a check box or a radio button, and what is said of the two
#[derive(Clone, Debug)]
pub struct Label {
    pub font: FontId,
    pub font_size: f64,
    pub text: String,
    pub uri: String,
    pub actual_text: String,
    pub alt_description: String,
}

impl Label {
    pub(crate) fn new(font: FontId, size: f64, text: &str) -> Label {
        Label {
            font,
            font_size: f(size),
            text: text.into(),
            uri: String::new(),
            actual_text: String::new(),
            alt_description: String::new(),
        }
    }

    fn runes(&self) -> Vec<u32> {
        self.text.chars().map(|c| c as u32).collect()
    }

    /// The end of the label drawn from x, with y the top
    pub(crate) fn end(&self, fonts: &[Font], x: f64, y: f64) -> (f64, f64) {
        let font = &fonts[self.font];
        (f(x + font.string_width(self.font_size, &self.runes())), f(y + font.get_body_height(self.font_size)))
    }

    /// Begins the marked content of the button and its label: a P, in the
    /// Link of the address when there is one, returned. With no label, nor
    /// a description, there is nothing to read
    pub(crate) fn begin(&self, p: &mut PageRef) -> Option<ElemId> {
        if !self.uri.is_empty() {
            return p.add_link_bdc("P", "", &self.actual_text, &self.alt_description);
        }
        if self.text.is_empty() && self.actual_text.is_empty() && self.alt_description.is_empty() {
            p.add_artifact_bmc();
        } else {
            p.add_bdc("P", "", &self.actual_text, &self.alt_description);
        }
        None
    }

    /// Draws the label at x, its top at y, blue when it is a link, and ends
    /// what begin began, and the graphics state saved after it
    pub(crate) fn finish(&self, p: &mut PageRef, x: f64, y: f64, link: Option<ElemId>) {
        let blue = if self.uri.is_empty() { 0 } else { 0x0000ff };
        let baseline = f(y + p.fonts[self.font].get_ascent(self.font_size));
        p.draw_string(self.font, self.font_size, &self.runes(), x, baseline, color_to_rgb(blue));
        p.restore_graphics_state();
        p.add_emc();
        if !self.uri.is_empty() {
            let (right, bottom) = self.end(p.fonts, x, y);
            p.add_annotation(link_annotation(
                x, y, right, bottom, &self.uri, "", &self.actual_text, &self.alt_description, link,
            ));
        }
    }
}
