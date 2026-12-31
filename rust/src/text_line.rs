//! A line of text, the "text" element: drawn as a paragraph of the
//! structure, or in a Link, underlined. The engine has no fallback fonts: a
//! text's font draws all of it.

use crate::font::{FontId, f, string_width_fb};
use crate::page::{HighlightColors, PageRef, Rgb, TRANSPARENT, color_to_rgb};
use crate::pdf::link_annotation;

#[derive(Clone)]
pub struct TextLine {
    pub text: String,
    pub font: FontId,
    pub fallback_font: FontId,
    pub font_size: f64,
    pub x: f64,
    pub y: f64,
    pub text_color: Rgb,
    pub decoration_color: Rgb,
    pub language: String,
    /// None while it is the text: a piece of a line then has its own text
    /// as its own, with no comparison of the whole line's text (compared,
    /// a paragraph of 200,000 characters was read whole for each row)
    pub alt_description: Option<String>,
    pub structure_type: String,
    pub uri: String,
    pub uri_alt_description: String,
    pub underline: bool,
    pub strikeout: bool,
    pub keep_spaces: bool,
    pub is_last_token: bool,
    pub line_breaks: i64,
    /// Of a piece of a line: the line's alternate description, when it is not its text
    pub piece_of_alt: Option<String>,
    /// The colors of its keywords (set_highlight_colors), or None
    pub highlight: Option<HighlightColors>,
}

impl TextLine {
    pub fn new(font: FontId, size: f64, text: &str) -> TextLine {
        TextLine {
            text: text.into(),
            font,
            fallback_font: font,
            font_size: size,
            x: 0.0,
            y: 0.0,
            text_color: [0.0; 3],
            decoration_color: [0.0; 3],
            language: String::new(),
            alt_description: None,
            structure_type: "P".into(),
            uri: String::new(),
            uri_alt_description: String::new(),
            underline: false,
            strikeout: false,
            keep_spaces: false,
            is_last_token: false,
            line_breaks: 0,
            piece_of_alt: None,
            highlight: None,
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn set_font_size(&mut self, size: f64) {
        self.font_size = f(size);
    }

    pub fn set_text_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.text_color = color_to_rgb(c);
        }
    }

    pub fn set_decoration_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.decoration_color = color_to_rgb(c);
        }
    }

    /// SetFont: the fallback font follows it while it is the font
    pub fn set_font(&mut self, font: FontId) {
        if self.fallback_font == self.font {
            self.fallback_font = font;
        }
        self.font = font;
    }

    /// A line of the text, otherwise this one, a piece of it: made field by
    /// field, so that the whole text of the line is not copied for each
    /// piece a frame draws of it
    /// The colors of keywords, 0xRRGGBB: a word is drawn in its keyword's
    /// color, the keyword matched as written, or a word in lower case
    pub fn set_highlight_colors(&mut self, colors: std::collections::HashMap<String, i64>) {
        self.highlight = Some(std::sync::Arc::new(colors));
    }

    pub fn copy_with_text(&self, text: &str) -> TextLine {
        TextLine {
            text: text.into(),
            font: self.font,
            fallback_font: self.fallback_font,
            font_size: self.font_size,
            x: 0.0,
            y: 0.0,
            text_color: self.text_color,
            decoration_color: self.decoration_color,
            language: self.language.clone(),
            alt_description: self.alt_description.clone().filter(|alt| *alt != self.text),
            structure_type: self.structure_type.clone(),
            uri: self.uri.clone(),
            uri_alt_description: self.uri_alt_description.clone(),
            underline: self.underline,
            strikeout: self.strikeout,
            keep_spaces: false,
            is_last_token: false,
            line_breaks: 0,
            piece_of_alt: self.piece_of_alt.clone(),
            highlight: self.highlight.clone(),
        }
    }

    pub fn height(&self, p: &PageRef) -> f64 {
        p.fonts[self.font].get_body_height(self.font_size)
    }

    pub fn width_of(&self, fonts: &[crate::font::Font], runes: &[u32]) -> f64 {
        string_width_fb(fonts, self.font, self.fallback_font, self.font_size, self.font_size, runes)
    }

    pub fn get_width(&self, fonts: &[crate::font::Font]) -> f64 {
        let runes: Vec<u32> = self.text.chars().map(|c| c as u32).collect();
        self.width_of(fonts, &runes)
    }

    /// The line centered at the bottom of the page, its baseline `offset`
    /// above it, as a running footer, an artifact screen readers skip
    /// (Java's Page.addFooter); the font's ascent is the offset Java gives
    /// by default
    pub fn draw_as_footer(&mut self, p: &mut PageRef, offset: f64) {
        let width = self.get_width(p.fonts);
        self.set_location(f(f(p.page.width - width) / 2.0), f(p.page.height - offset));
        p.add_artifact_bdc("/Type /Pagination /Subtype /Footer");
        self.draw_on(p);
        p.add_emc();
    }

    pub fn draw_on(&self, p: &mut PageRef) {
        if self.text.is_empty() {
            return;
        }
        let runes: Vec<u32> = self.text.chars().map(|c| c as u32).collect();
        self.draw_runes(p, &runes);
    }

    /// DrawOn with the characters of its text given, as a frame has them:
    /// not made again of the text
    pub fn draw_runes(&self, p: &mut PageRef, runes: &[u32]) {
        if self.text.is_empty() {
            return;
        }
        p.set_text_rotation(0.0);
        p.set_brush_color_rgb(self.text_color);
        let alt = self.alt_description.as_deref().filter(|alt| *alt != self.text).unwrap_or("");
        if p.page.mcid_parent.is_none() {
            p.note_heading(&self.structure_type, &self.text, f(self.y - self.font_size));
        }
        let link =
            if !self.uri.is_empty() { p.add_link_bdc(&self.structure_type, &self.language, "", alt) } else { None };
        if self.uri.is_empty() {
            p.add_bdc(&self.structure_type, &self.language, "", alt);
        }
        p.page.highlight = self.highlight.clone();
        p.draw_string_using_fallback_font(
            self.font,
            self.fallback_font,
            self.font_size,
            runes,
            self.x,
            f(self.y + 0.0),
            self.text_color,
        );
        p.page.highlight = None;
        p.add_emc();
        let font = &p.fonts[self.font];
        if self.underline || self.strikeout {
            p.save_graphics_state();
        }
        if self.underline {
            let thickness = font.get_underline_thickness(self.font_size);
            let position = font.get_underline_position(self.font_size);
            let length = self.decoration_length(p.fonts, runes);
            p.set_pen_width(thickness);
            p.set_pen_color_rgb(self.decoration_color);
            p.add_artifact_bmc();
            p.move_to(f(self.x), f(self.y + position));
            p.line_to(f(self.x + length), f(self.y + position));
            p.stroke_path();
            p.add_emc();
        }
        if self.strikeout {
            let font = &p.fonts[self.font];
            let thickness = font.get_underline_thickness(self.font_size);
            let quarter = font.get_body_height(self.font_size) / 4.0;
            let length = self.decoration_length(p.fonts, runes);
            p.set_pen_width(thickness);
            p.set_pen_color_rgb(self.decoration_color);
            p.add_artifact_bmc();
            p.move_to(f(self.x), f(self.y - quarter));
            p.line_to(f(self.x + length), f(self.y - quarter));
            p.stroke_path();
            p.add_emc();
        }
        if self.underline || self.strikeout {
            p.restore_graphics_state();
        }
        if !self.uri.is_empty() {
            let (start, end) = self.visible_span(p.fonts, runes);
            let font = &p.fonts[self.font];
            let ascent = font.get_ascent(self.font_size);
            let descent = font.get_descent(self.font_size);
            p.add_annotation(link_annotation(
                f(self.x + start),
                f(self.y - ascent),
                f(self.x + end),
                f(self.y + descent),
                &self.uri,
                "",
                "",
                &self.uri_alt_description,
                link,
            ));
        }
        p.set_text_rotation(0.0);
    }

    fn decoration_length(&self, fonts: &[crate::font::Font], runes: &[u32]) -> f64 {
        if self.is_last_token && runes.last() == Some(&0x20) {
            return self.width_of(fonts, &runes[..runes.len() - 1]);
        }
        self.width_of(fonts, runes)
    }

    fn visible_span(&self, fonts: &[crate::font::Font], runes: &[u32]) -> (f64, f64) {
        let width = self.width_of(fonts, runes);
        let mut from = 0;
        while from < runes.len() && runes[from] == 0x20 {
            from += 1;
        }
        let mut to = runes.len();
        while to > from && runes[to - 1] == 0x20 {
            to -= 1;
        }
        if from == runes.len() || (from == 0 && to == runes.len()) {
            return (0.0, width);
        }
        (self.width_of(fonts, &runes[..from]), self.width_of(fonts, &runes[..to]))
    }
}
