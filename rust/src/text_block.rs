//! A text block, the "textblock" element: its lines broken, measured,
//! placed and drawn in float32, as the engine has always drawn them.

use crate::font::{FontId, f, string_width_fb};
use crate::line_breaking::{Runs, lines_that_fit, text_block_lines, with_ellipsis, with_ellipsis_left};
use crate::page::{HighlightColors, PageRef, Rgb, TRANSPARENT, TextBlockLine, color_to_rgb};
use crate::rect::draw_rect_on;

#[derive(Clone, Copy, PartialEq)]
pub enum Alignment {
    Left,
    Center,
    Right,
}

pub struct TextBlock {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    font: FontId,
    fallback_font: FontId,
    font_size: f64,
    text: Vec<u32>,
    text_content: String,
    line_spacing: f64,
    padding: f64,
    text_color: Rgb,
    border_color: Option<Rgb>,
    border_width: f64,
    corner_radius: f64,
    pub language: String,
    pub alignment: Alignment,
    pub structure_type: String,
    /// Each line underlined, or struck out, in the color of the text, as
    /// Go's and Java's TextBlock draw them
    pub underline: bool,
    pub strikeout: bool,
    /// The colors of its keywords, matched ignoring case, or None
    highlight: Option<HighlightColors>,
}

impl TextBlock {
    pub fn new(font: FontId, size: f64, text: &str) -> TextBlock {
        TextBlock {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 0.0,
            font,
            fallback_font: font,
            font_size: size,
            text: text.chars().map(|c| c as u32).collect(),
            text_content: text.into(),
            line_spacing: 1.0,
            padding: 0.0,
            text_color: [0.0; 3],
            border_color: None,
            border_width: f(0.5),
            corner_radius: 0.0,
            language: String::new(),
            alignment: Alignment::Left,
            structure_type: "P".into(),
            underline: false,
            strikeout: false,
            highlight: None,
        }
    }
    pub fn set_font_size(&mut self, size: f64) {
        self.font_size = f(size);
    }
    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }
    pub fn set_size(&mut self, w: f64, h: f64) {
        self.width = f(w);
        self.height = f(h);
    }
    pub fn set_text_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.text_color = color_to_rgb(c);
        }
    }
    pub fn set_padding(&mut self, p: f64) {
        self.padding = f(p);
    }
    pub fn set_corner_radius(&mut self, r: f64) {
        self.corner_radius = f(r);
    }
    pub fn set_line_spacing(&mut self, s: f64) {
        self.line_spacing = f(s);
    }
    pub fn set_border_color(&mut self, c: i64) {
        self.border_color = if c == TRANSPARENT { None } else { Some(color_to_rgb(c)) };
    }
    /// The colors of keywords, 0xRRGGBB, matched ignoring case: a word is
    /// drawn in its keyword's color (Go's SetHighlightColors)
    pub fn set_highlight_colors(&mut self, colors: std::collections::HashMap<String, i64>) {
        let lower = colors.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        self.highlight = Some(std::sync::Arc::new(lower));
    }
    pub fn set_border_width(&mut self, w: f64) {
        self.border_width = f(w);
    }

    /// GetHeight: the height of the block, its lines and its padding, as
    /// DrawOn would draw it
    pub fn get_height(&self, fonts: &[crate::font::Font]) -> f64 {
        self.layout(fonts).3
    }

    fn text_area_width(&self) -> f64 {
        let w = f(self.width - f(2.0 * self.padding));
        if w < 0.0 { 0.0 } else { w }
    }

    pub(crate) fn layout(&self, fonts: &[crate::font::Font]) -> (Vec<TextBlockLine>, f64, f64, f64) {
        let font = &fonts[self.font];
        let size = self.font_size;
        let ascent = font.get_ascent(size);
        let descent = font.get_descent(size);
        let leading = f(f(f(ascent + descent) + font.get_line_gap(size)) * self.line_spacing);
        let string_width = |t: &[u32]| string_width_fb(fonts, self.font, self.fallback_font, size, size, t);
        let runs = Runs { font, size };
        // Words joined at a zero width space, with no space between them, may
        // make a ligature of the end of one and the start of the next; and a
        // line that needs shaping, a mark or a joiner anywhere in it, is drawn
        // with no ligatures, though a word of it alone would have them
        let usable = |paragraph: &[u32]| {
            !(font.ligates() && (paragraph.contains(&0x200b) || crate::page::needs_shaping(font, paragraph)))
        };
        // Measured by runs unless a ligature of the font takes in the space,
        // which a run joined to another could make
        let runs_of = font.measures_by_runs().then_some((&runs, &usable as &dyn Fn(&[u32]) -> bool));
        let mut lines = text_block_lines(&self.text, self.text_area_width(), &string_width, runs_of);
        let mut block_height = f(f(lines.len() as f64 * leading) + f(2.0 * self.padding));
        let y_text = f(self.y + self.padding);
        if self.height > 0.0 {
            // A line of right to left text is kept in the order it is
            // drawn, so its end, where it is cut and the "..." goes, is at
            // its left
            lines = lines_that_fit(lines, self.height, self.padding, leading, |last| TextBlockLine {
                text: if last.right_to_left { with_ellipsis_left(&last.text) } else { with_ellipsis(&last.text) },
                x_offset: 0.0,
                trailing_space: false,
                right_to_left: last.right_to_left,
            });
            block_height = self.height;
        }
        let area = self.text_area_width();
        for line in &mut lines {
            match self.alignment {
                Alignment::Center => line.x_offset = f(f(area - string_width(&line.text)) / 2.0).max(0.0),
                Alignment::Right => line.x_offset = f(area - string_width(&line.text)).max(0.0),
                // The lines of right to left paragraphs, aligned to the right
                Alignment::Left if line.right_to_left => line.x_offset = f(area - string_width(&line.text)).max(0.0),
                Alignment::Left => {}
            }
        }
        (lines, y_text, leading, block_height)
    }

    /// DrawOn: the box of the border, then the text, a paragraph or a
    /// heading; the bottom right corner of the block
    pub fn draw_on(&self, p: &mut PageRef) -> (f64, f64) {
        let (lines, y_text, leading, block_height) = self.layout(p.fonts);
        if !self.width.is_finite() {
            p.core.fail("The width of a text block is a finite number.");
            return (f(self.x + self.width), f(self.y + block_height));
        }
        p.save_graphics_state();
        if let Some(border) = self.border_color {
            draw_rect_on(
                p,
                self.x,
                self.y,
                self.width,
                block_height,
                self.corner_radius,
                None,
                Some(border),
                self.border_width,
            );
        }
        p.note_heading(&self.structure_type, &self.text_content, self.y);
        p.add_bdc(&self.structure_type, &self.language, &self.text_content, "");
        p.page.highlight = self.highlight.clone();
        p.draw_text_block(
            self.font,
            self.fallback_font,
            self.font_size,
            self.font_size,
            &lines,
            f(self.x + self.padding),
            y_text,
            leading,
            self.text_color,
            &self.language,
            (self.underline, self.strikeout),
        );
        p.page.highlight = None;
        p.add_emc();
        p.restore_graphics_state();
        (f(self.x + self.width), f(self.y + block_height))
    }
}
