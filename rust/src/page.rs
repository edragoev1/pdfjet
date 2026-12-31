//! A page: its content stream, the operators always in the same order, so
//! the same drawing gives the same bytes. The y of a point is from the top
//! of the page.

use crate::characters::{is_control, is_ignorable, is_right_to_left};
use crate::fastfloat::{NOT_WRITABLE, append_precise, format_float32, is_writable, push_float32};
use crate::font::{Font, FontId, PLAIN_END, f, font_of, letter_of_isolated_form, letters_of};
use crate::ligature::LigatedGlyph;
use crate::otf::is_mark;
use crate::page_form::FormDrawing;
use crate::pdf::{AnnotId, Annotation, Core, ElemId, Heading, StructElement, hex_of};
use crate::strings::{fields, trim_space};
use crate::svg_blend::BlendMode;
use crate::svg_text_path::TextPiece;
use crate::table_lines::TableLines;

/// A point of a path; a control point of a curve has the operator of its curve
#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub control: Option<u8>,
}

pub fn point(x: f64, y: f64) -> Point {
    Point { x: f(x), y: f(y), control: None }
}

pub fn control_point_c(x: f64, y: f64) -> Point {
    Point { x: f(x), y: f(y), control: Some(b'c') }
}

pub const STROKE: &str = "S";
pub const CLOSE_AND_STROKE: &str = "s";
pub const FILL: &str = "f";
pub const FILL_AND_STROKE: &str = "b";
pub const BUTT: i64 = 0;
pub const ROUND_CAP: i64 = 1;
pub const MITER_JOIN: i64 = 0;
pub const ROUND_JOIN: i64 = 1;
pub const TRANSPARENT: i64 = -1;

pub type Rgb = [f64; 3];

pub fn color_to_rgb(c: i64) -> Rgb {
    [f(((c >> 16) & 0xff) as f64 / 255.0), f(((c >> 8) & 0xff) as f64 / 255.0), f((c & 0xff) as f64 / 255.0)]
}

/// A line of a text block as it is drawn
pub struct TextBlockLine {
    pub text: Vec<u32>,
    pub x_offset: f64,
    pub trailing_space: bool,
    /// A line of a right to left paragraph, in visual order: aligned to
    /// the right, its end at its left
    pub right_to_left: bool,
}

#[derive(Clone)]
struct SavedState {
    brush: Rgb,
    brush_written: bool,
    pen: Rgb,
    pen_written: bool,
    pen_width: f64,
    pen_width_written: bool,
    line_cap_style: i64,
    line_join_style: i64,
    stroke_dash_pattern: String,
    written_font: Option<FontId>,
    written_font_size: f64,
    written_font_precise: bool,
    height: f64,
}

const MAX_PDFA_STRING_GLYPHS: usize = 16383;

pub const PAGE_WRITTEN: &str =
    "The page was already written to the PDF: draw on a page before creating the next page or completing the PDF.";

pub struct Page {
    pub width: f64,
    pub height: f64,
    pub obj_number: i64,
    pub contents: Vec<i64>,
    pub structures: Vec<ElemId>,
    pub mcid_numbers: Vec<i64>,
    pub annots: Vec<AnnotId>,
    pub written: bool,
    figure: Option<ElemId>,
    pub buf: Vec<u8>,
    mcid: i64,
    marked_content_depth: i64,
    artifact_depth: i64,
    pub struct_parent: Option<ElemId>,
    struct_element_stack: Vec<Option<ElemId>>,
    pub mcid_parent: Option<ElemId>,
    pen_color: Rgb,
    pub(crate) pen_color_written: bool,
    brush_color: Rgb,
    pub(crate) brush_color_written: bool,
    pen_width: f64,
    pub(crate) pen_width_written: bool,
    pub line_cap_style: i64,
    pub line_join_style: i64,
    pub stroke_dash_pattern: String,
    pub table_lines: Option<TableLines>,
    pub pen_changes: i64,
    saved_states: Vec<SavedState>,
    pub(crate) written_font: Option<FontId>,
    written_font_size: f64,
    written_font_precise: bool,
    pub(crate) rendering_mode_set: bool,
    /// The form being drawn, or None
    pub(crate) form: Option<Box<FormDrawing>>,
    /// The text's turn, clockwise as Go's SetTextRotation takes it: the
    /// matrix [a b c d] of its Tm, None for none
    text_matrix: Option<[f64; 4]>,
    text_font_size: f64,
    kern_font: Option<FontId>,
    kern_previous: i64,
    /// The colors of the keywords of the text line or block being drawn
    /// (setHighlightColors), each word drawn in its own: None for none
    pub highlight: Option<HighlightColors>,
}

/// Keywords and their colors, 0xRRGGBB: a word is drawn in the color of
/// its keyword, matched as written, or in lower case
pub type HighlightColors = std::sync::Arc<std::collections::HashMap<String, i64>>;

impl Page {
    /// The page, its size checked; the PDF adds it (Pdf::new_page)
    pub fn new(width: f64, height: f64) -> Result<Page, String> {
        let (width, height) = (f(width), f(height));
        if !((3.0..=14400.0).contains(&width) && (3.0..=14400.0).contains(&height)) {
            return Err("A page must be from 3 to 14400 points wide and high.".into());
        }
        Ok(Page {
            width,
            height,
            obj_number: 0,
            contents: Vec::new(),
            structures: Vec::new(),
            mcid_numbers: Vec::new(),
            annots: Vec::new(),
            written: false,
            figure: None,
            buf: Vec::with_capacity(4096),
            mcid: 0,
            marked_content_depth: 0,
            artifact_depth: 0,
            struct_parent: None,
            struct_element_stack: Vec::new(),
            mcid_parent: None,
            pen_color: [0.0; 3],
            pen_color_written: false,
            brush_color: [0.0; 3],
            brush_color_written: false,
            pen_width: 1.0,
            pen_width_written: false,
            line_cap_style: BUTT,
            line_join_style: MITER_JOIN,
            stroke_dash_pattern: "[] 0".into(),
            table_lines: None,
            pen_changes: 0,
            saved_states: Vec::new(),
            written_font: None,
            written_font_size: 0.0,
            written_font_precise: false,
            rendering_mode_set: false,
            form: None,
            text_matrix: None,
            text_font_size: 0.0,
            kern_font: None,
            kern_previous: -1,
            highlight: None,
        })
    }

    pub fn content_length(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty_content(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn take_content(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buf)
    }

    /// Whether the content so far closes all it opens, the graphics states
    /// saved and the marked content begun: a content stream of its own that
    /// the rest can follow
    pub fn is_balanced(&self) -> bool {
        self.saved_states.is_empty() && self.marked_content_depth == 0
    }

    pub fn check_balanced(&self, core: &mut Core) {
        if !self.saved_states.is_empty() {
            core.fail("A page ends with a SaveGraphicsState that has no RestoreGraphicsState.");
        }
        if self.marked_content_depth != 0 {
            core.fail("A page ends with an AddBDC or AddArtifactBMC that has no AddEMC.");
        }
    }
}

/// A page and what it draws with: the document's core and its fonts
pub struct PageRef<'a> {
    pub id: usize,
    pub page: &'a mut Page,
    pub core: &'a mut Core,
    pub fonts: &'a [Font],
}

impl PageRef<'_> {
    #[inline]
    pub fn height(&self) -> f64 {
        self.page.height
    }

    #[inline]
    pub fn s(&mut self, text: &str) {
        self.b(text.as_bytes());
    }

    #[inline]
    fn b(&mut self, bytes: &[u8]) {
        if self.page.written {
            self.core.throw(PAGE_WRITTEN);
            return;
        }
        self.page.buf.extend_from_slice(bytes);
    }

    /// The text of a number of the content; one a PDF cannot hold fails it
    #[inline]
    pub fn num(&mut self, value: f64) -> String {
        if !is_writable(value) {
            self.core.fail(NOT_WRITABLE);
        }
        format_float32(value)
    }

    #[inline]
    pub fn float(&mut self, value: f64) {
        if !is_writable(value) {
            self.core.fail(NOT_WRITABLE);
        }
        if self.page.written {
            self.core.throw(PAGE_WRITTEN);
            return;
        }
        push_float32(&mut self.page.buf, value);
    }

    /// An integer of the content
    #[inline]
    fn uint(&mut self, v: u64) {
        if self.page.written {
            self.core.throw(PAGE_WRITTEN);
            return;
        }
        crate::fastfloat::push_u64(&mut self.page.buf, v);
    }

    /// Several numbers, each followed by a space
    fn nums(&mut self, values: &[f64]) {
        for &v in values {
            self.float(v);
            self.b(b" ");
        }
    }

    pub fn integer(&mut self, v: i64) {
        self.s(&v.to_string());
    }

    // Graphics state

    pub fn save_graphics_state(&mut self) {
        let p = &*self.page;
        let st = SavedState {
            brush: p.brush_color,
            brush_written: p.brush_color_written,
            pen: p.pen_color,
            pen_written: p.pen_color_written,
            pen_width: p.pen_width,
            pen_width_written: p.pen_width_written,
            line_cap_style: p.line_cap_style,
            line_join_style: p.line_join_style,
            stroke_dash_pattern: p.stroke_dash_pattern.clone(),
            written_font: p.written_font,
            written_font_size: p.written_font_size,
            written_font_precise: p.written_font_precise,
            height: p.height,
        };
        self.page.saved_states.push(st);
        self.s("q\n");
    }

    pub fn restore_graphics_state(&mut self) {
        let Some(st) = self.page.saved_states.pop() else {
            self.core.fail("RestoreGraphicsState was called without a matching SaveGraphicsState.");
            return;
        };
        let p = &mut *self.page;
        p.pen_changes += 1;
        p.pen_color = st.pen;
        p.pen_color_written = st.pen_written;
        p.brush_color = st.brush;
        p.brush_color_written = st.brush_written;
        p.pen_width = st.pen_width;
        p.pen_width_written = st.pen_width_written;
        p.line_cap_style = st.line_cap_style;
        p.line_join_style = st.line_join_style;
        p.written_font = st.written_font;
        p.written_font_size = st.written_font_size;
        p.written_font_precise = st.written_font_precise;
        p.stroke_dash_pattern = st.stroke_dash_pattern;
        p.height = st.height;
        self.s("Q\n");
    }

    pub fn pen_color(&self) -> Rgb {
        self.page.pen_color
    }
    pub fn pen_width(&self) -> f64 {
        self.page.pen_width
    }
    pub fn brush_color(&self) -> Rgb {
        self.page.brush_color
    }

    pub fn set_pen_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.set_pen_color_rgb(color_to_rgb(c));
        }
    }

    pub fn set_pen_color_rgb(&mut self, rgb: Rgb) {
        self.page.pen_changes += 1;
        if rgb.iter().any(|&v| !(0.0..=1.0).contains(&v)) {
            return;
        }
        if self.page.pen_color_written && self.page.pen_color == rgb {
            return;
        }
        self.page.pen_color = rgb;
        self.page.pen_color_written = true;
        self.rgb(rgb, "RG\n");
    }

    fn rgb(&mut self, rgb: Rgb, op: &str) {
        self.float(rgb[0]);
        self.s(" ");
        self.float(rgb[1]);
        self.s(" ");
        self.float(rgb[2]);
        self.s(" ");
        self.s(op);
    }

    pub fn set_brush_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.set_brush_color_rgb(color_to_rgb(c));
        }
    }

    pub fn set_brush_color_rgb(&mut self, rgb: Rgb) {
        if rgb.iter().any(|&v| !(0.0..=1.0).contains(&v)) {
            return;
        }
        if self.page.brush_color_written && self.page.brush_color == rgb {
            return;
        }
        self.page.brush_color = rgb;
        self.page.brush_color_written = true;
        self.rgb(rgb, "rg\n");
    }

    pub fn set_pen_width(&mut self, input: f64) {
        self.page.pen_changes += 1;
        let width = f(input);
        if width < 0.0 {
            self.core.fail("The pen width cannot be negative.");
            return;
        }
        if self.page.pen_width_written && width == self.page.pen_width {
            return;
        }
        self.page.pen_width = width;
        self.page.pen_width_written = true;
        self.float(width);
        self.s(" w\n");
    }

    pub fn set_line_cap_style(&mut self, style: i64) {
        self.page.line_cap_style = style;
        self.s(&format!("{style} J\n"));
    }

    pub fn set_line_join_style(&mut self, style: i64) {
        self.page.line_join_style = style;
        self.s(&format!("{style} j\n"));
    }

    pub fn set_stroke_dash_pattern(&mut self, pattern: &str) {
        self.page.stroke_dash_pattern = pattern.to_string();
        self.s(pattern);
        self.s(" d\n");
    }

    // Paths

    #[inline]
    fn y(&self, y: f64) -> f64 {
        f(self.page.height - f(y))
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let y = self.y(y);
        self.float(x);
        self.s(" ");
        self.float(y);
        self.s(" m\n");
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        let y = self.y(y);
        self.float(x);
        self.s(" ");
        self.float(y);
        self.s(" l\n");
    }

    pub fn stroke_path(&mut self) {
        self.s("S\n");
    }
    pub fn close_path(&mut self) {
        self.s("s\n");
    }
    pub fn fill_path(&mut self) {
        self.s("f\n");
    }

    pub fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let (a, b, c) = (self.y(y1), self.y(y2), self.y(y3));
        self.nums(&[x1, a, x2, b, x3, c]);
        self.s("c\n");
    }

    /// A circle in the pen's color
    pub fn draw_circle(&mut self, x: f64, y: f64, r: f64) {
        self.draw_ellipse_with(x, y, r, r, "S");
    }

    /// A circle in the brush's color
    pub fn fill_circle(&mut self, x: f64, y: f64, r: f64) {
        self.draw_ellipse_with(x, y, r, r, "f");
    }

    /// An ellipse: four Bézier curves, then the path's operator
    fn draw_ellipse_with(&mut self, x: f64, y: f64, r1: f64, r2: f64, operator: &str) {
        // The best 4-spline magic number
        let m4 = 0.55228f32 as f64;
        let (a, b) = (f(m4 * r1), f(m4 * r2));
        self.move_to(x, f(y - r2));
        self.curve_to(f(x + a), f(y - r2), f(x + r1), f(y - b), f(x + r1), y);
        self.curve_to(f(x + r1), f(y + b), f(x + a), f(y + r2), x, f(y + r2));
        self.curve_to(f(x - a), f(y + r2), f(x - r1), f(y + b), f(x - r1), y);
        self.curve_to(f(x - r1), f(y - b), f(x - a), f(y - r2), x, f(y - r2));
        self.s(operator);
        self.s("\n");
    }

    pub fn clip_path(&mut self) {
        self.s("W\nn\n");
    }

    pub fn clip_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(f(x + w), y);
        self.line_to(f(x + w), f(y + h));
        self.line_to(x, f(y + h));
        self.clip_path();
    }

    pub fn set_default_stroke_dash_pattern(&mut self) {
        self.page.stroke_dash_pattern = "[] 0".into();
        self.s("[] 0 d\n");
    }

    pub fn set_alphas(&mut self, stroking_alpha: f64, non_stroking_alpha: f64) {
        self.set_state(stroking_alpha, non_stroking_alpha, "");
    }

    /// Mixes what is drawn next with what is under it in the blend mode, a name
    /// of the PDF, until the graphics state is restored
    pub(crate) fn set_blend_mode(&mut self, mode: BlendMode) {
        self.set_state(1.0, 1.0, mode);
    }

    /// The graphics state of the opacities and of the blend mode, "" for none
    fn set_state(&mut self, stroking_alpha: f64, non_stroking_alpha: f64, mode: BlendMode) {
        let stroking = if (0.0..=1.0).contains(&stroking_alpha) { f(stroking_alpha) } else { 1.0 };
        let non_stroking = if (0.0..=1.0).contains(&non_stroking_alpha) { f(non_stroking_alpha) } else { 1.0 };
        let mut state = format!("/CA {} /ca {}", self.num(stroking), self.num(non_stroking));
        if !mode.is_empty() {
            state += &format!(" /BM /{mode}");
        }
        let value = self.page.form.as_ref().map(|_| format!("<< {state} >>"));
        let n = self.core.state_number(state);
        if let Some(value) = value {
            self.keep_resource("/ExtGState", format!("/GS{n}"), || value);
        }
        self.s(&format!("/GS{n} gs\n"));
    }

    pub fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        self.move_to(x1, y1);
        self.line_to(x2, y2);
        self.stroke_path();
    }

    pub fn draw_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(f(x + w), y);
        self.line_to(f(x + w), f(y + h));
        self.line_to(x, f(y + h));
        self.close_path();
    }

    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.fill_rect_between(f(x), f(y), f(x + w), f(y + h));
    }

    pub fn fill_rect_between(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let (left, right) = (x1, x2);
        let top = f(self.page.height - y1);
        let bottom = f(self.page.height - y2);
        if left.abs() < 100000.0 && right.abs() < 100000.0 && top.abs() < 100000.0 && bottom.abs() < 100000.0 {
            let x_left = to_hundredths(left);
            let y_bottom = to_hundredths(bottom);
            self.nums(&[
                f(x_left as f64 / 100.0),
                f(y_bottom as f64 / 100.0),
                f((to_hundredths(right) - x_left) as f64 / 100.0),
                f((to_hundredths(top) - y_bottom) as f64 / 100.0),
            ]);
            self.s("re\nf\n");
            return;
        }
        self.move_to(x1, y1);
        self.line_to(x2, y1);
        self.line_to(x2, y2);
        self.line_to(x1, y2);
        self.fill_path();
    }

    fn append_point(&mut self, p: Point) {
        let y = f(self.page.height - p.y);
        self.nums(&[p.x, y]);
    }

    pub fn draw_path(&mut self, path: &[Point], operator: &str) {
        if path.len() < 2 {
            return;
        }
        let problem = path_error(path);
        if !problem.is_empty() {
            self.core.fail(problem);
            return;
        }
        self.move_to(path[0].x, path[0].y);
        let mut control = None;
        for &p in &path[1..] {
            if let Some(c) = p.control {
                control = Some(c);
                self.append_point(p);
            } else if let Some(c) = control {
                self.append_point(p);
                self.b(&[c, b'\n']);
                control = None;
            } else {
                self.line_to(p.x, p.y);
            }
        }
        self.s(operator);
        self.s("\n");
    }

    pub fn fill_ellipse(&mut self, x: f64, y: f64, r1: f64, r2: f64) {
        self.draw_ellipse(f(x), f(y), f(r1), f(r2), FILL);
    }

    pub fn stroke_ellipse(&mut self, x: f64, y: f64, r1: f64, r2: f64) {
        self.draw_ellipse(f(x), f(y), f(r1), f(r2), STROKE);
    }

    fn draw_ellipse(&mut self, x: f64, y: f64, r1: f64, r2: f64, operator: &str) {
        let m4 = f(0.55228);
        let p = |s: &mut Self, px: f64, py: f64| s.append_point(point(px, py));
        self.move_to(x, f(y - r2));
        p(self, f(x + f(m4 * r1)), f(y - r2));
        p(self, f(x + r1), f(y - f(m4 * r2)));
        p(self, f(x + r1), y);
        self.s("c\n");
        p(self, f(x + r1), f(y + f(m4 * r2)));
        p(self, f(x + f(m4 * r1)), f(y + r2));
        p(self, x, f(y + r2));
        self.s("c\n");
        p(self, f(x - f(m4 * r1)), f(y + r2));
        p(self, f(x - r1), f(y + f(m4 * r2)));
        p(self, f(x - r1), y);
        self.s("c\n");
        p(self, f(x - r1), f(y - f(m4 * r2)));
        p(self, f(x - f(m4 * r1)), f(y - r2));
        p(self, x, f(y - r2));
        self.s("c\n");
        self.s(operator);
        self.s("\n");
    }

    // Text

    /// Turns the text drawn after it clockwise by a quarter turn, 90, 180
    /// or 270 degrees, as Go's SetTextRotation does (-90 turns it
    /// counterclockwise, up an axis); 0 for none. Turns by other angles are
    /// refused
    pub fn set_text_rotation(&mut self, degrees: f64) {
        // The text matrix turns counterclockwise, as PDF does
        let turn = (-degrees).rem_euclid(360.0);
        self.page.text_matrix = if turn == 0.0 {
            None
        } else if turn == 90.0 {
            Some([0.0, 1.0, -1.0, 0.0])
        } else if turn == 180.0 {
            Some([-1.0, 0.0, 0.0, -1.0])
        } else if turn == 270.0 {
            Some([0.0, -1.0, 1.0, 0.0])
        } else {
            self.core.throw("PDFjet turns text by 90, 180 or 270 degrees, not by other angles.");
            None
        };
    }

    // The text, its fonts and size, where and in what color: each run of
    // characters in the font that has them, the main one or the fallback
    #[allow(clippy::too_many_arguments)]
    pub fn draw_string_using_fallback_font(
        &mut self,
        font: FontId,
        fallback: FontId,
        size: f64,
        text: &[u32],
        x: f64,
        y: f64,
        brush: Rgb,
    ) {
        if fallback == font {
            self.draw_string(font, size, text, x, y, brush);
            return;
        }
        let (mut active, mut start, mut x) = (font, 0, x);
        for i in 0..text.len() {
            let cf = font_of(self.fonts, font, fallback, active, text, i);
            if cf != active {
                self.draw_string(active, size, &text[start..i], x, y, brush);
                x = f(x + self.fonts[active].string_width(size, &text[start..i]));
                start = i;
                active = cf;
            }
        }
        self.draw_string(active, size, &text[start..], x, y, brush);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_block(
        &mut self,
        font: FontId,
        fallback: FontId,
        size: f64,
        fallback_size: f64,
        lines: &[TextBlockLine],
        x: f64,
        y: f64,
        leading: f64,
        text_color: Rgb,
        language: &str,
        (underline, strikeout): (bool, bool),
    ) {
        if lines.is_empty() {
            return;
        }
        let has_fallback = fallback != font;
        if !language.is_empty() {
            self.core.check_language(language);
            self.s(&format!("/Span <</Lang <{}>>> BDC\n", to_utf16_hex(language)));
        }
        self.s("BT\n");
        self.set_brush_color_rgb(text_color);
        self.write_text_font(font, size, false);
        let mut y_text = y;
        let ascent = self.fonts[font].get_ascent(size);
        for line in lines {
            let ty = f(self.page.height - f(y_text + ascent));
            self.s("1 0 0 1 ");
            self.nums(&[f(x + line.x_offset), ty]);
            self.s("Tm\n");
            if has_fallback {
                self.draw_text_block_line(font, fallback, size, fallback_size, &line.text, text_color);
            } else if let Some(colors) = self.page.highlight.clone() {
                self.draw_colored_string(font, &line.text, text_color, &colors);
            } else {
                self.s("<");
                self.draw_unicode_string(font, &line.text);
                self.s("> Tj\n");
            }
            if line.trailing_space {
                self.s("<");
                self.draw_unicode_string(font, &[0x20]);
                self.s("> Tj\n");
            }
            y_text = f(y_text + leading);
        }
        self.s("ET\n");
        if !language.is_empty() {
            self.s("EMC\n");
        }
        if underline || strikeout {
            self.decorate_text_block(
                font, fallback, size, fallback_size, lines, x, y, leading, text_color, underline, strikeout,
            );
        }
    }

    /// The lines of a text block underlined or struck out, in the color of
    /// the text and as thick as the font says, as Go's drawTextBlock
    #[allow(clippy::too_many_arguments)]
    fn decorate_text_block(
        &mut self,
        font: FontId,
        fallback: FontId,
        size: f64,
        fallback_size: f64,
        lines: &[TextBlockLine],
        x: f64,
        y: f64,
        leading: f64,
        text_color: Rgb,
        underline: bool,
        strikeout: bool,
    ) {
        let fonts = self.fonts;
        let the_font = &fonts[font];
        let body = the_font.get_body_height(size);
        let mut y_line = f(y + body);
        let mut y_strike = f(f(y + the_font.get_ascent(size)) - f(body / 4.0));
        self.set_pen_width(the_font.get_underline_thickness(size));
        self.set_pen_color_rgb(text_color);
        for line in lines {
            let width = if fallback != font {
                crate::font::string_width_fb(fonts, font, fallback, size, fallback_size, &line.text)
            } else {
                the_font.string_width(size, &line.text)
            };
            let x1 = f(x + line.x_offset);
            let x2 = f(x1 + width);
            if underline {
                self.move_to(x1, y_line);
                self.line_to(x2, y_line);
                self.stroke_path();
            }
            if strikeout {
                self.move_to(x1, y_strike);
                self.line_to(x2, y_strike);
                self.stroke_path();
            }
            y_line = f(y_line + leading);
            y_strike = f(y_strike + leading);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_block_line(
        &mut self,
        font: FontId,
        fallback: FontId,
        size: f64,
        fallback_size: f64,
        text: &[u32],
        text_color: Rgb,
    ) {
        let (mut active, mut start) = (font, 0);
        for i in 0..text.len() {
            let cf = font_of(self.fonts, font, fallback, active, text, i);
            if cf != active {
                self.draw_text_block_run(active, &text[start..i], text_color);
                start = i;
                active = cf;
                self.write_text_font(active, if active == font { size } else { fallback_size }, false);
            }
        }
        self.draw_text_block_run(active, &text[start..], text_color);
        if active != font {
            self.write_text_font(font, size, false);
        }
    }

    fn draw_text_block_run(&mut self, font: FontId, text: &[u32], text_color: Rgb) {
        if text.is_empty() {
            return;
        }
        if let Some(colors) = self.page.highlight.clone() {
            self.draw_colored_string(font, text, text_color, &colors);
            return;
        }
        self.s("<");
        self.draw_unicode_string(font, text);
        self.s("> Tj\n");
    }

    pub fn draw_text_line(&mut self, font: FontId, text: &[u32], x: f64, y: f64) {
        self.s("BT\n");
        let ty = f(self.page.height - y);
        self.nums(&[x, ty]);
        self.s("Td\n");
        let size = self.fonts[font].size;
        self.write_text_font(font, size, false);
        self.s("<");
        self.draw_unicode_string(font, text);
        self.s("> Tj\nET\n");
    }

    pub(crate) fn draw_string(&mut self, font: FontId, size: f64, text: &[u32], x: f64, y: f64, brush: Rgb) {
        if text.is_empty() {
            return;
        }
        self.s("BT\n");
        self.write_text_font(font, size, false);
        if self.page.rendering_mode_set {
            self.s("0 Tr\n");
        }
        let ty = f(self.page.height - y);
        match self.page.text_matrix {
            // BT sets the line matrix to the identity, so Td puts the text
            // where Tm would, in fewer bytes
            None => {
                self.nums(&[x, ty]);
                self.s("Td\n");
            }
            Some([a, b, c, d]) => {
                self.nums(&[a, b, c, d, x, ty]);
                self.s("Tm\n");
            }
        }
        if let Some(colors) = self.page.highlight.clone() {
            self.draw_colored_string(font, text, brush, &colors);
        } else {
            self.set_brush_color_rgb(brush);
            self.s("<");
            self.draw_unicode_string(font, text);
            self.s("> Tj\n");
        }
        self.s("ET\n");
    }

    /// The text drawn word by word, each word in its keyword's color or in
    /// the brush's, kerned across the words as one string (Go's
    /// drawColoredString): a word is letters and digits, a mark kept with
    /// the character before it
    fn draw_colored_string(&mut self, font: FontId, text: &[u32], brush: Rgb, colors: &HighlightColors) {
        let kerned = self.fonts[font].kerns();
        if kerned {
            self.page.kern_previous = -1;
            self.page.kern_font = Some(font);
        }
        let (mut word, mut other): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
        let mut in_word = false;
        for &c in text {
            if !is_any_mark(c) {
                in_word = is_letter_or_digit(c);
            }
            if in_word {
                self.draw_word(font, &mut other, brush, colors);
                word.push(c);
            } else {
                self.draw_word(font, &mut word, brush, colors);
                other.push(c);
            }
        }
        self.draw_word(font, &mut word, brush, colors);
        self.draw_word(font, &mut other, brush, colors);
        if kerned {
            self.page.kern_font = None;
        }
    }

    fn draw_word(&mut self, font: FontId, buf: &mut Vec<u32>, brush: Rgb, colors: &HighlightColors) {
        if buf.is_empty() {
            return;
        }
        let word: String = buf.iter().filter_map(|&c| char::from_u32(c)).collect();
        match colors.get(&word).or_else(|| colors.get(&word.to_lowercase())) {
            Some(&color) => self.set_brush_color(color),
            None => self.set_brush_color_rgb(brush),
        }
        self.s("<");
        self.draw_glyphs(font, buf);
        self.s("> Tj\n");
        buf.clear();
    }

    fn write_text_font(&mut self, font: FontId, size: f64, precise: bool) {
        self.page.text_font_size = size;
        let p = &*self.page;
        if p.written_font == Some(font) && p.written_font_size == size && p.written_font_precise == precise {
            return;
        }
        self.page.written_font = Some(font);
        self.page.written_font_size = size;
        self.page.written_font_precise = precise;
        let obj = self.fonts[font].obj_number;
        if self.page.form.is_some() {
            self.keep_resource("/Font", format!("/F{obj}"), || format!("{obj} 0 R"));
        }
        self.s("/F");
        self.uint(obj as u64);
        self.s(" ");
        if precise {
            let p = self.precise(size);
            self.s(&p);
        } else {
            self.float(size);
        }
        self.s(" Tf\n");
    }

    /// A number to five decimals
    pub fn precise(&mut self, value: f64) -> String {
        if !is_writable(value) {
            self.core.fail(NOT_WRITABLE);
            return "0".into();
        }
        let mut out = String::new();
        append_precise(&mut out, value);
        out
    }

    pub fn draw_svg_text(&mut self, font: FontId, size: f64, text: &[u32], tm: &[f64], mode: i64) {
        self.begin_svg_text(font, size, mode);
        self.show_svg_text(font, text, tm);
        self.s("ET\n");
    }

    /// draw_svg_text, of the letters of a text on a path, each by its matrix
    pub(crate) fn draw_svg_pieces(&mut self, font: FontId, size: f64, pieces: &[TextPiece], mode: i64) {
        self.begin_svg_text(font, size, mode);
        for piece in pieces {
            self.show_svg_text(font, &piece.text, &piece.matrix);
        }
        self.s("ET\n");
    }

    fn begin_svg_text(&mut self, font: FontId, size: f64, mode: i64) {
        self.s("BT\n");
        self.write_text_font(font, size, true);
        if mode != 0 || self.page.rendering_mode_set {
            self.page.rendering_mode_set = true;
            self.s(&format!("{mode} Tr\n"));
        }
    }

    fn show_svg_text(&mut self, font: FontId, text: &[u32], tm: &[f64]) {
        for (i, &v) in tm.iter().enumerate() {
            let t = if i < 4 { self.precise(v) } else { self.num(v) };
            self.s(&t);
            self.s(" ");
        }
        self.s("Tm\n<");
        self.draw_unicode_string(font, text);
        self.s("> Tj\n");
    }

    pub fn begin_svg_clip_text(&mut self) {
        self.s("BT\n");
        self.page.rendering_mode_set = true;
        self.s("7 Tr\n");
    }

    pub fn add_svg_clip_text(&mut self, font: FontId, size: f64, text: &[u32], tm: &[f64]) {
        self.write_text_font(font, size, true);
        self.show_svg_text(font, text, tm);
    }

    /// add_svg_clip_text, of the letters of a text on a path
    pub(crate) fn add_svg_clip_pieces(&mut self, font: FontId, size: f64, pieces: &[TextPiece]) {
        self.write_text_font(font, size, true);
        for piece in pieces {
            self.show_svg_text(font, &piece.text, &piece.matrix);
        }
    }

    pub fn end_text(&mut self) {
        self.s("ET\n");
    }

    fn draw_unicode_string(&mut self, font: FontId, text: &[u32]) {
        let kerned = self.fonts[font].kerns();
        if kerned {
            self.page.kern_previous = -1;
            self.page.kern_font = Some(font);
        }
        self.draw_glyphs(font, text);
        if kerned {
            self.page.kern_font = None;
        }
    }

    fn draw_glyphs(&mut self, fid: FontId, text: &[u32]) {
        let fonts = self.fonts;
        let font = &fonts[fid];
        if text.len() > MAX_PDFA_STRING_GLYPHS {
            self.core.fail("A text of more than 16383 characters is a string longer than PDF/A allows, 32767 bytes: draw it as several lines.");
        }
        if let Some(glyphs) = font.ligated_runes(text) {
            self.append_ligated_glyphs(fid, text, &glyphs);
            return;
        }
        if !needs_shaping(font, text) && self.append_plain_glyphs(fid, text) {
            return;
        }
        let mut code_points: Vec<u32> = Vec::with_capacity(text.len());
        let mut gids: Vec<i64> = Vec::with_capacity(text.len());
        let mut joiners: Option<Vec<u32>> = None;
        let mut mirrored_at: Option<Vec<bool>> = None;
        let mut run_edge: Option<Vec<bool>> = None;
        let (mut after_rlm, mut has_marks, mut has_notdef) = (false, false, false);
        for &c in text {
            if c == 0x200f {
                after_rlm = true;
                continue;
            }
            if c == 0x200e {
                run_edge.get_or_insert_with(|| vec![false; text.len() + 1])[code_points.len()] = true;
                continue;
            }
            if (c == 0x200c || c == 0x200d) && font.gid(c) == 0 {
                if !code_points.is_empty() {
                    joiners.get_or_insert_with(|| vec![0; text.len()])[code_points.len() - 1] = c;
                }
                continue;
            }
            let (gid, drawn) = font.drawn_glyph(c);
            if !drawn {
                continue;
            }
            if after_rlm && mirrored(c).is_some() {
                mirrored_at.get_or_insert_with(|| vec![false; text.len()])[code_points.len()] = true;
            }
            after_rlm = false;
            code_points.push(c);
            gids.push(gid);
            font.record_char(c, gid);
            has_marks = has_marks || is_mark(c);
            has_notdef = has_notdef || is_missing(font, c);
        }
        let mut offsets: Option<Vec<i64>> = None;
        if has_marks && font.gpos.is_some() {
            offsets = Some(mark_offsets(font, &code_points, &gids));
        } else if mirrored_at.is_none() && joiners.is_none() && run_edge.is_none() && !has_notdef {
            for &gid in &gids {
                self.append_glyph(fid, gid);
            }
            return;
        }
        let n = gids.len();
        let edge = |re: &Option<Vec<bool>>, i: usize| re.as_ref().is_some_and(|r| r[i]);
        let mut i = 0;
        while i < n {
            if edge(&run_edge, i) {
                let mut j = i + 1;
                while j < n && !edge(&run_edge, j) {
                    j += 1;
                }
                self.append_run(fid, &code_points, &gids, offsets.as_deref(), joiners.as_deref(), i, j);
                run_edge.as_mut().unwrap()[j] = false;
                i = j;
                continue;
            }
            let mut end = i + 1;
            if code_points[i] != 0x20 {
                while end < n && code_points[end] != 0x20 && !edge(&run_edge, end) {
                    end += 1;
                }
            }
            let mut k = i;
            while k < end {
                let mut j = k;
                while j < end && joiners.as_ref().is_none_or(|jn| jn[j] == 0) {
                    j += 1;
                }
                self.append_word(fid, &code_points, &gids, mirrored_at.as_deref(), offsets.as_deref(), k, j);
                if j < end {
                    let o = offsets.as_deref();
                    self.append_glyph_with_actual_text(
                        fid,
                        code_points[j],
                        gids[j],
                        joiners.as_ref().map_or(0, |jn| jn[j]),
                        mirrored_at.as_ref().is_some_and(|m| m[j]),
                        o.map_or(0, |o| o[2 * j]),
                        o.map_or(0, |o| o[2 * j + 1]),
                    );
                }
                k = j + 1;
            }
            i = end;
        }
    }

    /// The glyphs of text that needs no shaping, with its ligatures. A glyph
    /// copied as another text, a ligature's or a character's, is drawn in a
    /// span with its own text as its actual text
    fn append_ligated_glyphs(&mut self, fid: FontId, runes: &[u32], glyphs: &[LigatedGlyph]) {
        let font = &self.fonts[fid];
        for g in glyphs {
            let (another, text) = if g.end - g.start == 1 {
                let c = runes[g.start];
                let another = font.record_char_drawn_as_another(c, g.gid);
                (another, if another { text_of(c) } else { String::new() })
            } else {
                let text: String = runes[g.start..g.end].iter().map(|&c| char_string(c)).collect();
                (font.program.borrow_mut().use_ligature(g.gid, &text), text)
            };
            if !another {
                self.append_glyph(fid, g.gid);
                continue;
            }
            self.s(&format!("> Tj\n/Span <</ActualText <{}>>> BDC\n<", to_utf16_hex(&text)));
            self.append_glyph(fid, g.gid);
            self.s("> Tj\nEMC\n<");
        }
    }

    fn append_plain_glyphs(&mut self, fid: FontId, text: &[u32]) -> bool {
        let fonts = self.fonts;
        let font = &fonts[fid];
        let start = self.page.buf.len();
        let kern_previous = self.page.kern_previous;
        // Unkerned, the characters already found to be the first of their
        // glyphs are written as they come, with one borrow of the font's
        // glyphs for all of them, not one each: what append_glyph writes
        let fast = self.page.kern_font != Some(fid) && !self.page.written;
        let mut i = 0;
        while i < text.len() {
            if fast {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                let mut program = font.program.borrow_mut();
                let buf = &mut self.page.buf;
                while let Some(&c) = text.get(i) {
                    let k = c.wrapping_sub(0x20) as usize;
                    let plain = if c < PLAIN_END { font.plain_gid.get(k).copied().unwrap_or(0) } else { 0 };
                    if plain == 0 || program.plain_checked[k] != 1 {
                        break;
                    }
                    program.add(plain as i64);
                    let g = plain;
                    buf.extend_from_slice(&[
                        HEX[(g >> 12) as usize],
                        HEX[(g >> 8 & 15) as usize],
                        HEX[(g >> 4 & 15) as usize],
                        HEX[(g & 15) as usize],
                    ]);
                    i += 1;
                }
                if i == text.len() {
                    break;
                }
            }
            let c = text[i];
            i += 1;
            // Latin, Greek and Cyrillic from plain_gid, the glyph drawn_glyph
            // gives, once the character was found to be the first of its
            // glyph: a font may give two characters one glyph
            let plain = if (0x20..PLAIN_END).contains(&c) { font.plain_gid[(c - 0x20) as usize] } else { 0 };
            if plain != 0 {
                let i = (c - 0x20) as usize;
                if font.program.borrow().plain_checked[i] == 1 {
                    self.append_glyph(fid, plain as i64);
                    continue;
                }
                if font.record_char_drawn_as_another(c, plain as i64) {
                    self.page.buf.truncate(start);
                    self.page.kern_previous = kern_previous;
                    return false;
                }
                let mut program = font.program.borrow_mut();
                if c < 0x7f {
                    program.ascii_plain[i] = true;
                }
                program.plain_checked[i] = 1;
                drop(program);
                self.append_glyph(fid, plain as i64);
                continue;
            }
            let ascii = (0x20..0x7f).contains(&c) && font.ascii_gid[(c - 0x20) as usize] != 0;
            if ascii && font.program.borrow().ascii_plain[(c - 0x20) as usize] {
                self.append_glyph(fid, font.ascii_gid[(c - 0x20) as usize] as i64);
                continue;
            }
            let (gid, drawn) = font.drawn_glyph(c);
            if drawn {
                if font.record_char_drawn_as_another(c, gid) {
                    self.page.buf.truncate(start);
                    self.page.kern_previous = kern_previous;
                    return false;
                }
                if ascii {
                    font.program.borrow_mut().ascii_plain[(c - 0x20) as usize] = true;
                }
                self.append_glyph(fid, gid);
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn append_word(
        &mut self,
        fid: FontId,
        cps: &[u32],
        gids: &[i64],
        mirrored_at: Option<&[bool]>,
        offsets: Option<&[i64]>,
        i: usize,
        end: usize,
    ) {
        let font = &self.fonts[fid];
        let at_end = |k: usize| mirrored_at.is_some_and(|m| m[k]) || font.lacks(cps[k]);
        let (mut ws, mut we) = (i, end);
        while ws < we && at_end(ws) {
            ws += 1;
        }
        while we > ws && at_end(we - 1) {
            we -= 1;
        }
        if let Some(o) = offsets.filter(|o| is_moved(o, ws, we)) {
            self.append_glyphs(fid, cps, gids, mirrored_at, i, ws);
            self.append_word_with_moved_marks(fid, cps, gids, o, ws, we);
            self.append_glyphs(fid, cps, gids, mirrored_at, we, end);
        } else {
            self.append_glyphs(fid, cps, gids, mirrored_at, i, end);
        }
    }

    fn append_glyphs(
        &mut self,
        fid: FontId,
        cps: &[u32],
        gids: &[i64],
        mirrored_at: Option<&[bool]>,
        start: usize,
        end: usize,
    ) {
        for k in start..end {
            let mirror = mirrored_at.is_some_and(|m| m[k]);
            if mirror || is_missing(&self.fonts[fid], cps[k]) {
                self.append_glyph_with_actual_text(fid, cps[k], gids[k], 0, mirror, 0, 0);
            } else {
                self.append_glyph(fid, gids[k]);
            }
        }
    }

    fn append_word_with_moved_marks(
        &mut self,
        fid: FontId,
        cps: &[u32],
        gids: &[i64],
        offsets: &[i64],
        start: usize,
        end: usize,
    ) {
        let font = &self.fonts[fid];
        let leading_space = is_moved(offsets, start, start + 1);
        let mut text = String::from(if leading_space { " " } else { "" });
        for &c in &cps[start..end] {
            text += &text_of(c);
        }
        self.s(&format!("> Tj\n/Span <</ActualText <{}>>> BDC\n", to_utf16_hex(&text)));
        if leading_space {
            let space = font.gid(0x20);
            self.s("[");
            self.float(f(f(1000.0 * font.glyph_advance(space) as f64) / font.units_per_em));
            self.s(" <");
            self.append_glyph_unkerned(fid, space);
            self.s(">] TJ\n");
        }
        self.s("<");
        for k in start..end {
            if offsets[2 * k] == 0 && offsets[2 * k + 1] == 0 {
                self.append_glyph(fid, gids[k]);
            } else {
                self.append_moved_glyph(fid, gids[k], offsets[2 * k], offsets[2 * k + 1]);
            }
        }
        self.s("> Tj\nEMC\n<");
    }

    fn append_moved_glyph(&mut self, fid: FontId, gid: i64, dx: i64, dy: i64) {
        let font = &self.fonts[fid];
        if self.page.kern_font == Some(fid) {
            self.page.kern_previous = gid;
        }
        let size = if self.page.text_font_size != 0.0 { self.page.text_font_size } else { font.size };
        self.s("> Tj\n");
        self.float(f(0.0 + f(f(dy as f64 * size) / font.units_per_em)));
        self.s(" Ts\n");
        if dx == 0 {
            self.s("<");
            self.append_glyph_unkerned(fid, gid);
            self.s("> Tj\n");
        } else {
            let adjustment = f(f(1000.0 * dx as f64) / font.units_per_em);
            self.s("[");
            self.float(-adjustment);
            self.s(" <");
            self.append_glyph_unkerned(fid, gid);
            self.s("> ");
            self.float(adjustment);
            self.s("] TJ\n");
        }
        self.float(0.0);
        self.s(" Ts\n<");
    }

    #[allow(clippy::too_many_arguments)]
    fn append_glyph_with_actual_text(
        &mut self,
        fid: FontId,
        c: u32,
        gid: i64,
        joiner: u32,
        mirror: bool,
        dx: i64,
        dy: i64,
    ) {
        let font = &self.fonts[fid];
        let mut text = if mirror { char_string(mirrored(c).unwrap_or(c)) } else { text_of(c) };
        if joiner != 0 {
            text += &char_string(joiner);
        }
        self.s(&format!("> Tj\n/Span <</ActualText <{}>>> BDC\n<", to_utf16_hex(&text)));
        if dx != 0 || dy != 0 {
            self.append_moved_glyph(fid, gid, dx, dy);
        } else {
            self.append_glyph(fid, gid);
        }
        self.s("> Tj\n");
        if joiner != 0 {
            let space = font.gid(0x20);
            self.s("[<");
            self.append_glyph_unkerned(fid, space);
            self.s("> ");
            self.float(f(f(1000.0 * font.glyph_advance(space) as f64) / font.units_per_em));
            self.s("] TJ\n");
        }
        self.s("EMC\n<");
    }

    #[allow(clippy::too_many_arguments)]
    fn append_run(
        &mut self,
        fid: FontId,
        cps: &[u32],
        gids: &[i64],
        offsets: Option<&[i64]>,
        joiners: Option<&[u32]>,
        start: usize,
        end: usize,
    ) {
        let mut text = String::from("\u{200e}");
        for k in start..end {
            text += &text_of(cps[k]);
            if let Some(j) = joiners.filter(|j| j[k] != 0) {
                text += &char_string(j[k]);
            }
        }
        text.push('\u{200e}');
        self.s(&format!("> Tj\n/Span <</ActualText <{}>>> BDC\n<", to_utf16_hex(&text)));
        for k in start..end {
            match offsets {
                Some(o) if o[2 * k] != 0 || o[2 * k + 1] != 0 => {
                    self.append_moved_glyph(fid, gids[k], o[2 * k], o[2 * k + 1])
                }
                _ => self.append_glyph(fid, gids[k]),
            }
        }
        self.s("> Tj\nEMC\n<");
    }

    #[inline]
    fn append_glyph(&mut self, fid: FontId, gid: i64) {
        if self.page.kern_font == Some(fid) {
            let font = &self.fonts[fid];
            if self.page.kern_previous >= 0 {
                let kerning = font.glyph_kerning(self.page.kern_previous, gid);
                if kerning != 0 {
                    self.s("> Tj\n[");
                    self.float(f(-f(1000.0 * kerning as f64) / font.units_per_em));
                    self.s("] TJ\n<");
                }
            }
            self.page.kern_previous = gid;
        }
        self.append_glyph_unkerned(fid, gid);
    }

    #[inline]
    fn append_glyph_unkerned(&mut self, fid: FontId, gid: i64) {
        self.fonts[fid].record_glyph(gid);
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let g = gid as u16;
        self.b(&[
            HEX[(g >> 12) as usize],
            HEX[(g >> 8 & 15) as usize],
            HEX[(g >> 4 & 15) as usize],
            HEX[(g & 15) as usize],
        ]);
    }

    // Marked content and the structure

    pub fn add_artifact_bmc(&mut self) {
        self.page.marked_content_depth += 1;
        if self.page.artifact_depth == 0 {
            self.page.artifact_depth = self.page.marked_content_depth;
            self.s("/Artifact BMC\n");
        }
    }

    /// An artifact of the properties, such as "/Type /Pagination /Subtype
    /// /Footer": a running footer, which screen readers skip (Java's
    /// addArtifactBDC)
    pub fn add_artifact_bdc(&mut self, properties: &str) {
        self.page.marked_content_depth += 1;
        if self.page.artifact_depth == 0 {
            self.page.artifact_depth = self.page.marked_content_depth;
            self.s("/Artifact <<");
            self.s(properties);
            self.s(">> BDC\n");
        }
    }

    pub fn add_emc(&mut self) {
        if self.page.marked_content_depth == 0 {
            self.core.fail("AddEMC was called without a matching AddBDC or AddArtifactBMC.");
            return;
        }
        if self.page.artifact_depth == 0 || self.page.artifact_depth == self.page.marked_content_depth {
            self.page.artifact_depth = 0;
            self.page.figure = None;
            self.s("EMC\n");
        }
        self.page.marked_content_depth -= 1;
    }

    pub fn add_bdc(&mut self, structure: &str, language: &str, actual_text: &str, alt_description: &str) {
        self.add_bdc_with(structure, language, actual_text, alt_description, "");
    }

    pub fn add_bdc_with(
        &mut self,
        structure: &str,
        language: &str,
        actual_text: &str,
        alt_description: &str,
        attributes: &str,
    ) {
        if structure == "Artifact" {
            self.add_artifact_bmc();
            return;
        }
        self.page.marked_content_depth += 1;
        if structure == "Figure" {
            self.page.figure = None;
        }
        if self.page.artifact_depth != 0 {
            return;
        }
        if let Some(parent) = self.page.mcid_parent.filter(|_| structure != "Figure") {
            if !alt_description.is_empty() {
                self.core.throw("PDFjet does not describe the words of a paragraph yet.");
                return;
            }
            let mcid = self.page.mcid;
            if let Some(p) = self.core.elems.get_mut(parent) {
                p.mcids.push(mcid);
            }
            self.s("/");
            let structure = self.core.elems.structure(parent).to_string();
            self.s(&structure);
            self.s(" <</MCID ");
            self.uint(mcid as u64);
            self.page.mcid += 1;
            if !language.is_empty() {
                self.core.check_language(language);
                self.s(&format!(" /Lang <{}>", hex_of(language)));
            }
            self.s(">>\nBDC\n");
            return;
        }
        if structure == "Figure" && trim_space(alt_description).is_empty() {
            self.core
                .fail("A figure of a tagged document, PDF/UA or PDF/A of level A, needs an alternative description.");
        }
        let element = StructElement {
            structure: structure.into(),
            mcid: self.page.mcid,
            language: language.into(),
            actual_text: actual_text.into(),
            alt_description: alt_description.into(),
            attributes: attributes.into(),
            ..Default::default()
        };
        let parent = self.page.struct_parent;
        let id = self.add_structure(element, parent);
        let mcid = self.page.mcid;
        let structure = self.core.elems.structure(id).to_string();
        self.s("/");
        self.s(&structure);
        self.s(" <</MCID ");
        self.uint(mcid as u64);
        self.s(">>\nBDC\n");
        self.page.mcid += 1;
        if structure == "Figure" {
            self.page.artifact_depth = self.page.marked_content_depth;
            self.page.figure = Some(id);
        }
    }

    pub fn set_figure_bounding_box(&mut self, x_in: f64, y_in: f64, w: f64, h: f64) {
        let Some(fig) = self.page.figure else { return };
        let (x, y) = (f(x_in), f(y_in));
        let (xw, yh) = (f(x + f(w)), f(y + f(h)));
        let (x1, y1, x2, y2) = (x.min(xw), y.min(yh), x.max(xw), y.max(yh));
        let attributes = format!(
            "<</O /Layout /BBox [{} {} {} {}]>>",
            format_float32(x1),
            format_float32(f(self.page.height - y2)),
            format_float32(x2),
            format_float32(f(self.page.height - y1))
        );
        if let Some(f) = self.core.elems.get_mut(fig) {
            f.attributes = attributes;
        }
    }

    pub fn add_link_bdc(
        &mut self,
        structure: &str,
        language: &str,
        actual_text: &str,
        alt_description: &str,
    ) -> Option<ElemId> {
        if self.page.artifact_depth != 0 || structure == "Artifact" {
            self.add_bdc(structure, language, actual_text, alt_description);
            return None;
        }
        self.page.marked_content_depth += 1;
        let mut link = StructElement {
            structure: "Link".into(),
            mcid: self.page.mcid,
            language: language.into(),
            ..Default::default()
        };
        let id;
        if let Some(parent) = self.page.mcid_parent {
            link.alt_description = alt_description.into();
            id = self.add_structure(link, Some(parent));
            let n = self.core.elems.obj_number(id);
            if let Some(p) = self.core.elems.get_mut(parent) {
                p.mcids.push(-n);
            }
        } else if structure == "Link" {
            link.actual_text = actual_text.into();
            link.alt_description = alt_description.into();
            let p = self.page.struct_parent;
            id = self.add_structure(link, p);
        } else {
            let p = self.page.struct_parent;
            let element = self.add_struct_element(p, structure, "", false).expect("not in an artifact");
            let e = &mut self.core.elems[element];
            e.language = language.into();
            e.actual_text = actual_text.into();
            e.alt_description = alt_description.into();
            id = self.add_structure(link, Some(element));
        }
        let mcid = self.page.mcid;
        self.s(&format!("/Link <</MCID {mcid}>>\nBDC\n"));
        self.page.mcid += 1;
        Some(id)
    }

    pub fn add_annotation(&mut self, mut a: Annotation) {
        if self.page.written {
            self.core.throw(PAGE_WRITTEN);
            return;
        }
        if a.actual_text.is_empty() {
            a.actual_text = a.uri.clone();
        }
        if a.alt_description.is_empty() {
            a.alt_description = a.uri.clone();
        }
        a.y1 = f(self.page.height - a.y1);
        a.y2 = f(self.page.height - a.y2);
        let link = a.link_element;
        let element = StructElement {
            mcid: -1,
            structure: "Link".into(),
            language: a.language.clone(),
            actual_text: a.actual_text.clone(),
            alt_description: a.alt_description.clone(),
            ..Default::default()
        };
        let blank = trim_space(&a.alt_description).is_empty();
        let aid = self.core.annots.len();
        self.core.annots.push(a);
        self.page.annots.push(aid);
        if let Some(link) = link {
            if let Some(l) = self.core.elems.get_mut(link) {
                l.annotation = Some(aid);
            }
            return;
        }
        if blank {
            self.core.fail("An annotation of a tagged document, PDF/UA or PDF/A of level A, needs contents, a title or an alternative description.");
        }
        let p = self.page.struct_parent;
        let id = self.add_structure(element, p);
        self.core.elems[id].annotation = Some(aid);
    }

    pub fn add_struct_element(
        &mut self,
        parent: Option<ElemId>,
        structure: &str,
        attributes: &str,
        open: bool,
    ) -> Option<ElemId> {
        if self.page.artifact_depth != 0 {
            return None;
        }
        let e = StructElement {
            structure: structure.into(),
            mcid: -1,
            attributes: attributes.into(),
            open,
            ..Default::default()
        };
        Some(self.add_structure(e, parent))
    }

    pub fn begin_struct_element(&mut self, structure: &str) {
        self.begin_struct_element_with(structure, "");
    }

    /// begin_struct_element, the element with attributes, as a list's
    /// /ListNumbering
    pub(crate) fn begin_struct_element_with(&mut self, structure: &str, attributes: &str) {
        let p = self.page.struct_parent;
        let element = self.add_struct_element(p, structure, attributes, false);
        self.page.struct_element_stack.push(p);
        if element.is_some() {
            self.page.struct_parent = element;
        }
    }

    pub fn end_struct_element(&mut self) {
        match self.page.struct_element_stack.pop() {
            Some(p) => self.page.struct_parent = p,
            None => self.core.fail("EndStructElement was called without a matching BeginStructElement."),
        }
    }

    pub fn note_heading(&mut self, structure: &str, text: &str, top: f64) {
        let b = structure.as_bytes();
        let level =
            if b.len() == 2 && b[0] == b'H' && (b'1'..=b'6').contains(&b[1]) { (b[1] - b'0') as i64 } else { 0 };
        if level == 0 || self.page.artifact_depth != 0 {
            return;
        }
        let title = fields(text).join(" ");
        if title.is_empty() {
            return;
        }
        self.core.headings.push(Heading { level, title, page: self.id, top: f(top) });
    }

    fn add_structure(&mut self, mut e: StructElement, parent: Option<ElemId>) -> ElemId {
        if let [b'H', level @ b'1'..=b'6'] = e.structure.as_bytes() {
            let tagged = self.core.tag_heading(level - b'0');
            e.structure = format!("H{tagged}");
        }
        self.core.reserve_struct_tree_numbers();
        e.obj_number = self.core.reserve_obj_number();
        e.page_obj_number = self.page.obj_number;
        e.parent = parent;
        if let Some(p) = parent
            && let Some(parent) = self.core.elems.get_mut(p)
        {
            parent.kids.push(e.obj_number);
        }
        let id = self.core.elems.push(e);
        self.page.structures.push(id);
        id
    }
}

fn to_hundredths(input: f64) -> i64 {
    let value = f(input);
    let scaled = value.abs() * 100.0;
    let mut h = scaled.trunc() as i64;
    if scaled - h as f64 >= 0.5 {
        h += 1;
    }
    if value < 0.0 { -h } else { h }
}

pub(crate) fn needs_shaping(font: &Font, text: &[u32]) -> bool {
    for &c in text {
        if (0x20..PLAIN_END).contains(&c) && font.plain_gid[(c - 0x20) as usize] != 0 {
            continue;
        }
        if (0x20..0x7f).contains(&c) && font.ascii_gid[(c - 0x20) as usize] != 0 {
            continue;
        }
        if c >= 0x0300 {
            if (0x200c..=0x200f).contains(&c) {
                return true;
            }
            if font.has_gpos && is_mark(c) {
                return true;
            }
        }
        if c != 0xfeff && !is_ignorable(c) && font.lacks(c) {
            return true;
        }
    }
    false
}

pub(crate) fn path_error(path: &[Point]) -> &'static str {
    const CURVE: &str = "A curve of a path has two \"c\" control points, or one \"v\" or \"y\" control point, before the point it ends at.";
    let (mut run, mut operator) = (0, 0u8);
    for p in &path[1..] {
        if let Some(c) = p.control {
            if run > 0 && c != operator {
                return CURVE;
            }
            operator = c;
            run += 1;
        } else if run > 0 {
            if (operator == b'c') != (run == 2) || run > 2 {
                return CURVE;
            }
            run = 0;
        }
    }
    if run > 0 {
        return "A path cannot end on a control point: a curve needs a point to end at after its control points.";
    }
    ""
}

const MIRRORED: &[(u32, u32)] = &[
    (0x28, 0x29),
    (0x29, 0x28),
    (0x5b, 0x5d),
    (0x5d, 0x5b),
    (0x7b, 0x7d),
    (0x7d, 0x7b),
    (0x3c, 0x3e),
    (0x3e, 0x3c),
    (0xab, 0xbb),
    (0xbb, 0xab),
    (0x2039, 0x203a),
    (0x203a, 0x2039),
    (0x207d, 0x207e),
    (0x207e, 0x207d),
    (0x208d, 0x208e),
    (0x208e, 0x208d),
    (0x2308, 0x2309),
    (0x2309, 0x2308),
    (0x230a, 0x230b),
    (0x230b, 0x230a),
    (0x2329, 0x232a),
    (0x232a, 0x2329),
    (0xff08, 0xff09),
    (0xff09, 0xff08),
    (0xff1c, 0xff1e),
    (0xff1e, 0xff1c),
    (0xff3b, 0xff3d),
    (0xff3d, 0xff3b),
    (0xff5b, 0xff5d),
    (0xff5d, 0xff5b),
    (0xfe59, 0xfe5a),
    (0xfe5a, 0xfe59),
    (0xfe5b, 0xfe5c),
    (0xfe5c, 0xfe5b),
    (0xfe5d, 0xfe5e),
    (0xfe5e, 0xfe5d),
    (0xfe64, 0xfe65),
    (0xfe65, 0xfe64),
    (0x3008, 0x3009),
    (0x3009, 0x3008),
    (0x300a, 0x300b),
    (0x300b, 0x300a),
    (0x3010, 0x3011),
    (0x3011, 0x3010),
    (0x3014, 0x3015),
    (0x3015, 0x3014),
    (0x3016, 0x3017),
    (0x3017, 0x3016),
    (0x3018, 0x3019),
    (0x3019, 0x3018),
    (0x301a, 0x301b),
    (0x301b, 0x301a),
];

fn mirrored(c: u32) -> Option<u32> {
    MIRRORED.iter().find(|m| m.0 == c).map(|m| m.1)
}

pub(crate) fn mark_offsets(font: &Font, cps: &[u32], gids: &[i64]) -> Vec<i64> {
    let n = gids.len();
    let mut x = vec![0i64; n];
    for i in 1..n {
        x[i] = x[i - 1] + font.glyph_advance(gids[i - 1]);
    }
    let mut offsets = vec![0i64; 2 * n];
    let (mut before, mut after) = (-1i64, -1i64);
    for i in 0..n {
        if !is_mark(cps[i]) {
            before = i as i64;
            continue;
        }
        let mut base = before;
        if is_right_to_left(cps[i]) {
            if after <= i as i64 {
                after = i as i64 + 1;
                while (after as usize) < n && is_mark(cps[after as usize]) {
                    after += 1;
                }
            }
            base = after;
        }
        if base >= 0 && (base as usize) < n {
            let b = base as usize;
            if let Some(o) = mark_to_base_offset(font, cps[b], gids[b], gids[i]) {
                offsets[2 * i] = x[b] + o.0 - x[i];
                offsets[2 * i + 1] = o.1;
            }
        }
    }
    let mut order = vec![0usize; n];
    let mut start = 0;
    while start < n {
        if !is_mark(cps[start]) {
            start += 1;
            continue;
        }
        let rtl = is_right_to_left(cps[start]);
        let mut end = start + 1;
        while end < n && is_mark(cps[end]) && is_right_to_left(cps[end]) == rtl {
            end += 1;
        }
        let count = end - start;
        for (k, o) in order.iter_mut().enumerate().take(count) {
            *o = if rtl { end - 1 - k } else { start + k };
        }
        sort_marks(cps, &mut order, count);
        for k in 1..count {
            place_on_mark(font, gids, &x, &mut offsets, order[k], order[k - 1]);
        }
        start = end;
    }
    offsets
}

fn sort_marks(cps: &[u32], order: &mut [usize], count: usize) {
    let mut a = 0;
    while a < count {
        if mark_order(cps[order[a]]) == 0 {
            a += 1;
            continue;
        }
        let mut b = a + 1;
        while b < count && mark_order(cps[order[b]]) != 0 {
            b += 1;
        }
        order[a..b].sort_by_key(|&p| mark_order(cps[p]));
        a = b;
    }
}

fn mark_to_base_offset(font: &Font, base_cp: u32, base_gid: i64, mark_gid: i64) -> Option<(i64, i64)> {
    anchor_offset(font, base_gid, mark_gid).or_else(|| {
        let letter = letter_of_isolated_form(base_cp);
        if letter != 0 { anchor_offset(font, font.gid(letter), mark_gid) } else { None }
    })
}

fn anchor_offset(font: &Font, base_gid: i64, mark_gid: i64) -> Option<(i64, i64)> {
    let g = font.gpos.as_ref()?.read();
    for (i, marks) in g.mark_anchors.iter().enumerate() {
        let Some(mark) = marks.get(&(mark_gid as u32)) else { continue };
        let anchors = g.base_anchors[i].get(&(base_gid as u32));
        let c = 3 * mark[0] as usize;
        if let Some(a) = anchors
            && c + 2 < a.len()
            && a[c] == 1
        {
            return Some(((a[c + 1] - mark[1]) as i64, (a[c + 2] - mark[2]) as i64));
        }
    }
    None
}

fn place_on_mark(font: &Font, gids: &[i64], x: &[i64], offsets: &mut [i64], mark: usize, other: usize) {
    let g = font.gpos.as_ref().unwrap().read();
    if let Some(&(dx, dy)) = g.mark_to_mark.get(&((gids[other] * 65536 + gids[mark]) as u32)) {
        offsets[2 * mark] = offsets[2 * other] + x[other] + dx as i64 - x[mark];
        offsets[2 * mark + 1] = offsets[2 * other + 1] + dy as i64;
    }
}

const HEBREW_MARK_ORDER: [i64; 24] =
    [22, 15, 16, 17, 23, 18, 19, 20, 21, 14, 14, 24, 12, 25, 0, 13, 0, 10, 11, 0, 230, 220, 0, 21];
const ARABIC_MARK_ORDER: [i64; 8] = [28, 29, 30, 31, 32, 33, 27, 34];

fn mark_order(c: u32) -> i64 {
    match c {
        0x05b0..=0x05c7 => HEBREW_MARK_ORDER[(c - 0x05b0) as usize],
        0x064b..=0x0652 => ARABIC_MARK_ORDER[(c - 0x064b) as usize],
        0x0670 => 35,
        0x0e38 | 0x0e39 => 103,
        0x0e3a => 9,
        0x0e48..=0x0e4b => 107,
        0x0eb8 | 0x0eb9 => 118,
        0x0ec8..=0x0ecb => 122,
        _ => 0,
    }
}

fn is_moved(offsets: &[i64], start: usize, end: usize) -> bool {
    (start..end).any(|k| offsets[2 * k] != 0 || offsets[2 * k + 1] != 0)
}

fn is_missing(font: &Font, c: u32) -> bool {
    font.lacks(c) || font.drawn_as_another(c)
}

fn char_string(c: u32) -> String {
    char::from_u32(c).map(String::from).unwrap_or_else(|| "\u{fffd}".into())
}

fn text_of(c: u32) -> String {
    if is_control(c) {
        return " ".into();
    }
    match letters_of(c) {
        None => char_string(c),
        Some(l) => l.into_iter().map(char_string).collect(),
    }
}

/// The text in UTF-16, after its byte order mark, in hexadecimal capitals
pub fn to_utf16_hex(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut hex = String::with_capacity(4 + 4 * text.len());
    hex.push_str("FEFF");
    for u in text.encode_utf16() {
        for shift in [12, 8, 4, 0] {
            hex.push(HEX[(u >> shift & 15) as usize] as char);
        }
    }
    hex
}

/// A mark of any kind, Mn, Mc or Me, as Go's unicode.IsMark
fn is_any_mark(c: u32) -> bool {
    use unicode_general_category::{GeneralCategory as G, get_general_category};
    char::from_u32(c)
        .is_some_and(|ch| matches!(get_general_category(ch), G::NonspacingMark | G::SpacingMark | G::EnclosingMark))
}

/// A letter or a decimal digit, as Go's unicode.IsLetter and IsDigit
fn is_letter_or_digit(c: u32) -> bool {
    use unicode_general_category::{GeneralCategory as G, get_general_category};
    char::from_u32(c).is_some_and(|ch| {
        matches!(
            get_general_category(ch),
            G::UppercaseLetter
                | G::LowercaseLetter
                | G::TitlecaseLetter
                | G::ModifierLetter
                | G::OtherLetter
                | G::DecimalNumber
        )
    })
}
