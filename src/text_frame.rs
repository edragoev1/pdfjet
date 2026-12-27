//! Paragraphs laid out in a frame, row by row, and drawn: each paragraph's text
//! lines, of their own fonts, colors and links, broken into tokens at their
//! spaces and set in rows as wide as the frame; a token too wide broken at a
//! soft hyphen, or at a character a row fits; CJK text at the characters a
//! line may end at; a row of larger text lowered to fit it; justified rows; a
//! paragraph that does not fit carried on by the next DrawOn; a list item's
//! label, and the list and its items in the structure, computed in float32
//! so that the same input always gives the same bytes; and the listener told
//! of each line drawn (set_listener). Left out, as Markdown does not use them: a border
//! and DrawOnPages. A line spacing other than 1 is
//! PDFjet's JSON's (lineHeight), not Markdown's.
//!
//! The frame owns its paragraphs; a text line is known by its paragraph and
//! its place in it.

use crate::font::{Font, TextRun, f, string_width_fb};
use crate::line_breaking::{
    IDEOGRAPHIC_SPACE, cjk_line_end, is_ascii_whitespace, is_cjk, is_leading_vowel, soft_hyphen_break_at,
    split_on_whitespace, stays_with_previous,
};
use crate::markup::{runes_of, str_of};
use crate::page::PageRef;
use crate::paragraph::{Paragraph, ParagraphAlignment};
use crate::pdf::ElemId;
use crate::text_line::TextLine;
use std::rc::Rc;

/// A text line of the frame: its paragraph and its place in it
type LineRef = (usize, usize);

/// The font of a text line, its fallback font and size: what measures its
/// text, copied, not the whole line
#[derive(Clone, Copy)]
struct Measure {
    font: crate::font::FontId,
    fallback: crate::font::FontId,
    size: f64,
}

impl Measure {
    fn of(line: &TextLine) -> Measure {
        Measure { font: line.font, fallback: line.fallback_font, size: line.font_size }
    }

    /// textWidth: of the text in the text line's font, with its fallback font
    fn width(&self, fonts: &[Font], text: &[u32]) -> f64 {
        string_width_fb(fonts, self.font, self.fallback, self.size, self.size, text)
    }

    /// What the text sums to, for a text measured as it grows, a character
    /// at a time, not whole again after each: when it has no fallback font,
    /// whose width is then stringWidth's, and its font draws no ligatures
    fn run(&self, fonts: &[Font], text: &[u32]) -> Option<TextRun> {
        // A character at a time: a ligature is of the characters joined,
        // not of the runs of each, whatever the space
        let font = &fonts[self.font];
        (self.font == self.fallback && !font.ligates() && font.measures_by_runs()).then(|| font.run(text))
    }

    /// The run of the text with more after it
    fn join(&self, fonts: &[Font], run: Option<TextRun>, more: &[u32]) -> Option<TextRun> {
        run.map(|r| fonts[self.font].join_runs(r, fonts[self.font].run(more)))
    }

    /// The width of the text from its run, or measured when it has none or
    /// its run is too long to sum exactly: width's, to the bit
    fn width_of(&self, fonts: &[Font], run: Option<TextRun>, text: &[u32]) -> f64 {
        if let Some(r) = run {
            let w = fonts[self.font].run_width(r, self.size);
            if w >= 0.0 {
                return w;
            }
        }
        self.width(fonts, text)
    }
}

/// The tokens of a text line: its characters once, and where each token
/// is in them, none copied out of them
struct Tokens {
    text: Vec<u32>,
    spans: Vec<(usize, usize)>,
}

impl Tokens {
    fn len(&self) -> usize {
        self.spans.len()
    }

    fn get(&self, i: usize) -> &[u32] {
        let (s, e) = self.spans[i];
        &self.text[s..e]
    }

    /// The tokens given each on its own, joined in one text
    fn of(list: Vec<Vec<u32>>) -> Tokens {
        let mut text = Vec::with_capacity(list.iter().map(Vec::len).sum());
        let mut spans = Vec::with_capacity(list.len());
        for t in list {
            spans.push((text.len(), text.len() + t.len()));
            text.extend_from_slice(&t);
        }
        Tokens { text, spans }
    }

    /// The words of the text at its ASCII white space, as
    /// split_on_whitespace splits a text of no ideographic space
    fn words(text: Vec<u32>) -> Tokens {
        let mut spans = Vec::new();
        let mut start = None;
        for (i, &c) in text.iter().enumerate() {
            if is_ascii_whitespace(c) {
                if let Some(s) = start.take() {
                    spans.push((s, i));
                }
            } else if start.is_none() {
                start = Some(i);
            }
        }
        if let Some(s) = start {
            spans.push((s, text.len()));
        }
        Tokens { text, spans }
    }
}

/// The text of a row's part, the space after it, as a line's
// A heading, as the structure type of its paragraph says: H1 to H6
fn is_heading(p: &Paragraph) -> bool {
    let t = p.structure_type.as_bytes();
    t.len() == 2 && t[0] == b'H' && (b'1'..=b'6').contains(&t[1])
}

/// Whether the paragraph is an item of a numbered list: its label starts
/// with a digit
fn is_numbered(p: &Paragraph) -> bool {
    p.list_label.as_ref().is_some_and(|l| l.text.starts_with(|c: char| c.is_ascii_digit()))
}

// A paragraph with no text but white space, as an empty line is (a word
// processor's may hold a no-break space, to keep its line's height)
fn is_empty_paragraph(p: &Paragraph) -> bool {
    p.lines.iter().all(|l| l.text.chars().all(char::is_whitespace))
}

fn with_space(text: &[u32]) -> Vec<u32> {
    let mut t = Vec::with_capacity(text.len() + 1);
    t.extend_from_slice(text);
    t.push(0x20);
    t
}

struct RowPart {
    line: LineRef,
    text: Vec<u32>,
    x: f64,
    paragraph: usize,
    starts_paragraph: bool, // The first text of the paragraph
    ends_text_line: bool,   // The last text of the text line
}

/// Told of each line of text as the frame draws it: the line as drawn, its
/// text, font, size and color; x, the left of its first letter, and y, its
/// baseline; and the text line of the paragraphs it is a piece of, as the
/// paragraph's index and the line's in it, or None for a list's label, so
/// that a program can tell which of its text a point on the page is (hit
/// testing). The pieces of a source are drawn in the order of its text,
/// whole words, or a word cut at a soft hyphen (ending with a hyphen) or
/// where it does not fit.
///
/// Two things to know when matching the pieces with their sources: a space
/// at the start of a text line (before a bold word, say) is drawn at the
/// end of the piece before it, so it comes with the source before; and a
/// word's soft hyphens (U+00AD) where it is not broken stay in the text of
/// its piece, drawn as nothing.
pub type Listener = Box<dyn FnMut(&TextLine, f64, f64, Option<(usize, usize)>)>;

pub struct TextFrame {
    pub paragraphs: Vec<Paragraph>,
    listener: Option<Listener>,
    line_spacing: f64,
    // The space between paragraphs that set_paragraph_gap sets, in points,
    // when it was set: the rows are then off the grid
    paragraph_gap: Option<f64>,
    // set_word_processor_layout: the paragraphs laid out as in a word
    // processor
    word_processor: bool,
    // set_first_row_ascent: how far under the frame's top the baseline of a
    // first row that hangs is at least; and how far the last one drawn
    // needed to be for its own text
    first_row_ascent: f64,
    first_row_needs: f64,
    // Whether the token is the rest of a word longer than a row, of text
    // lines joined with no space between, begun on a row before
    in_long_word: bool,
    // Whether the open row is the frame's first, just under its top
    row_hangs: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    text_bottom: f64, // The bottom of the text drawn by the last DrawOn
    // The text line that sets the grid of the lines, found the first time
    // the frame places a row, and whether it was looked for
    grid_line: Option<LineRef>,
    grid_found: bool,
    paragraph_index: usize,
    line_index: usize,
    // The tokens of the text line being drawn, shared, so that keeping
    // them while measuring copies no text; and where the token being drawn
    // goes on from, when a row took its head (a long word over many rows:
    // copying its rest for each took time that grew with the square of it)
    tokens: Option<Rc<Tokens>>,
    token_start: usize,
    token_index: usize,
    element_paragraph: Option<usize>,
    element: Option<ElemId>,
    continued_paragraph: Option<usize>,
    // The paragraph that has text drawn, and so its label, by this DrawOn or
    // one before (set_word_processor_layout): a first row of spaces only,
    // justified, draws nothing, and the label goes with the next
    begun_paragraph: Option<usize>,
    in_list: bool,
    // The open list is a numbered one (set_word_processor_layout)
    list_numbered: bool,
    in_item: bool,
    x_text: f64,
    y_text: f64,
    row_open: bool,
    row_placed: bool,
    first_row: bool,
    // The rows are on the lines of the grid, counted from 0 at the top of
    // the frame. The open row, or the row drawn last, is on line row_index,
    // and the next row goes on line next_index or lower: one line under the
    // row before, two lines after a paragraph, with the empty line between.
    // A row of text larger than the grid's goes lower, by whole lines, for
    // what its larger text rises above the ascent of the grid's text
    // (row_above) and what the larger text of the row before reaches below
    // its descent (below_extra). The row's base and the extra below it,
    // which its line is counted from, are kept while it is open.
    row_index: usize,
    next_index: usize,
    row_base: usize,
    row_below: f64,   // The extra below the row before the open one
    below_extra: f64, // The extra below the row drawn last
    row_empty: usize, // The empty lines of the grid above the open row
    // With set_paragraph_gap, how far the rows are below their lines of the
    // grid, in points: of the rows from here on, and of the open row
    shift: f64,
    row_shift: f64,
    row_above: f64,   // The extra above of the text lines on the open row
    row_descent: f64, // The deepest descent of the text lines on the open row
    row_bottom: f64,  // The bottom of the last row drawn
    join_reserved: bool,
    leading_space: bool,
    row_end_space: bool,
    row: Vec<RowPart>,
}

impl TextFrame {
    pub fn new(paragraphs: Vec<Paragraph>) -> TextFrame {
        TextFrame {
            paragraphs,
            listener: None,
            line_spacing: 1.0,
            paragraph_gap: None,
            word_processor: false,
            first_row_ascent: 0.0,
            first_row_needs: 0.0,
            in_long_word: false,
            row_hangs: false,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            text_bottom: 0.0,
            grid_line: None,
            grid_found: false,
            paragraph_index: 0,
            line_index: 0,
            tokens: None,
            token_start: 0,
            token_index: 0,
            element_paragraph: None,
            element: None,
            continued_paragraph: None,
            begun_paragraph: None,
            in_list: false,
            list_numbered: false,
            in_item: false,
            x_text: 0.0,
            y_text: 0.0,
            row_open: false,
            row_placed: false,
            first_row: false,
            row_index: 0,
            next_index: 0,
            row_base: 0,
            row_below: 0.0,
            below_extra: 0.0,
            row_empty: 0,
            shift: 0.0,
            row_shift: 0.0,
            row_above: 0.0,
            row_descent: 0.0,
            row_bottom: 0.0,
            join_reserved: false,
            leading_space: false,
            row_end_space: false,
            row: Vec::new(),
        }
    }

    /// Sets the listener told of each line of text as it is drawn, or None
    /// for none: not of the lines draw_on(None) only measures.
    pub fn set_listener(&mut self, listener: Option<Listener>) {
        self.listener = listener;
    }

    /// Tells the listener of a line drawn, a piece of the source; not when
    /// the frame only measures (no page), as nothing is drawn then, and not
    /// of an empty piece, which draws nothing: the part a text line leaves
    /// at the end of a row when its first word goes on the next
    fn tell(&mut self, drawing: bool, line: &TextLine, source: Option<LineRef>) {
        if drawing
            && !line.text.is_empty()
            && let Some(listener) = self.listener.as_mut()
        {
            listener(line, line.x, line.y, source);
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn set_width(&mut self, w: f64) {
        self.w = f(w);
    }

    pub fn set_height(&mut self, h: f64) {
        self.h = f(h);
    }

    /// The distance of the rows, a multiple of the font's (its body and
    /// line gap); 1 unless set, as Markdown draws. From 0.8 to 3, NaN taken
    /// as 1, as in the other ports. The empty line between paragraphs is one
    /// line of the same spacing, unless set_paragraph_gap sets the gap.
    pub fn set_line_spacing(&mut self, spacing: f64) {
        let spacing = if spacing.is_nan() { 1.0 } else { f(spacing) };
        self.line_spacing = spacing.clamp(f(0.8), 3.0);
    }

    /// SetParagraphGap: the space between paragraphs, in points, 0 or more:
    /// from the bottom of the text of a paragraph to the top of the text of
    /// the next, so paragraphs never overlap; a negative gap or NaN is taken
    /// as 0. The rows are then off the grid: a row of larger text goes lower
    /// by as much as it needs, not by whole lines, and the lines of frames
    /// side by side may not line up. Without it, one empty line of the grid
    /// separates the paragraphs.
    pub fn set_paragraph_gap(&mut self, gap: f64) {
        self.paragraph_gap = Some(if gap > 0.0 { f(gap) } else { 0.0 });
    }

    /// SetWordProcessorLayout: true lays the paragraphs out as a word
    /// processor does, the rows after the first on the grid, so the lines
    /// of frames side by side line up:
    /// - A paragraph goes on the next line, as a wrapped line does, and an
    ///   empty paragraph is the empty line.
    /// - The first row hangs just under the top of the frame, as low as its
    ///   tallest text needs, off the grid; the next is on the first line of
    ///   the grid with room under it.
    /// - A heading (structure type H1 to H6) has one empty line above it,
    ///   none at the top of the frame, after an empty paragraph, or when it
    ///   is all smaller than the frame's main text; and it goes on in the
    ///   next frame with the first line of its text, never last in a frame.
    /// - Larger text lowers its row only for what it needs past the room its
    ///   line has spare: what the line spacing adds, and 0.15 of the size of
    ///   the grid's text, of the room fonts keep for accents. Smaller text
    ///   under larger leaves it the room it does not need.
    /// - A word longer than a row fills each row, also when it is of text
    ///   lines joined with no space between (another language or style).
    /// - A list's item is its indent (Paragraph::set_list_label) in from the
    ///   left of the frame, every row of it, its label at the left of the
    ///   frame and not outside it; at most half the width. The list is tagged
    ///   as numbered (/ListNumbering) when its labels start with a digit; a
    ///   bulleted and a numbered one in a row are two lists, and so is a
    ///   numbered one from "1." after another.
    ///
    /// False unless set. With set_paragraph_gap, whose rows are off the
    /// grid, only the headings kept with their text, the long words and the
    /// lists are so.
    pub fn set_word_processor_layout(&mut self, on: bool) {
        self.word_processor = on;
    }

    /// SetFirstRowAscent: the baseline of a first row that hangs
    /// (set_word_processor_layout) at least this far under the top of the frame,
    /// lower than its text needs, and the grid of the rows after it as much
    /// lower, so that the rows of frames side by side are level from the
    /// first: each frame given the most that get_first_row_ascent tells of
    /// them. 0, or NaN, for as low as its own text needs.
    pub fn set_first_row_ascent(&mut self, ascent: f64) {
        self.first_row_ascent = if ascent > 0.0 { f(ascent) } else { 0.0 };
    }

    /// GetFirstRowAscent: how far under the top of the frame the baseline of
    /// the first row had to be for its own text, whatever
    /// set_first_row_ascent says, when the frame was last drawn, measured or
    /// skipped; 0 when it had no row, or one that does not hang.
    pub fn get_first_row_ascent(&self) -> f64 {
        self.first_row_needs
    }

    /// The text line of the grid, found the first time: the frame's main
    /// text, whose ascent below the top of the frame is the baseline of the
    /// grid's first line, and whose line advance the distance between its
    /// lines. Asked for only when the frame has text.
    fn grid(&mut self) -> LineRef {
        if !self.grid_found {
            self.grid_found = true;
            self.grid_line = self.grid_text();
        }
        self.grid_line.unwrap()
    }

    fn grid_ref(&self) -> &TextLine {
        self.line(self.grid_line.unwrap())
    }

    /// baselineAt: the baseline of the line of the grid at the index, found
    /// from the index each time, and not by adding a line to the baseline
    /// before, so that the baselines of a long text do not drift
    fn baseline_at(&self, fonts: &[Font], index: usize) -> f64 {
        let line = self.grid_ref();
        let origin = f(self.y + self.grid_ascent(fonts));
        f(origin + f(f(index as f64) * self.line_advance(fonts, line)))
    }

    // How far under the frame's top the first line of the grid is: the
    // ascent of the grid's text, or lower (set_first_row_ascent)
    fn grid_ascent(&self, fonts: &[Font]) -> f64 {
        let line = self.grid_ref();
        let ascent = fonts[line.font].get_ascent(line.font_size);
        let hangs = self.word_processor && self.paragraph_gap.is_none();
        if hangs { ascent.max(self.first_row_ascent) } else { ascent }
    }

    /// placeFor: the line of the grid of the open row, and how far below it
    /// the row goes, for text on it that rises the extra above the grid's
    /// text. On the grid, the empty lines above the row take up to half of
    /// each of them of the extra of the row before and of this row, and whole
    /// lines more the rest; with set_paragraph_gap, the row goes lower by the
    /// extra.
    fn place_for(&self, fonts: &[Font], above: f64) -> (usize, f64) {
        let extra = f(self.row_below + above);
        if self.paragraph_gap.is_some() {
            return (self.row_base, f(self.row_shift + extra));
        }
        if self.row_hangs {
            let g = self.grid_ref();
            let lowered = f(self.grid_ascent(fonts) - fonts[g.font].get_ascent(g.font_size));
            return (self.row_base, f(self.row_shift + f(extra - lowered).max(0.0)));
        }
        let room = f(f(f(self.row_empty as f64) * self.line_advance(fonts, self.grid_ref())) / 2.0);
        (self.row_base + self.lines_for(fonts, f(extra - room)), self.row_shift)
    }

    /// linesFor: how many lines of the grid the extra height takes: none for
    /// none, and a whole line for a part of one; an extra within a thousandth
    /// of a line of whole lines takes those lines
    fn lines_for(&self, fonts: &[Font], mut extra: f64) -> usize {
        let step = self.line_advance(fonts, self.grid_ref());
        if self.word_processor {
            let g = self.grid_ref();
            let body = fonts[g.font].get_body_height(g.font_size);
            extra = f(extra - f(f(step - body).max(0.0) + f(f(0.15) * g.font_size)));
        }
        if extra.is_nan() || extra <= 0.0 || step.is_nan() || step <= 0.0 {
            return 0;
        }
        f(f(extra / step) - f(0.001)).ceil().max(0.0) as usize
    }

    /// extraAbove: how far the text line rises above the ascent of the
    /// grid's text, when it is larger than that text; text of the grid's
    /// size or smaller, inline code or a word in another font, never moves a
    /// row. With set_word_processor_layout, smaller text is less than 0,
    /// what it rises less, which the larger text of the row before may take.
    /// With set_paragraph_gap, whose rows are off the grid, it is the
    /// difference of the two ascents for any text, less than 0 for text that
    /// rises less: the gap is from the text itself, in any font and size
    fn extra_above(&self, fonts: &[Font], line: &TextLine) -> f64 {
        let g = self.grid_ref();
        if self.paragraph_gap.is_some() {
            return f(fonts[line.font].get_ascent(line.font_size) - fonts[g.font].get_ascent(g.font_size));
        }
        let extra = f(fonts[line.font].get_ascent(line.font_size) - fonts[g.font].get_ascent(g.font_size));
        if self.word_processor && line.font_size < g.font_size {
            return extra.min(0.0);
        }
        if line.font_size <= g.font_size {
            return 0.0;
        }
        extra.max(0.0)
    }

    /// extraBelow: how far the text line reaches below the descent of the
    /// grid's text, when it is larger than that text; with
    /// set_paragraph_gap, the difference of the two descents for any text
    fn extra_below(&self, fonts: &[Font], line: &TextLine) -> f64 {
        let g = self.grid_ref();
        if self.paragraph_gap.is_some() {
            return f(fonts[line.font].get_descent(line.font_size) - fonts[g.font].get_descent(g.font_size));
        }
        if line.font_size <= g.font_size {
            return 0.0;
        }
        f(fonts[line.font].get_descent(line.font_size) - fonts[g.font].get_descent(g.font_size)).max(0.0)
    }

    /// gridText: the frame's main text, the first of its text lines in the
    /// font and the size that most of its characters are in. The characters
    /// of smaller text in a paragraph, inline code at 0.9 of the size, count
    /// for the text around it: for the text of the next larger size in the
    /// paragraph, when they are at least 0.8 of that size. A paragraph of
    /// mostly code then has the grid of its text, and the rows of that text,
    /// taller than the code's, one line apart.
    fn grid_text(&self) -> Option<LineRef> {
        let same = |a: &TextLine, b: &TextLine| a.font == b.font && a.font_size == b.font_size;
        let mut first: Vec<LineRef> = Vec::new();
        let mut counts: Vec<usize> = Vec::new();
        let mut styles: Vec<LineRef> = Vec::new(); // Those of the paragraph, in the order they come
        let mut counted: Vec<usize> = Vec::new(); // The characters of each in the paragraph
        for (pi, paragraph) in self.paragraphs.iter().enumerate() {
            styles.clear();
            counted.clear();
            for (li, line) in paragraph.lines.iter().enumerate() {
                if !first.iter().any(|&r| same(self.line(r), line)) {
                    first.push((pi, li));
                    counts.push(0);
                }
                let i = match styles.iter().position(|&r| same(self.line(r), line)) {
                    Some(i) => i,
                    None => {
                        styles.push((pi, li));
                        counted.push(0);
                        styles.len() - 1
                    }
                };
                counted[i] += line.text.chars().count();
            }
            for (i, &key) in styles.iter().enumerate() {
                let k = self.line(key);
                let mut target = key;
                for &other in &styles {
                    let o = self.line(other);
                    if o.font_size > k.font_size
                        && f(o.font_size * f(0.8)) <= k.font_size
                        && (target == key || o.font_size < self.line(target).font_size)
                    {
                        target = other;
                    }
                }
                let t = self.line(target);
                let at = first.iter().position(|&r| same(self.line(r), t)).unwrap();
                counts[at] += counted[i];
            }
        }
        let mut best = None;
        let mut most: Option<usize> = None;
        for (i, &n) in counts.iter().enumerate() {
            if most.is_none_or(|m| n > m) {
                most = Some(n);
                best = Some(first[i]);
            }
        }
        best
    }

    /// firstRowHeight: the height of the first row of the paragraphs in a
    /// frame of the width, from the top of the frame to the bottom of the
    /// row: what has to fit for the frame to start, with the lines of the
    /// grid its larger text goes down by; 0 when they have no text lines
    pub(crate) fn first_row_height(
        fonts: &[Font],
        paragraphs: Vec<Paragraph>,
        width: f64,
        spacing: Option<f64>,
    ) -> f64 {
        let mut frame = TextFrame::new(paragraphs);
        if let Some(s) = spacing {
            frame.set_line_spacing(s);
        }
        frame.set_location(0.0, 0.0);
        frame.set_width(width);
        frame.set_height(0.001); // No row after the first fits
        frame.draw_on(fonts, None); // With no page the text is measured and kept
        frame.get_text_bottom()
    }

    /// More than the height of the first row of the paragraphs in a frame
    /// of their own, by their fonts and sizes alone, nothing measured: the
    /// row is on the first line of the grid, lower by whole lines only as
    /// far as its largest text rises above the grid's, so its text ends
    /// above the largest ascent, a line of the grid and the largest descent
    /// of its text lines; one point more for the roundings. What
    /// first_row_height is never more than (checked in a debug build)
    pub(crate) fn first_row_height_at_most(fonts: &[Font], paragraphs: &[Paragraph], spacing: Option<f64>) -> f64 {
        let spacing = spacing.map_or(1.0, |s| if s.is_nan() { 1.0 } else { f(s) }.clamp(f(0.8), 3.0));
        let (mut ascent, mut descent, mut advance) = (0.0f64, 0.0f64, 0.0f64);
        for line in paragraphs.iter().flat_map(|p| &p.lines) {
            let font = &fonts[line.font];
            ascent = ascent.max(font.get_ascent(line.font_size));
            descent = descent.max(font.get_descent(line.font_size));
            advance =
                advance.max(f(f(font.get_body_height(line.font_size) + font.get_line_gap(line.font_size)) * spacing));
        }
        ascent + advance + descent + 1.0
    }

    pub fn get_text_bottom(&self) -> f64 {
        self.text_bottom
    }

    pub fn has_more_text(&self) -> bool {
        self.paragraph_index < self.paragraphs.len()
    }

    fn line(&self, r: LineRef) -> &TextLine {
        &self.paragraphs[r.0].lines[r.1]
    }

    /// DrawOn: the paragraphs from where the last DrawOn stopped, as many as
    /// fit; with no page, measured, and where it starts kept for the next
    pub fn draw_on(&mut self, fonts: &[Font], page: Option<&mut PageRef>) -> (f64, f64) {
        let measuring = page.is_none();
        self.draw(fonts, page, measuring)
    }

    /// Skip: past what fits, as DrawOn with a page goes, drawing nothing, so
    /// that the next DrawOn or Skip goes on after it. With SetHeight and
    /// HasMoreText it tells how much of the text a column of a height takes:
    /// for columns of one height, the text shared out evenly among them, the
    /// shortest height at which none is left.
    pub fn skip(&mut self, fonts: &[Font]) -> (f64, f64) {
        self.draw(fonts, None, false)
    }

    // The text drawn on the page, or with none only placed; kept, where the
    // frame started, when measured
    fn draw(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, measuring: bool) -> (f64, f64) {
        let start_paragraph = self.paragraph_index;
        let start_line = self.line_index;
        let continued = start_line > 0 || self.tokens.is_some();
        let start_tokens = if measuring { self.tokens.clone() } else { None };
        let start_token = self.token_index;
        let start_token_start = self.token_start;
        let start_begun = self.begun_paragraph;
        let start_in_long_word = self.in_long_word;
        self.element_paragraph = None;
        self.element = None;
        self.continued_paragraph = if continued { Some(start_paragraph) } else { None };
        let (x, w) = (self.x, self.w);
        let mut bottom = self.draw_paragraphs(fonts, page.as_deref_mut());
        // Back from the last paragraph's, a list's item (inset)
        (self.x, self.w) = (x, w);
        self.close_list(page);
        self.text_bottom = bottom;
        if self.h > 0.0 {
            bottom = f(self.y + self.h);
        }
        if measuring {
            self.paragraph_index = start_paragraph;
            self.line_index = start_line;
            self.tokens = start_tokens;
            self.token_index = start_token;
            self.token_start = start_token_start;
            self.begun_paragraph = start_begun;
            self.in_long_word = start_in_long_word;
        }
        (f(self.x + self.w), bottom)
    }

    /// inset: how far in from the left of the frame the rows of the paragraph
    /// are, a list's item's, with set_word_processor_layout
    fn inset(&self, pi: usize, width: f64) -> f64 {
        let p = &self.paragraphs[pi];
        if !self.word_processor || p.list_label.is_none() {
            return 0.0;
        }
        p.list_label_indent.min(f(width / 2.0)).max(0.0)
    }

    fn draw_paragraphs(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>) -> f64 {
        self.x_text = self.x;
        self.row_open = false;
        self.row_placed = false;
        self.first_row = false;
        self.row_hangs = false;
        self.first_row_needs = 0.0;
        self.row_index = 0;
        self.next_index = 0;
        self.below_extra = 0.0;
        self.shift = 0.0;
        self.join_reserved = false;
        self.leading_space = false;
        self.row_end_space = false;
        self.row.clear();
        self.row_bottom = self.y;
        let mut bottom = self.y;
        let (x, w) = (self.x, self.w);
        while self.paragraph_index < self.paragraphs.len() {
            let pi = self.paragraph_index;
            let inset = self.inset(pi, w);
            (self.x, self.w) = (f(x + inset), f(w - inset));
            self.x_text = self.x;
            while self.line_index < self.paragraphs[pi].lines.len() {
                let lr = (pi, self.line_index);
                if !self.row_open && !self.open_row(fonts, lr) {
                    self.draw_row(fonts, page.as_deref_mut(), false);
                    return bottom.max(self.row_bottom);
                }
                if self.tokens.is_none() {
                    if self.line_index == 0 {
                        let line = self.line(lr);
                        let y1 = f(self.y_text - fonts[line.font].get_ascent(line.font_size));
                        let (x, x_text, y_text) = (self.x, self.x_text, self.y_text);
                        let p = &mut self.paragraphs[pi];
                        p.x1 = x;
                        p.y1 = y1;
                        p.x_text = x_text;
                        p.y_text = y_text;
                    }
                    self.tokens = Some(Rc::new(self.tokenize(fonts, lr)));
                    self.token_index = 0;
                    self.token_start = 0;
                }
                if !self.draw_tokens(fonts, page.as_deref_mut(), pi, lr) {
                    self.draw_row(fonts, page.as_deref_mut(), false);
                    return bottom.max(self.row_bottom);
                }
                let line = self.line(lr);
                let y2 = f(self.y_text + fonts[line.font].get_descent(line.font_size));
                let line_breaks = line.line_breaks;
                let x_text = self.x_text;
                let p = &mut self.paragraphs[pi];
                p.x2 = x_text;
                p.y2 = y2;
                bottom = y2;
                self.tokens = None;
                self.token_index = 0;
                self.token_start = 0;
                self.line_index += 1;
                if line_breaks > 0 && self.line_index < self.paragraphs[pi].lines.len() {
                    self.draw_row(fonts, page.as_deref_mut(), true);
                    self.x_text = self.x;
                    self.row_open = false;
                    // An empty row, a line of the grid, for each more break
                    self.next_index = self.row_index + line_breaks as usize;
                }
            }
            self.draw_row(fonts, page.as_deref_mut(), true);
            self.x_text = self.x;
            self.row_open = false;
            if !self.paragraphs[pi].lines.is_empty() {
                // The next paragraph after an empty line of the grid, on the
                // next line without it, or after the gap: from the bottom of
                // the grid's text to its top
                self.next_index = self.row_index + if self.word_processor { 1 } else { 2 };
                // A heading after an empty line of its own, unless the
                // paragraph before is empty, an empty line already
                if self.word_processor
                    && !is_empty_paragraph(&self.paragraphs[pi])
                    && self.paragraphs.get(pi + 1).is_some_and(is_heading)
                    && !self.smaller_heading(pi + 1)
                {
                    self.next_index += 1;
                }
                if let Some(gap) = self.paragraph_gap {
                    let g = self.grid_ref();
                    let font = &fonts[g.font];
                    let below = f(font.get_descent(g.font_size) + gap);
                    let apart = f(below + font.get_ascent(g.font_size));
                    let advance = self.line_advance(fonts, g);
                    self.next_index = self.row_index + 1;
                    self.shift = f(self.shift + f(apart - advance));
                }
            }
            self.paragraph_index += 1;
            self.line_index = 0;
        }
        bottom.max(self.row_bottom)
    }

    /// smallerHeading: whether the heading at the index is all smaller than
    /// the text of the frame, of the grid: it sets off nothing, and the
    /// empty line above it would look like a line of the text left out. Not
    /// when the grid's text is itself a heading, a long title over a few
    /// words
    fn smaller_heading(&self, pi: usize) -> bool {
        let Some(grid) = self.grid_line else { return false };
        let size = self.line(grid).font_size;
        !is_heading(&self.paragraphs[grid.0]) && self.paragraphs[pi].lines.iter().all(|l| l.font_size < size)
    }

    /// openRow: a row for the text line, on the next line of the grid, or
    /// lower for a text line larger than the grid's text, or at the top of
    /// the frame; false when it does not fit the frame. The first row of a
    /// frame always fits, so the text keeps flowing.
    fn open_row(&mut self, fonts: &[Font], lr: LineRef) -> bool {
        self.grid();
        let first = !self.row_placed;
        self.row_hangs = first && self.word_processor && self.paragraph_gap.is_none();
        self.row_base = if first { 0 } else { self.next_index };
        self.row_below = if first { 0.0 } else { self.below_extra };
        self.row_shift = if first { 0.0 } else { self.shift };
        self.row_empty = if first { 0 } else { self.next_index.saturating_sub(self.row_index + 1) };
        let line = self.line(lr);
        let above = self.extra_above(fonts, line);
        let descent = fonts[line.font].get_descent(line.font_size);
        if !first && !self.fits(fonts, above, descent) {
            return false;
        }
        // A heading kept with the first line of the text it heads: one that
        // would be the last of the frame goes on in the next with it
        if !first
            && self.word_processor
            && lr.1 == 0
            && self.tokens.is_none()
            && !self.fits_with_next(fonts, lr.0, above)
        {
            return false;
        }
        self.row_above = above;
        self.row_descent = descent;
        let (index, shift) = self.place_for(fonts, 0.0);
        self.row_index = index;
        self.x_text = self.x;
        self.y_text = f(self.baseline_at(fonts, index) + shift);
        self.row_open = true;
        self.first_row = first;
        self.row_placed = true;
        true
    }

    /// fitsWithNext: the heading of the paragraph at the index, on the row
    /// about to open, and the first line of the paragraph after it, as on
    /// the next row, both fit in the frame; true for any other paragraph,
    /// and for a heading with no text after it
    fn fits_with_next(&self, fonts: &[Font], pi: usize, above: f64) -> bool {
        let (Some(heading), Some(next)) = (self.paragraphs.get(pi), self.paragraphs.get(pi + 1)) else {
            return true;
        };
        if self.h <= 0.0 || !is_heading(heading) || is_empty_paragraph(next) || next.lines.is_empty() {
            return true;
        }
        let (Some(h), Some(n)) = (heading.lines.first(), next.lines.first()) else {
            return true;
        };
        let (index, shift) = self.place_for(fonts, above);
        let below = self.extra_below(fonts, h);
        let next_index = index + 1 + self.lines_for(fonts, f(below + self.extra_above(fonts, n)));
        let bottom = f(f(self.baseline_at(fonts, next_index) + shift) + fonts[n.font].get_descent(n.font_size));
        bottom <= f(self.y + self.h)
    }

    /// fits: the open row, or the row about to open, fits in the height of
    /// the frame with text that rises the extra above the grid's text and
    /// reaches the descent below its baseline, and the text it has: the line
    /// of the grid it goes on for them, and the bottom of its deepest text
    fn fits(&self, fonts: &[Font], mut above: f64, mut descent: f64) -> bool {
        if self.h <= 0.0 {
            return true;
        }
        if self.row_open {
            above = above.max(self.row_above);
            descent = descent.max(self.row_descent);
        }
        let (index, shift) = self.place_for(fonts, above);
        f(f(self.baseline_at(fonts, index) + shift) + descent) <= f(self.y + self.h)
    }

    /// drawTokens: the tokens of the text line from where it stopped, in
    /// rows, each row drawn as it is full; false when a row does not fit
    fn draw_tokens(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, pi: usize, lr: LineRef) -> bool {
        // A text line of no words, of spaces only, draws nothing and does
        // not move the row
        let words = self.token_index < self.tokens.as_ref().map_or(0, |t| t.len());
        if words && self.row_open {
            let line = self.line(lr);
            let above = self.extra_above(fonts, line);
            let descent = fonts[line.font].get_descent(line.font_size);
            if !self.first_row && !self.fits(fonts, above, descent) {
                // The text line would lower the open row past the bottom of
                // the frame, so it stays for the next one
                return false;
            }
            self.row_above = self.row_above.max(above);
            self.row_descent = self.row_descent.max(descent);
        }
        let m = Measure::of(self.line(lr));
        let mut buf: Vec<u32> = Vec::new();
        let mut run_length = 0.0;
        let joins_next_line = self.paragraphs[pi].joins_previous(self.line_index + 1);
        let space_moves = !joins_next_line && self.paragraphs[pi].space_moves_to_next(fonts, self.line_index);
        loop {
            let count = self.tokens.as_ref().map_or(0, |t| t.len());
            if self.token_index >= count {
                break;
            }
            if !self.row_open && !self.open_row(fonts, lr) {
                return false;
            }
            let last = self.token_index == count - 1;
            let joins_next = last && joins_next_line;
            let space_to_next = last && space_moves;
            let leading = self.leading_space && self.token_index == 0 && self.x_text > self.x;
            self.leading_space = false;
            let tokens = self.tokens.clone().unwrap();
            let shared = tokens.get(self.token_index);
            let with_space: Vec<u32>;
            let token: &[u32] = if leading {
                let t = &shared[self.token_start..];
                let mut l = Vec::with_capacity(t.len() + 1);
                l.push(0x20);
                l.extend_from_slice(t);
                with_space = l;
                &with_space
            } else {
                &shared[self.token_start..]
            };
            // textOf: the token, and the space after it but when it joins the
            // next line or its space moves to it
            // A word measured once: its run, when its font sums one, gives
            // its width and, with the space's, the width of the two, to the
            // bit as measuring them again would
            let run = if token.len() <= 64 { m.run(fonts, token) } else { None };
            let add_text = |buf: &mut Vec<u32>| -> f64 {
                let start = buf.len();
                buf.extend_from_slice(token);
                let space = !(joins_next || space_to_next);
                if space {
                    buf.push(0x20);
                }
                match run {
                    Some(r) if space => m.width_of(fonts, m.join(fonts, Some(r), &[0x20]), &buf[start..]),
                    Some(r) => m.width_of(fonts, Some(r), &buf[start..]),
                    None => m.width(fonts, &buf[start..]),
                }
            };
            let available = f(f(self.x + self.w) - self.x_text);
            let reserved = self.join_reserved && self.token_index == 0;
            self.join_reserved = false;
            let token_width = match run {
                Some(r) => m.width_of(fonts, Some(r), token),
                None => width_within(fonts, m, token, f(available - run_length)),
            };
            let mut joined = 0.0;
            if joins_next {
                joined = self.joined_width(fonts, pi, self.line_index, f(run_length + token_width), available);
            }
            // A word no row holds, of text lines joined: each piece where
            // there is room, the next on after it, the row's end broken
            // between characters (set_word_processor_layout); and the rest of
            // such a word begun on a row before, its last piece too
            let never_fits = self.word_processor
                && !leading
                && !reserved
                && (self.in_long_word
                    || joins_next && {
                        // Measured up to a row, not only up to the room left
                        // on this one
                        let own = width_within(fonts, m, token, self.w);
                        f(own + self.joined_width(fonts, pi, self.line_index, own, self.w)) > self.w
                    });
            self.in_long_word = never_fits;
            if never_fits {
                if f(run_length + token_width) <= available {
                    run_length = f(run_length + add_text(&mut buf));
                    self.token_index += 1;
                    self.token_start = 0;
                    self.in_long_word = joins_next;
                    self.leading_space = space_to_next;
                    continue;
                }
                let head = self.head_within(fonts, m, token, f(available - run_length));
                if head > 0 && head < token.len() {
                    buf.extend_from_slice(&token[..head]);
                    self.token_start += head;
                    self.add_to_row(pi, lr, std::mem::take(&mut buf), false);
                    self.draw_row(fonts, page.as_deref_mut(), false);
                    run_length = 0.0;
                    self.x_text = self.x;
                    self.row_open = false;
                    self.next_index = self.row_index + 1;
                    continue;
                }
            }
            if reserved || f(f(run_length + token_width) + joined) <= available {
                run_length = f(run_length + add_text(&mut buf));
                self.token_index += 1;
                self.token_start = 0;
                self.join_reserved = joins_next;
                self.leading_space = space_to_next;
                continue;
            }
            if joins_next && buf.is_empty() && self.x_text == self.x && f(run_length + token_width) <= available {
                run_length = f(run_length + add_text(&mut buf));
                self.token_index += 1;
                self.token_start = 0;
                continue;
            }
            let room = f(available - run_length);
            // The rest of a token broken at a soft hyphen goes on from
            // after it, not copied
            let hyphen = soft_hyphen_break_at(token, room, &|head: &[u32]| m.width(fonts, head));
            if let Some(k) = hyphen {
                buf.extend_from_slice(&token[..k]);
                buf.push(0x2d);
                self.token_start += k + 1 - usize::from(leading);
            } else if buf.is_empty() && self.x_text == self.x {
                let head = self.head_that_fits(fonts, m, token);
                if head == token.len() {
                    run_length = f(run_length + add_text(&mut buf));
                    self.token_index += 1;
                    self.token_start = 0;
                    self.leading_space = space_to_next;
                    continue;
                }
                buf.extend_from_slice(&token[..head]);
                // (A leading space is never here: it needs the row begun)
                self.token_start += head - usize::from(leading);
            }
            if leading && buf.is_empty() {
                self.row_end_space = true;
            }
            self.add_to_row(pi, lr, std::mem::take(&mut buf), false);
            self.draw_row(fonts, page.as_deref_mut(), false);
            run_length = 0.0;
            self.x_text = self.x;
            self.row_open = false;
            self.next_index = self.row_index + 1;
        }
        let width = m.width(fonts, &buf);
        self.add_to_row(pi, lr, buf, true);
        self.x_text = f(self.x_text + width);
        true
    }

    /// joinedWidth: of the first words of the text lines joined to this one,
    /// which go on its row with its last token
    fn joined_width(&self, fonts: &[Font], pi: usize, index: usize, before: f64, available: f64) -> f64 {
        let paragraph = &self.paragraphs[pi];
        let mut width = 0.0;
        let mut i = index + 1;
        while i < paragraph.lines.len() && (i == index + 1 || paragraph.joins_previous(i)) {
            let line = &paragraph.lines[i];
            let words = split_on_whitespace(&runes_of(&line.text));
            let first: &[u32] = words.first().map_or(&[], |w| w.as_slice());
            width = f(width + Measure::of(line).width(fonts, first));
            if words.len() > 1 || f(before + width) > available {
                break;
            }
            i += 1;
        }
        width
    }

    /// headThatFits: the length of the start of the token, whole
    /// characters, that fits the width of the frame, one character at least
    fn head_that_fits(&self, fonts: &[Font], m: Measure, token: &[u32]) -> usize {
        self.head_within(fonts, m, token, self.w).max(next_character_break_in(token, 0))
    }

    // The length of the start of the token, whole characters, no wider
    // than the width given; 0 when its first character is wider
    fn head_within(&self, fonts: &[Font], m: Measure, token: &[u32], limit: f64) -> usize {
        let first = next_character_break_in(token, 0);
        if m.width(fonts, &token[..first]) > limit {
            return 0;
        }
        let mut end = first;
        let mut run = m.run(fonts, &token[..end]);
        while end < token.len() {
            let next = next_character_break_in(token, end);
            let grown = m.join(fonts, run, &token[end..next]);
            if m.width_of(fonts, grown, &token[..next]) > limit {
                break;
            }
            end = next;
            run = grown;
        }
        end
    }

    fn add_to_row(&mut self, pi: usize, lr: LineRef, text: Vec<u32>, ends_text_line: bool) {
        let p = &self.paragraphs[pi];
        let first = self.row.is_empty() && self.line_index == 0 && self.x_text == p.x_text && self.y_text == p.y_text;
        self.row.push(RowPart {
            line: lr,
            text,
            x: self.x_text,
            paragraph: pi,
            starts_paragraph: first,
            ends_text_line,
        });
    }

    /// drawRow: the parts of the row, aligned as its paragraph says, a
    /// justified row's words spread to the width but for the last row
    fn draw_row(&mut self, fonts: &[Font], mut page: Option<&mut PageRef>, last_row_of_paragraph: bool) {
        self.join_reserved = false;
        self.leading_space = false;
        let end_space = self.row_end_space;
        self.row_end_space = false;
        if !self.row_open {
            return;
        }
        self.place_row(fonts);
        if self.row.is_empty() {
            return;
        }
        let paragraph = &self.paragraphs[self.row[0].paragraph];
        let alignment = if paragraph.explicit_alignment { paragraph.alignment } else { ParagraphAlignment::Left };
        // The width of the row, its spaces at the end left out: measured
        // only for a row aligned right or centered, which it moves
        let row_width = || {
            let last = self.row.last().unwrap();
            let trimmed = last.text.len() - last.text.iter().rev().take_while(|&&c| c == 0x20).count();
            f(f(last.x + Measure::of(self.line(last.line)).width(fonts, &last.text[..trimmed])) - self.x)
        };
        if alignment == ParagraphAlignment::Justify && !last_row_of_paragraph {
            let begins = self.row.iter().find(|p| p.text.iter().any(|&c| c != 0x20)).map(|p| p.paragraph);
            self.draw_justified_row(fonts, page, end_space);
            self.begun_paragraph = begins.or(self.begun_paragraph);
        } else {
            let begins = self.row[0].paragraph;
            let mut shift = 0.0;
            let row_width = if matches!(alignment, ParagraphAlignment::Right | ParagraphAlignment::Center) {
                row_width()
            } else {
                0.0
            };
            if alignment == ParagraphAlignment::Right {
                shift = f(self.w - row_width);
            } else if alignment == ParagraphAlignment::Center {
                shift = f(f(self.w - row_width) / 2.0);
            }
            if shift < 0.0 {
                shift = 0.0;
            }
            let last_with_text = self.last_with_text();
            let row = std::mem::take(&mut self.row);
            for (i, part) in row.iter().enumerate() {
                let ends_with_space = part.text.last() == Some(&0x20);
                let source = self.line(part.line);
                let m = Measure::of(source);
                let mut line;
                let spaced;
                let runes: &[u32] = if end_space && Some(i) == last_with_text && !ends_with_space {
                    spaced = with_space(&part.text);
                    line = source.copy_with_text(&str_of(&spaced));
                    line.is_last_token = true;
                    &spaced
                } else {
                    line = source.copy_with_text(&str_of(&part.text));
                    if last_row_of_paragraph && Some(i) == last_with_text && ends_with_space {
                        line.is_last_token = true;
                    }
                    &part.text
                };
                line.set_location(f(part.x + shift), self.y_text);
                let restore =
                    self.begin_paragraph_element(page.as_deref_mut(), part.paragraph, f(part.x + shift), self.y_text);
                self.tell(page.is_some(), &line, Some(part.line));
                if let Some(p) = page.as_deref_mut() {
                    line.draw_runes(p, runes);
                }
                restore_parents(page.as_deref_mut(), restore);
                if part.starts_paragraph {
                    let p = &mut self.paragraphs[part.paragraph];
                    p.x_text = f(p.x_text + shift);
                }
                if part.ends_text_line {
                    let x2 = f(f(part.x + m.width(fonts, &part.text)) + shift);
                    self.paragraphs[part.paragraph].x2 = x2;
                }
            }
            self.begun_paragraph = Some(begins);
        }
        self.row.clear();
    }

    fn line_advance(&self, fonts: &[Font], line: &TextLine) -> f64 {
        let font = &fonts[line.font];
        f(f(font.get_body_height(line.font_size) + font.get_line_gap(line.font_size)) * self.line_spacing)
    }

    /// placeRow: the row on its line of the grid, once its text is known:
    /// lower than the line it opened on by whole lines when its larger text
    /// needs them, with the extra of the row before; the coordinates of the
    /// paragraphs that start or end a text line in it, and what the next row
    /// needs below this one
    fn place_row(&mut self, fonts: &[Font]) {
        // The extras of the row's text: of its first text line, then the
        // largest. With set_paragraph_gap they can be less than 0, and a row
        // of smaller text rises less
        let (mut above, mut below, mut ascent) = (0.0f64, 0.0f64, 0.0f64);
        let mut texts = 0;
        for part in &self.row {
            if !part.text.is_empty() {
                let line = self.line(part.line);
                let (a, b) = (self.extra_above(fonts, line), self.extra_below(fonts, line));
                if texts == 0 {
                    (above, below) = (a, b);
                }
                above = above.max(a);
                below = below.max(b);
                ascent = ascent.max(fonts[line.font].get_ascent(line.font_size));
                texts += 1;
            }
        }
        let (index, shift) = self.place_for(fonts, above);
        self.row_index = index;
        self.shift = shift;
        self.below_extra = below;
        self.y_text = f(self.baseline_at(fonts, index) + shift);
        if self.row_hangs {
            // The rows after the hanging one back on the grid: what it hangs
            // below its line counted as extra below it, which the next row
            // takes whole lines of the grid for
            self.below_extra = f(below + shift);
            self.shift = 0.0;
            let g = self.grid_ref();
            self.first_row_needs = f(fonts[g.font].get_ascent(g.font_size) + above.max(0.0));
        }
        let y_text = self.y_text;
        for k in 0..self.row.len() {
            let (pi, lr, has_text, starts, ends) = {
                let part = &self.row[k];
                (part.paragraph, part.line, !part.text.is_empty(), part.starts_paragraph, part.ends_text_line)
            };
            let line = self.line(lr);
            let font = &fonts[line.font];
            let (line_ascent, descent) = (font.get_ascent(line.font_size), font.get_descent(line.font_size));
            if has_text {
                self.row_bottom = self.row_bottom.max(f(y_text + descent));
            }
            let p = &mut self.paragraphs[pi];
            if starts {
                // The top of the paragraph is the top of its first row, of
                // the tallest text in it
                p.y_text = y_text;
                p.y1 = f(y_text - ascent.max(line_ascent));
            }
            if ends {
                p.y2 = f(y_text + descent);
            }
        }
    }

    /// beginParagraphElement: the element of the paragraph's structure, in
    /// the list and its item when it has a label, which its text lines are
    /// marked content of; returns the parents to put back
    fn begin_paragraph_element(
        &mut self,
        page: Option<&mut PageRef>,
        pi: usize,
        x: f64,
        y: f64,
    ) -> Option<(Option<ElemId>, Option<ElemId>)> {
        let page = page?;
        if self.element_paragraph != Some(pi) {
            self.element_paragraph = Some(pi);
            self.close_item(page);
            let continued = self.continued_paragraph == Some(pi);
            if self.paragraphs[pi].list_label.is_some() {
                let numbered = self.word_processor && is_numbered(&self.paragraphs[pi]);
                // One from 1 right after an item is another list's first
                let starts =
                    numbered && !continued && self.paragraphs[pi].list_label.as_ref().is_some_and(|l| l.text == "1.");
                if self.in_list && (self.list_numbered != numbered || starts) {
                    self.close_list(Some(page));
                }
                if !self.in_list {
                    let attributes = if numbered { "<</O /List /ListNumbering /Decimal>>" } else { "" };
                    page.begin_struct_element_with("L", attributes);
                    self.in_list = true;
                    self.list_numbered = numbered;
                }
                page.begin_struct_element("LI");
                let labeled = if self.word_processor { self.begun_paragraph == Some(pi) } else { continued };
                if !labeled {
                    let paragraph = &self.paragraphs[pi];
                    let mut label = paragraph.list_label.clone().unwrap();
                    label.structure_type = "Lbl".into();
                    // Of a narrow frame, no farther than its rows are in
                    let most = if self.word_processor { self.w } else { f64::INFINITY };
                    label.set_location(f(x - paragraph.list_label_indent.min(most)), y);
                    self.tell(true, &label, None);
                    label.draw_on(page);
                    self.paragraphs[pi].list_label = Some(label);
                }
                page.begin_struct_element("LBody");
                self.in_item = true;
            } else {
                self.close_list(Some(page));
            }
            let parent = page.page.struct_parent;
            let structure = self.paragraphs[pi].structure_type.clone();
            self.element = page.add_struct_element(parent, &structure, "", false);
            let paragraph = &self.paragraphs[pi];
            if self.element.is_some() && !paragraph.lines.is_empty() && !continued {
                let text = paragraph.text();
                let top = f(y - paragraph.lines[0].font_size);
                page.note_heading(&structure, &text, top);
            }
        }
        let element = self.element?;
        let parent = page.page.struct_parent;
        let mcid_parent = page.page.mcid_parent;
        page.page.struct_parent = Some(element);
        page.page.mcid_parent = Some(element);
        Some((parent, mcid_parent))
    }

    fn close_item(&mut self, page: &mut PageRef) {
        if self.in_item {
            page.end_struct_element(); // The LBody
            page.end_struct_element(); // The LI
            self.in_item = false;
        }
    }

    fn close_list(&mut self, page: Option<&mut PageRef>) {
        let Some(page) = page else {
            return;
        };
        self.close_item(page);
        if self.in_list {
            page.end_struct_element(); // The L
            self.in_list = false;
        }
    }

    /// drawJustifiedRow: the words of the row, the room left spread between them
    fn draw_justified_row(&mut self, fonts: &[Font], page: Option<&mut PageRef>, end_space: bool) {
        let mut spaces = 0;
        for (i, part) in self.row.iter().enumerate() {
            for (j, &c) in part.text.iter().enumerate() {
                if c == 0x20 && self.has_word_after(i, j + 1) {
                    spaces += 1;
                }
            }
        }
        let mut dx = 0.0;
        if spaces > 0 {
            let width = self.place_words(fonts, None, 0.0, end_space, false);
            dx = f(f(f(self.x + self.w) - width) / spaces as f64);
        }
        self.place_words(fonts, page, dx, end_space, true);
    }

    fn place_words(
        &mut self,
        fonts: &[Font],
        mut page: Option<&mut PageRef>,
        dx: f64,
        end_space: bool,
        draw: bool,
    ) -> f64 {
        let mut x_word = self.x;
        let mut word_end = self.x;
        for i in 0..self.row.len() {
            let text = std::mem::take(&mut self.row[i].text);
            let lr = self.row[i].line;
            let pi = self.row[i].paragraph;
            let m = Measure::of(self.line(lr));
            let mut start = 0;
            while start < text.len() {
                let end = text[start..].iter().position(|&c| c == 0x20).map_or(text.len(), |k| start + k);
                if end > start && !draw {
                    x_word = f(x_word + m.width(fonts, &text[start..end]));
                    word_end = x_word;
                } else if end > start {
                    let word = &text[start..end];
                    let mut space_after = end < text.len();
                    if !space_after {
                        space_after = match self.text_after(i) {
                            Some(next) => next.first() == Some(&0x20),
                            None => end_space,
                        };
                    }
                    let mut line = if space_after {
                        let mut l = self.line(lr).copy_with_text(&str_of(&with_space(word)));
                        l.is_last_token = true;
                        l
                    } else {
                        self.line(lr).copy_with_text(&str_of(word))
                    };
                    line.set_location(x_word, self.y_text);
                    let restore = self.begin_paragraph_element(page.as_deref_mut(), pi, x_word, self.y_text);
                    self.tell(page.is_some(), &line, Some(lr));
                    if let Some(p) = page.as_deref_mut() {
                        line.draw_on(p);
                    }
                    restore_parents(page.as_deref_mut(), restore);
                    x_word = f(x_word + m.width(fonts, word));
                    word_end = x_word;
                }
                if end < text.len() {
                    x_word = f(x_word + m.width(fonts, &[0x20]));
                    if self.has_word_after_in(&text, i, end + 1) {
                        x_word = f(x_word + dx);
                    }
                }
                start = end + 1;
            }
            self.row[i].text = text;
            if draw && self.row[i].ends_text_line {
                self.paragraphs[pi].x2 = x_word;
            }
        }
        word_end
    }

    fn last_with_text(&self) -> Option<usize> {
        self.row.iter().rposition(|p| !p.text.is_empty())
    }

    fn text_after(&self, part_index: usize) -> Option<&[u32]> {
        self.row[part_index + 1..].iter().find(|p| !p.text.is_empty()).map(|p| p.text.as_slice())
    }

    fn has_word_after(&self, part_index: usize, index: usize) -> bool {
        self.has_word_after_in(&self.row[part_index].text, part_index, index)
    }

    /// hasWordAfter, the text of the part given, as place_words holds it
    fn has_word_after_in(&self, text: &[u32], part_index: usize, index: usize) -> bool {
        if text.iter().skip(index).any(|&c| c != 0x20) {
            return true;
        }
        self.row[part_index + 1..].iter().any(|p| p.text.iter().any(|&c| c != 0x20))
    }

    /// tokenize: the words of the text line, at its white space, or at its
    /// runs of spaces kept, for code; CJK text in pieces each as wide as
    /// the frame, ended where a line may end
    fn tokenize(&self, fonts: &[Font], lr: LineRef) -> Tokens {
        let line = self.line(lr);
        let text = runes_of(&line.text);
        if !is_cjk(&text) {
            if line.keep_spaces && line.text.contains("  ") {
                return Tokens::of(split_keeping_spaces(&text));
            }
            if !text.contains(&IDEOGRAPHIC_SPACE) {
                return Tokens::words(text);
            }
            return Tokens::of(split_on_whitespace(&text));
        }
        // The spaces at the end are left out, as split_on_whitespace leaves
        // them out of other text: each token is drawn with a space after it,
        // and the spaces in the last one were drawn as well, two or more of
        // them on a row of their own (the fuzz of 11 December 2026)
        let text = trim_end(&text);
        let m = Measure::of(line);
        let mut list = Vec::new();
        let mut buf: Vec<u32> = Vec::new();
        let mut run = m.run(fonts, &[]);
        for &ch in text {
            buf.push(ch);
            let grown = m.join(fonts, run, &[ch]);
            if m.width_of(fonts, grown, &buf) <= self.w {
                run = grown;
                continue;
            }
            buf.pop();
            let full = std::mem::take(&mut buf);
            let end = cjk_line_end(&full, ch);
            // The spaces where the row breaks are left out, at the end of the
            // token and at the start of the next: each token is drawn with a
            // space after it, the next row started with the spaces after the
            // first, and a token of spaces only took a row of its own
            let token = trim_end(&full[..end]);
            if !token.is_empty() {
                list.push(token.to_vec());
            }
            let mut rest = full[end..].to_vec();
            rest.push(ch);
            let start = rest.iter().take_while(|&&c| is_ascii_whitespace(c)).count();
            buf = rest[start..].to_vec();
            run = m.run(fonts, &buf);
        }
        if !trim_end(&buf).is_empty() {
            list.push(buf);
        }
        Tokens::of(list)
    }
}

/// The text without the ASCII whitespace at its end
fn trim_end(text: &[u32]) -> &[u32] {
    let end = text.len() - text.iter().rev().take_while(|&&c| is_ascii_whitespace(c)).count();
    &text[..end]
}

fn restore_parents(page: Option<&mut PageRef>, saved: Option<(Option<ElemId>, Option<ElemId>)>) {
    if let (Some(page), Some((parent, mcid_parent))) = (page, saved) {
        page.page.struct_parent = parent;
        page.page.mcid_parent = mcid_parent;
    }
}

/// widthWithin: the width of the text, measured no further than the first
/// of its starts, of 64, 128, 256... characters, wider than the limit
fn width_within(fonts: &[Font], m: Measure, text: &[u32], limit: f64) -> f64 {
    let mut count = 64;
    loop {
        let end = count.min(text.len());
        let width = m.width(fonts, &text[..end]);
        if end == text.len() || width > limit {
            return width;
        }
        count *= 2;
    }
}

/// nextCharacterBreakIn: where the character at i ends, with its leading
/// vowels before it and the marks that stay with it after it
fn next_character_break_in(text: &[u32], from: usize) -> usize {
    let mut i = from;
    let mut ch = text[i];
    i += 1;
    while is_leading_vowel(ch) && i < text.len() {
        ch = text[i];
        i += 1;
    }
    while i < text.len() {
        ch = text[i];
        if !stays_with_previous(ch) {
            break;
        }
        i += 1;
    }
    i
}

/// splitKeepingSpaces: the tokens of code, each run of spaces but its last
/// kept with the token before it
fn split_keeping_spaces(text: &[u32]) -> Vec<Vec<u32>> {
    let mut list = Vec::new();
    let mut start = 0;
    for i in 0..text.len() {
        if text[i] == 0x20 && i > start && (i + 1 == text.len() || text[i + 1] != 0x20) {
            list.push(text[start..i].to_vec());
            start = i + 1;
        }
    }
    if start < text.len() {
        list.push(text[start..].to_vec());
    }
    list
}
