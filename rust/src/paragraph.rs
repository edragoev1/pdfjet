//! A paragraph of text lines, for TextFrame: its lines, each of one font,
//! color and link, the lines joined to the one before them with no space between, its
//! alignment, the structure it is tagged as, the label of a list item, and
//! where the frame drew it.

use crate::font::{Font, f, string_width_fb};
use crate::line_breaking::{IDEOGRAPHIC_SPACE, is_cjk_chars, is_word_break};
use crate::text_line::TextLine;

/// isCJK of the characters of the text, iterated, not collected
fn is_cjk_text(text: &str) -> bool {
    is_cjk_chars(text.chars().map(|c| c as u32))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParagraphAlignment {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone)]
pub struct Paragraph {
    // Where the frame drew it: its text's start, and its box
    pub x_text: f64,
    pub y_text: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub lines: Vec<TextLine>,
    pub alignment: ParagraphAlignment,
    pub explicit_alignment: bool,
    pub structure_type: String,
    pub list_label: Option<TextLine>,
    pub list_label_indent: f64,
    joined: Vec<bool>,
}

impl Default for Paragraph {
    fn default() -> Self {
        Paragraph::new()
    }
}

impl Paragraph {
    pub fn new() -> Paragraph {
        Paragraph {
            x_text: 0.0,
            y_text: 0.0,
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
            lines: Vec::new(),
            alignment: ParagraphAlignment::Left,
            explicit_alignment: false,
            structure_type: "P".into(),
            list_label: None,
            list_label_indent: 0.0,
            joined: Vec::new(),
        }
    }

    pub fn set_list_label(&mut self, label: TextLine, indent: f64) {
        self.list_label = Some(label);
        self.list_label_indent = f(indent);
    }

    pub fn set_structure_type(&mut self, structure_type: &str) {
        self.structure_type = structure_type.into();
    }

    pub fn add(&mut self, text: TextLine) {
        self.lines.push(text);
        self.set_joined(self.lines.len() - 1, false);
    }

    /// AddJoined: a line drawn right after the one before it, no space
    /// between, as **bold**: after a word
    pub fn add_joined(&mut self, text: TextLine) {
        self.lines.push(text);
        self.set_joined(self.lines.len() - 1, true);
    }

    fn set_joined(&mut self, index: usize, value: bool) {
        while self.joined.len() <= index {
            self.joined.push(false);
        }
        self.joined[index] = value;
    }

    /// joinsPrevious: the line is joined to the one before it, neither of
    /// their texts at the joint a space or a U+3000, nor either CJK
    pub fn joins_previous(&self, index: usize) -> bool {
        if index == 0 || index >= self.lines.len() || index >= self.joined.len() || !self.joined[index] {
            return false;
        }
        let text = &self.lines[index].text;
        let before = &self.lines[index - 1].text;
        if text.is_empty() || before.is_empty() {
            return false;
        }
        let first = text.chars().next().map_or(0, |c| c as u32);
        let last = before.chars().next_back().map_or(0, |c| c as u32);
        // A space, or a U+3000 IDEOGRAPHIC SPACE, at which the words of text
        // that is not Chinese or Japanese split, keeps them apart, as 9.2.3
        // kept them apart when the U+3000 was still in the word before
        !is_word_break(first) && !is_word_break(last) && !is_cjk_text(text) && !is_cjk_text(before)
    }

    /// spaceMovesToNext: the space after the line is drawn at the start of
    /// the next, which is not joined to it, as that space is narrower, or as
    /// the line is underlined, struck out or a link and the next's space no
    /// wider
    pub fn space_moves_to_next(&self, fonts: &[Font], index: usize) -> bool {
        if index + 1 >= self.lines.len() || self.joins_previous(index + 1) {
            return false;
        }
        let line = &self.lines[index];
        let next = &self.lines[index + 1];
        // A next text line of only spaces and U+3000 has no word: it splits
        // into none, as U+3000 alone is not Chinese or Japanese text
        let no_word = next.text.trim_matches(|c: char| c <= ' ' || c as u32 == IDEOGRAPHIC_SPACE).is_empty();
        if line.text.is_empty()
            || no_word
            || is_cjk_text(&line.text)
            || is_cjk_text(&next.text)
            || next.underline
            || next.strikeout
            || !next.uri.is_empty()
        {
            return false;
        }
        let next_space = string_width_fb(fonts, next.font, next.fallback_font, next.font_size, next.font_size, &[0x20]);
        let space = string_width_fb(fonts, line.font, line.fallback_font, line.font_size, line.font_size, &[0x20]);
        let decorated = line.underline || line.strikeout || !line.uri.is_empty();
        next_space < space || (decorated && next_space <= space)
    }

    pub fn set_text_alignment(&mut self, alignment: ParagraphAlignment) {
        self.alignment = alignment;
        self.explicit_alignment = true;
    }

    /// Whether it is right to left, as is_right_to_left_paragraph of its
    /// text: its lines read up to the first letter, its text not made
    /// (23 December 2026: each paragraph's text was made, and its
    /// characters, to read the first of them)
    pub fn is_right_to_left(&self) -> bool {
        crate::bidi::is_right_to_left_runes(self.lines.iter().flat_map(|l| l.text.chars().map(|c| c as u32)))
    }

    /// text: the text of its lines, a space between those not joined
    pub fn text(&self) -> String {
        let mut buf = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 && (self.lines[i - 1].line_breaks > 0 || !self.joins_previous(i)) {
                buf.push(' ');
            }
            buf.push_str(&line.text);
        }
        buf
    }
}

/// The text with the runes of a space or less off its ends
pub fn trim_space_text(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= 0x20)
}
