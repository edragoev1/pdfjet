//! PDFjet's JSON (../JSON-API.md, ../json-schema/pdfjet.schema.json) drawn
//! on as many pages as it takes, always PDF/UA-1 and PDF/A-3a: one flow of
//! headings, paragraphs of runs, lists, tables over pages, images, QR codes,
//! bar, line and donut charts and rows of columns, broken into pages as Markdown's flow breaks them
//! (markdown.rs), the columns of a row read column by column, never
//! broken over pages; the header and footer of every page drawn as
//! artifacts, their {page} and {pages} filled in.
//!
//! Not yet (each refused with its words, never drawn wrong): the barcodes
//! other than QR, the markdown element, fonts given as bytes, a table cell
//! of runs that differ in bold or italic (drawn as one font: the runs' own
//! when they agree), lineHeight, a table's footer tagged TFoot (its rows are
//! the table's last rows).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::bar_chart::{BarChart, ChartFonts, Highlight};
use crate::barcode::{BAR_HEIGHT, Kind, digits_size, draw_linear, linear, linear_height};
use crate::bidi::{is_right_to_left_paragraph, reorder_visually_origins};
use crate::big_table::{BigTable, TablePages};
use crate::builtin_faces::{NORMAL_WIDTH, face_name};
use crate::chart_scale::{PlotFonts, subtitle_size};
use crate::donut_chart::{DonutChart, DonutFonts, Slice};
use crate::draw::FontLoader;
use crate::font::{Font, FontId, f, runes_of};
use crate::image::{Image, read_image_with};
use crate::line_breaking::next_character_break_at;
use crate::line_chart::{Line, LineChart};
use crate::markdown::{
    CODE_BACKGROUND, QUOTE_BAR_COLOR, TASK_BOX_COLOR, detached, draw_line_shape, fill_rect, rounded_box,
};
use crate::markdown_parser::{MAX_TABLE_COLUMNS, MarkdownBlock, MarkdownKind, MarkdownParser, MarkdownTask};
use crate::markup::markup_runs;
use crate::page::to_utf16_hex;
use crate::page::{Page, PageRef, ROUND_CAP, ROUND_JOIN};
use crate::paragraph::{Paragraph, ParagraphAlignment};
use crate::pdf::link_annotation;
use crate::pdf::{Compliance, ElemId, PageId, Pdf, PdfOptions, Pieces};
use crate::qrcode::{LEVEL_H, LEVEL_L, LEVEL_M, LEVEL_Q, draw_qr_code, qr_modules};
use crate::strings::single_spaced;
use crate::strings::{is_language_tag, quote};
use crate::svg::draw_svg_on;
use crate::svg_image::{SvgImage, decode_svg};
use crate::table::{Cell, CellAlignment, CellFace, FOOTER, Side, Table};
use crate::text_frame::TextFrame;
use crate::text_line::TextLine;

/// The size of a heading, of the body's, by its level (Markdown's)
const HEADING_SIZES: [f64; 6] = [2.0, 1.6, 1.3, 1.15, 1.0, 0.9];
const BODY_SIZE: f64 = 10.5;
const TEXT_COLOR: i64 = 0x1a1a1a;
const LINK_COLOR: i64 = 0x0b5cad;
const TABLE_HEADER_BACKGROUND: i64 = 0xeef0f3;
const TABLE_LINES: i64 = 0xc8ccd2;
const LETTER: (f64, f64) = (612.0, 792.0);

/// The look of text: what a style, an element and a run may set
#[derive(Clone)]
struct Look {
    family: String,
    size: f64,
    color: i64,
    bold: bool,
    /// The weight "weight" set, 100 to 900; None for bold's, 400 or 700.
    /// It stays the weight while bold is as it sets it: a face asked for
    /// bold, or not, of another is bold's (a table's header in a body of
    /// 350 is 700)
    weight: Option<f64>,
    /// The width "width" set, in percent of the normal, 50 to 200; None
    /// for the normal, 100
    width: Option<f64>,
    italic: bool,
    link: String,
    language: String,
    /// A line through the text, "strikethrough": true
    strike: bool,
}

/// A cell's text, its looks, and the look of each character (none when
/// it has one look)
type CellText = (Vec<u32>, Vec<Look>, Vec<u8>);

/// "#1a2b3c" as a color
fn color_of(v: &Value) -> Option<i64> {
    let s = v.as_str()?;
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    i64::from_str_radix(hex, 16).ok()
}

impl Look {
    /// The look with what the object sets of it: a style, an element or a
    /// run (font, size, color, bold, italic, link, language)
    fn with(&self, o: &Value) -> Result<Look, String> {
        let mut l = self.clone();
        if let Some(v) = o.get("font") {
            l.family = v.as_str().ok_or("a font is a name")?.to_string();
        }
        if let Some(v) = o.get("size") {
            l.size = v.as_f64().filter(|s| *s > 0.0 && *s <= 500.0).ok_or("a size is from 0 to 500 points")?;
        }
        if let Some(v) = o.get("color") {
            l.color = color_of(v).ok_or_else(|| format!("{v} is not a color: write it as \"#1a2b3c\""))?;
        }
        if let Some(v) = o.get("bold") {
            l.bold = v.as_bool().ok_or("bold is true or false")?;
            l.weight = None;
        }
        if let Some(v) = o.get("weight") {
            let w = v.as_f64().filter(|w| (100.0..=900.0).contains(w)).ok_or("a weight is from 100 to 900")?;
            (l.weight, l.bold) = (Some(w), w >= 600.0);
        }
        if let Some(v) = o.get("width") {
            let w = v.as_f64().filter(|w| (50.0..=200.0).contains(w)).ok_or("a width is from 50 to 200 percent")?;
            l.width = Some(w);
        }
        if let Some(v) = o.get("italic") {
            l.italic = v.as_bool().ok_or("italic is true or false")?;
        }
        if let Some(v) = o.get("link") {
            l.link = v.as_str().ok_or("a link is an address")?.to_string();
        }
        if let Some(v) = o.get("language") {
            l.language =
                v.as_str().filter(|l| is_language_tag(l)).ok_or("a language is a tag, such as \"fr\"")?.to_string();
        }
        if let Some(v) = o.get("strikethrough") {
            l.strike = v.as_bool().ok_or("strikethrough is true or false")?;
        }
        Ok(l)
    }

    /// The weight of its face: the one "weight" set, or bold's
    fn weight(&self) -> f64 {
        match self.weight {
            Some(w) if (w >= 600.0) == self.bold => w,
            _ if self.bold => 700.0,
            _ => 400.0,
        }
    }

    /// The width of its face, in percent of the normal
    fn width(&self) -> f64 {
        self.width.unwrap_or(NORMAL_WIDTH)
    }
}

/// The name of a built-in face, IBMPlexSans-Bold or
/// IBMPlexSans-wght350-wdth87.5 (builtin_faces); None for a family that
/// is not built in. Plex Serif's faces are of static files, regular and
/// bold: its weight is bold's
fn face_file(family: &str, look: &Look, italic: bool) -> Option<String> {
    let (file, weight, width) = match family {
        "Plex Sans" => ("IBMPlexSans", look.weight(), look.width()),
        "Cascadia Mono" => ("CascadiaMono", look.weight(), NORMAL_WIDTH),
        "Plex Serif" => ("IBMPlexSerif", if look.bold { 700.0 } else { 400.0 }, NORMAL_WIDTH),
        _ => return None,
    };
    Some(face_name(file, weight, width, italic))
}

/// The refusal of a built-in family whose faces the module does not carry,
/// such as Plex Serif in @pdfjet/core's, which PDFjet Pro's carries
fn not_built_in(family: &str) -> String {
    let file = match family {
        "Plex Sans" => "IBMPlexSans",
        "Plex Serif" => "IBMPlexSerif",
        _ => "CascadiaMono",
    };
    format!(
        "the font \"{family}\" is not built into this module: give it in the fonts of the options, {{ \"{family}\": {{ regular, bold, italic, boldItalic }} }}, from @pdfjet/core/fonts/{file}-*.otf"
    )
}

/// The key of a face of the user's font among the fonts given: "myfont",
/// "myfont/bold", "myfont/italic", "myfont/boldItalic"
pub fn user_face_key(id: &str, bold: bool, italic: bool) -> String {
    match (bold, italic) {
        (false, false) => id.to_string(),
        (true, false) => format!("{id}/bold"),
        (false, true) => format!("{id}/italic"),
        (true, true) => format!("{id}/boldItalic"),
    }
}

/// Where an element is, for an error: content[3].columns[1].content[0]
fn at(path: &str, key: &str, i: usize) -> String {
    format!("{path}.{key}[{i}]")
}

/// The pages of a document of the JSON as a BigTable draws on them: kept
/// here, each new one's structure under the container the table is in
struct FlowPages<'b> {
    pdf: &'b mut Pdf,
    pages: &'b mut Vec<Page>,
    parent: Option<ElemId>,
}

impl TablePages for FlowPages<'_> {
    fn fonts(&self) -> &[Font] {
        &self.pdf.fonts
    }
    fn page(&mut self, id: PageId) -> PageRef<'_> {
        detached(self.pdf, self.pages, id)
    }
    fn new_page(&mut self, width: f64, height: f64) -> Result<PageId, String> {
        // The page before done: its content written now, compressed, not
        // kept to the end of the document with every other (403 pages of a
        // 13,300-row table held 56 MB); its header and footer are drawn on
        // it later, in a stream of their own
        if let Some(done) = self.pages.last_mut() {
            self.pdf.write_content_of(done);
        }
        let mut page = Page::new(width, height)?;
        page.struct_parent = self.parent;
        self.pages.push(page);
        Ok(self.pages.len() - 1)
    }
    fn height(&self, id: PageId) -> f64 {
        self.pages[id].height
    }
}

struct Flow<'a> {
    loader: FontLoader<'a>,
    images: &'a HashMap<String, Vec<u8>>,
    user_fonts: &'a HashMap<String, Arc<[u8]>>,
    /// The faces added, by family, weight, width and slant
    faces: HashMap<(String, u64, u64, bool), FontId>,
    /// The faces added, by their bytes' address: one asked for again by
    /// another weight, such as 900 of a font whose heaviest is 700, is the
    /// one added
    faces_by_bytes: HashMap<usize, FontId>,
    styles: Map<String, Value>,
    body: Look,
    page_size: (f64, f64),
    margins: [f64; 4],
    pages: Vec<Page>,
    page: Option<usize>,
    y: f64,
    at_top: bool,
    /// Measuring: nothing drawn, no page made, only y moved
    dry: bool,
    containers: Vec<ElemId>,
    /// The document's language is one written right to left (Hebrew,
    /// Arabic, Persian, Urdu, Yiddish): its tables and rows of columns run
    /// from right to left
    rtl_document: bool,
    /// The space after the element drawn last, its style's spaceAfter,
    /// for the next element's space before
    after: Option<f64>,
    /// "header" or "footer" while a band is drawn, its paragraphs in its
    /// style
    band: Option<&'static str>,
    /// The PNG and JPEG images, each added to the PDF once, by id
    made: HashMap<String, Image>,
    /// The SVG images' own width and height, by id, read once: a table's or
    /// a header's measures, which draw nothing, read the SVG again for them
    svg_sizes: HashMap<String, (f64, f64)>,
    /// The SVG images with filters, which draw what is blurred once
    filtered_svgs: HashMap<String, SvgImage>,
    /// The page whose foot an extension draws in, its footer not drawn
    foot_page: Option<usize>,
    /// A block of Markdown's code being drawn: its lines one apart
    code_block: bool,
    /// A PNG read with little memory (PdfOptions' low_memory_images, the
    /// wasm's set_low_memory): its rows one at a time, never all its pixels
    low_memory: bool,
    /// The task items of a list of Markdown being drawn, by their paths:
    /// done or not, drawn as a box in place of the bullet
    tasks: HashMap<String, bool>,
    /// The sub-lists of a list of Markdown, by their paths: numbered or
    /// not, as each is written, where a sub-list of the JSON is as its list
    sub_lists: HashMap<String, bool>,
}

impl<'a> Flow<'a> {
    fn top(&self) -> f64 {
        self.margins[0]
    }
    fn bottom(&self) -> f64 {
        f(self.page_size.1 - self.margins[2])
    }
    fn left(&self) -> f64 {
        self.margins[3]
    }
    fn width(&self) -> f64 {
        f(f(self.page_size.0 - self.margins[3]) - self.margins[1])
    }

    fn face(&mut self, pdf: &mut Pdf, look: &Look) -> Result<FontId, String> {
        let key = (look.family.clone(), look.weight().to_bits(), look.width().to_bits(), look.italic);
        if let Some(id) = self.faces.get(&key) {
            return Ok(*id);
        }
        let family = &look.family;
        let user_key = user_face_key(family, look.bold, look.italic);
        let given = self.user_fonts.contains_key(&user_key) || self.user_fonts.contains_key(family.as_str());
        let bytes = match face_file(family, look, look.italic) {
            // A font given by the name of a built-in family is the one used
            Some(file) if !given => match (self.loader)(&file) {
                Ok(b) => b,
                // The module of @pdfjet/core carries Cascadia Mono upright
                // only, for Markdown's code: its italics are drawn upright
                Err(_) if family == "Cascadia Mono" && look.italic => {
                    let upright = face_file(family, look, false).unwrap_or_default();
                    (self.loader)(&upright).map_err(|_| not_built_in(family))?
                }
                Err(_) => return Err(not_built_in(family)),
            },
            _ => {
                if let Some(b) = self.user_fonts.get(&user_key) {
                    b.clone()
                } else if given {
                    let face = &user_key[family.len() + 1..];
                    return Err(format!("the font \"{family}\" was given without its {face} face"));
                } else {
                    return Err(format!(
                        "the font \"{family}\" is not one of \"Plex Sans\", \"Plex Serif\", \"Cascadia Mono\", and was not given"
                    ));
                }
            }
        };
        let address = bytes.as_ptr() as usize;
        if let Some(&id) = self.faces_by_bytes.get(&address) {
            self.faces.insert(key, id);
            return Ok(id);
        }
        let id = pdf.add_font(bytes).map_err(|e| format!("the font \"{}\": {e}", look.family))?;
        self.faces_by_bytes.insert(address, id);
        pdf.fonts[id].size = look.size;
        if look.family != "Cascadia Mono" && pdf.kerning {
            pdf.fonts[id].set_kern_pairs(true);
        }
        self.faces.insert(key, id);
        Ok(id)
    }

    /// The look of a style by its name, over the body's
    fn style(&self, name: &str, base: &Look) -> Result<Look, String> {
        match self.styles.get(name) {
            Some(s) => base.with(s).map_err(|e| format!("styles.{name}: {e}")),
            None => Ok(base.clone()),
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Page::new(self.page_size.0, self.page_size.1).expect("a page size of the schema's"));
        let index = self.pages.len() - 1;
        self.page = Some(index);
        self.y = self.top();
        self.at_top = true;
        self.pages[index].struct_parent = self.containers.last().copied();
    }

    fn p<'b>(pdf: &'b mut Pdf, pages: &'b mut [Page], page: Option<usize>) -> PageRef<'b> {
        detached(pdf, pages, page.expect("a page"))
    }

    /// A new page unless the height fits below y, or y is at the top
    fn ensure(&mut self, height: f64) {
        if !self.dry && !self.at_top && f(self.y + height) > self.bottom() {
            self.new_page();
        }
    }

    /// The space before an element: the spaceAfter of the element before,
    /// when its style sets one, else the element's own
    fn gap(&mut self, space: f64) {
        let space = self.after.take().unwrap_or(space);
        if !self.at_top {
            self.y = f(self.y + space);
        }
    }

    /// The space before a heading: the larger of its own and the spaceAfter
    /// of the element before, so that tight paragraphs never crowd it
    fn gap_heading(&mut self, space: f64) {
        let space = self.after.take().map_or(space, |a| a.max(space));
        if !self.at_top {
            self.y = f(self.y + space);
        }
    }

    /// A number of a style: lineHeight, spaceAfter
    fn style_number(&self, name: &str, key: &str, min: f64, max: f64) -> Result<Option<f64>, String> {
        match self.styles.get(name).and_then(|s| s.get(key)) {
            None => Ok(None),
            Some(v) => v
                .as_f64()
                .filter(|n| *n >= min && *n <= max)
                .map(Some)
                .ok_or_else(|| format!("styles.{name}.{key}: a number from {min} to {max}")),
        }
    }

    /// The lineHeight of a style; a list's, unless set, the body's
    fn line_height(&self, name: &str) -> Result<Option<f64>, String> {
        let own = self.style_number(name, "lineHeight", 0.8, 4.0)?;
        if own.is_none() && name == "list" {
            return self.style_number("body", "lineHeight", 0.8, 4.0);
        }
        Ok(own)
    }

    fn open_container(&mut self, pdf: &mut Pdf, structure: &str) {
        if self.dry {
            return;
        }
        let mut p = Self::p(pdf, &mut self.pages, self.page);
        let parent = p.page.struct_parent;
        if let Some(element) = p.add_struct_element(parent, structure, "", true) {
            self.containers.push(element);
            p.page.struct_parent = Some(element);
        }
    }

    fn close_container(&mut self) {
        if self.dry {
            return;
        }
        let index = self.page.expect("a page");
        if self.pages[index].struct_parent.is_some() && !self.containers.is_empty() {
            self.containers.pop();
            self.pages[index].struct_parent = self.containers.last().copied();
        }
    }

    /// A paragraph of the text, a string (\n a line break) or runs, in the
    /// look, tagged as the structure
    fn paragraph(&mut self, pdf: &mut Pdf, text: &Value, look: &Look, path: &str) -> Result<Paragraph, String> {
        let mut paragraph = Paragraph::new();
        // Each run's text and look, and whether it gives its own color,
        // which a link of it keeps
        let runs: Vec<(String, Look, bool)> = match text {
            Value::String(s) => vec![(s.clone(), look.clone(), false)],
            Value::Array(runs) => {
                let mut out = Vec::new();
                for (i, run) in runs.iter().enumerate() {
                    let t = run
                        .get("text")
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("{}: a run needs its text", at(path, "runs", i)))?;
                    out.push((
                        t.to_string(),
                        look.with(run).map_err(|e| format!("{}: {e}", at(path, "runs", i)))?,
                        run.get("color").is_some(),
                    ));
                }
                out
            }
            _ => return Err(format!("{path}: the text is a string or a list of runs")),
        };
        for (text, _, _) in &runs {
            refuse_unshaped(text, path)?;
        }
        for (text, l, own_color) in runs {
            let font = self.face(pdf, &l)?;
            let pieces: Vec<&str> = text.split('\n').collect();
            for (k, piece) in pieces.iter().enumerate() {
                if k > 0
                    && let Some(last) = paragraph.lines.last_mut()
                {
                    last.line_breaks += 1;
                }
                if piece.is_empty() {
                    continue;
                }
                let mut line = TextLine::new(font, l.size, piece);
                // Code's spaces as written, its indents among them
                line.keep_spaces = l.family == "Cascadia Mono";
                // A link in the links' color, underlined, so that it is not
                // told by its color alone
                line.set_text_color(if l.link.is_empty() || own_color { l.color } else { self.link_color() });
                line.underline = !l.link.is_empty();
                line.strikeout = l.strike;
                line.uri = l.link.clone();
                if l.language != self.body.language {
                    line.language = l.language.clone();
                }
                if paragraph.lines.is_empty() || k > 0 {
                    paragraph.add(line);
                } else {
                    paragraph.add_joined(line);
                }
            }
        }
        Ok(paragraph)
    }

    fn link_color(&self) -> i64 {
        self.styles.get("link").and_then(|s| s.get("color")).and_then(color_of).unwrap_or(LINK_COLOR)
    }

    /// The paragraph drawn at x, as wide as the width, from y: over pages
    /// when it may break, else on this page alone
    #[allow(clippy::too_many_arguments)]
    fn draw_paragraph(
        &mut self,
        pdf: &mut Pdf,
        paragraph: Paragraph,
        line_height: Option<f64>,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        if paragraph.lines.is_empty() {
            return Ok(());
        }
        if paragraph.is_right_to_left() {
            return self.draw_rtl_paragraph(pdf, paragraph, line_height, x, width, may_break, path);
        }
        // lineHeight a multiple of the size, as CSS's; the frame's spacing
        // a multiple of the font's body and line gap
        let spacing = line_height.map(|lh| {
            let line = &paragraph.lines[0];
            let font = &pdf.fonts[line.font];
            f(f(lh * line.font_size) / f(font.get_body_height(line.font_size) + font.get_line_gap(line.font_size)))
        });
        if may_break {
            // The first row as the frame places it, on the line of its grid
            // that has room for its larger text: measured only near the
            // bottom of the page, where it may not fit; higher up, more room
            // than its fonts can take is enough to know (a sixth of a report)
            let at_most = TextFrame::first_row_height_at_most(&pdf.fonts, std::slice::from_ref(&paragraph), spacing);
            let room = f(self.bottom() - self.y);
            // (ensure keeps nothing to a page in a measure, nor at its top)
            if (!self.dry && !self.at_top && room < at_most) || cfg!(debug_assertions) {
                let first = TextFrame::first_row_height(&pdf.fonts, vec![paragraph.clone()], width, spacing);
                debug_assert!(first <= at_most, "the first row {first} is more than its most, {at_most}");
                self.ensure(first);
            }
        }
        let mut frame = TextFrame::new(vec![paragraph]);
        if let Some(s) = spacing {
            frame.set_line_spacing(s);
        }
        frame.set_location(x, self.y);
        frame.set_width(width);
        // A header or footer is drawn in its margin: no room to keep to
        let room = if self.dry || self.band.is_some() { 1.0e6 } else { f(self.bottom() - self.y) };
        frame.set_height(room);
        if self.dry {
            // Measured, the frame rewinds for the drawing: where its text
            // ends is all there is to know
            frame.draw_on(&pdf.fonts, None);
            self.y = frame.get_text_bottom();
            self.at_top = false;
            return Ok(());
        } else {
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            let fonts = p.fonts;
            frame.draw_on(fonts, Some(&mut p));
        }
        while frame.has_more_text() {
            if !may_break {
                return Err(format!(
                    "{path}: its text is taller than the room left on the page, in a row of columns that does not break over pages"
                ));
            }
            self.new_page();
            frame.set_location(x, self.y);
            frame.set_height(f(self.bottom() - self.y));
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            let fonts = p.fonts;
            frame.draw_on(fonts, Some(&mut p));
        }
        self.y = frame.paragraphs[0].y2;
        self.at_top = false;
        Ok(())
    }

    /// A right to left paragraph, its first letter Hebrew or Arabic: its
    /// runs one text in logical order, wrapped at its spaces as a TextBlock
    /// wraps right to left text, each line reordered and shaped (bidi.rs)
    /// and measured so, a word too wide broken between its characters; each
    /// line aligned to the right unless its align is set. The pieces of a
    /// line of one run are drawn in the order they are read, each with its
    /// text in logical order as its ActualText, so that a screen reader and
    /// a copy have the text as written; a link's piece a Link with its
    /// annotation. A TextFrame draws no right to left text: this is the
    /// flow's own, on bidi.rs.
    #[allow(clippy::too_many_arguments)]
    fn draw_rtl_paragraph(
        &mut self,
        pdf: &mut Pdf,
        paragraph: Paragraph,
        line_height: Option<f64>,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        // The text in logical order, the run of each character; a hard line
        // break a line feed
        let lines = &paragraph.lines;
        let mut text: Vec<u32> = Vec::new();
        let mut run_of: Vec<usize> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if i > 0
                && !paragraph.joins_previous(i)
                && lines[i - 1].line_breaks == 0
                && !text.last().is_some_and(|&c| c == 0x20)
            {
                text.push(0x20);
                run_of.push(i - 1);
            }
            for c in line.text.chars() {
                text.push(c as u32);
                run_of.push(i);
            }
            for _ in 0..line.line_breaks {
                text.push(0x0a);
                run_of.push(i);
            }
        }
        let fonts_of = |r: usize| (lines[r].font, lines[r].font_size);
        // The width of the characters from a to b as drawn: reordered and
        // shaped, each piece of one run in its font
        let measure = |pdf: &Pdf, a: usize, b: usize| -> f64 {
            let (chars, origins) = reorder_visually_origins(&text[a..b]);
            let mut w = 0.0;
            let mut k = 0;
            while k < chars.len() {
                let r = run_of[a + origins[k]];
                let mut e = k + 1;
                while e < chars.len() && run_of[a + origins[e]] == r {
                    e += 1;
                }
                let (font, size) = fonts_of(r);
                w = f(w + pdf.fonts[font].string_width(size, &chars[k..e]));
                k = e;
            }
            w
        };
        // The lines, ranges of the text, and whether each was wrapped at a
        // space, which a copy keeps between the words
        let mut ranges: Vec<(usize, usize, bool)> = Vec::new();
        let mut start = 0;
        for end_hard in
            text.iter().enumerate().filter(|(_, c)| **c == 0x0a).map(|(i, _)| i).chain(std::iter::once(text.len()))
        {
            let (from, to) = (start, end_hard);
            start = end_hard + 1;
            let mut line_start: Option<usize> = None;
            let mut line_end = from;
            let mut i = from;
            loop {
                while i < to && text[i] == 0x20 {
                    i += 1;
                }
                if i >= to {
                    break;
                }
                let mut we = i;
                while we < to && text[we] != 0x20 {
                    we += 1;
                }
                let ls = line_start.unwrap_or(i);
                if measure(pdf, ls, we) <= width {
                    line_start = Some(ls);
                    line_end = we;
                    i = we;
                    continue;
                }
                if let Some(ls) = line_start {
                    ranges.push((ls, line_end, true));
                    line_start = None;
                    continue; // The word again, on a line of its own
                }
                // A word too wide for a line by itself, broken between its
                // characters, at least one to a line
                let mut ws = i;
                while ws < we {
                    let mut end = next_character_break_at(&text[..we], ws);
                    let mut next = end;
                    while next < we && measure(pdf, ws, next) <= width {
                        end = next;
                        next = next_character_break_at(&text[..we], end);
                    }
                    if next >= we && measure(pdf, ws, we) <= width {
                        end = we;
                    }
                    if end >= we {
                        line_start = Some(ws);
                        line_end = we;
                        break;
                    }
                    ranges.push((ws, end, false));
                    ws = end;
                }
                i = we;
            }
            ranges.push((line_start.unwrap_or(from), if line_start.is_some() { line_end } else { from }, false));
        }

        let alignment = if paragraph.explicit_alignment { paragraph.alignment } else { ParagraphAlignment::Right };
        let structure = paragraph.structure_type.clone();
        let spacing = line_height.unwrap_or(0.0);
        let mut element = None;
        for (n, &(a, b, wrapped)) in ranges.iter().enumerate() {
            // The line's height, of its tallest run: its body and line gap,
            // or its lineHeight times its size
            let runs: Vec<usize> = if a < b {
                (a..b).map(|i| run_of[i]).collect()
            } else {
                vec![run_of.get(a).copied().unwrap_or(0).min(lines.len() - 1)]
            };
            let (mut ascent, mut advance) = (0.0f64, 0.0f64);
            for &r in &runs {
                let (font, size) = fonts_of(r);
                let fnt = &pdf.fonts[font];
                ascent = ascent.max(fnt.get_ascent(size));
                let adv = if spacing > 0.0 {
                    f(spacing * size)
                } else {
                    f(fnt.get_body_height(size) + fnt.get_line_gap(size))
                };
                advance = advance.max(adv);
            }
            if may_break {
                self.ensure(advance);
            } else if !self.dry && self.band.is_none() && f(self.y + advance) > f(self.bottom() + 0.01) {
                return Err(format!(
                    "{path}: its text is taller than the room left on the page, in a row of columns that does not break over pages"
                ));
            }
            if !self.dry && a < b {
                let baseline = f(self.y + ascent);
                let line_width = measure(pdf, a, b);
                // A line wider than the column, a word that cannot break,
                // starts at its left, as right aligned text does
                let lx = match alignment {
                    ParagraphAlignment::Left => x,
                    ParagraphAlignment::Center => f(x + f(f(width - line_width) / 2.0).max(0.0)),
                    _ => f(x + f(width - line_width).max(0.0)),
                };
                let (chars, origins) = reorder_visually_origins(&text[a..b]);
                // The pieces of one run, left to right: their characters, x,
                // and the characters of the text they came from
                let mut pieces: Vec<(usize, Vec<u32>, f64, Vec<usize>)> = Vec::new();
                let mut k = 0;
                let mut px = lx;
                while k < chars.len() {
                    let r = run_of[a + origins[k]];
                    let mut e = k + 1;
                    while e < chars.len() && run_of[a + origins[e]] == r {
                        e += 1;
                    }
                    let (font, size) = fonts_of(r);
                    let w = pdf.fonts[font].string_width(size, &chars[k..e]);
                    // The characters of the text the piece stands for: those
                    // of its run from its first origin to its last, a letter
                    // a ligature took in (the alef of lam-alef) among them
                    let lo = origins[k..e].iter().min().unwrap() + a;
                    let hi = origins[k..e].iter().max().unwrap() + a;
                    let from: Vec<usize> = (lo..=hi).filter(|&o| run_of[o] == r).collect();
                    pieces.push((r, chars[k..e].to_vec(), px, from));
                    px = f(px + w);
                    k = e;
                }
                // Drawn in the order they are read
                let mut order: Vec<usize> = (0..pieces.len()).collect();
                order.sort_by_key(|&i| pieces[i].3[0]);
                let last_piece = order.last().copied();
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                if element.is_none() {
                    let parent = p.page.struct_parent;
                    element = p.add_struct_element(parent, &structure, "", false);
                    if element.is_some() && n == 0 {
                        p.note_heading(&structure, &paragraph.text(), f(self.y));
                    }
                }
                let saved = p.page.mcid_parent;
                if element.is_some() {
                    p.page.mcid_parent = element;
                }
                for i in order {
                    let (r, chars, px, from) = &pieces[i];
                    let line = &lines[*r];
                    let mut actual: String = from.iter().filter_map(|&o| char::from_u32(text[o])).collect();
                    if wrapped && Some(i) == last_piece && n + 1 < ranges.len() {
                        actual.push(' ');
                    }
                    let link = if line.uri.is_empty() {
                        p.add_bdc("P", &line.language, "", "");
                        None
                    } else {
                        p.add_link_bdc("P", &line.language, "", "")
                    };
                    p.s(&format!("/Span <</ActualText <{}>>> BDC\n", to_utf16_hex(&actual)));
                    p.draw_string_using_fallback_font(
                        line.font, line.fallback_font, line.font_size, chars, *px, baseline, line.text_color,
                    );
                    p.s("EMC\n"); // The Span, written as it was opened
                    p.add_emc();
                    if !line.uri.is_empty() {
                        let fnt = &p.fonts[line.font];
                        let (asc, desc) = (fnt.get_ascent(line.font_size), fnt.get_descent(line.font_size));
                        let w = fnt.string_width(line.font_size, chars);
                        p.add_annotation(link_annotation(
                            *px,
                            f(baseline - asc),
                            f(*px + w),
                            f(baseline + desc),
                            &line.uri,
                            "",
                            "",
                            "",
                            link,
                        ));
                    }
                }
                p.page.mcid_parent = saved;
            }
            self.y = f(self.y + advance);
            self.at_top = false;
        }
        Ok(())
    }

    fn alignment(el: &Value, path: &str) -> Result<ParagraphAlignment, String> {
        Ok(match el.get("align").map(|a| a.as_str().unwrap_or("?")) {
            None | Some("left") => ParagraphAlignment::Left,
            Some("center") => ParagraphAlignment::Center,
            Some("right") => ParagraphAlignment::Right,
            Some("justify") => ParagraphAlignment::Justify,
            Some(a) => return Err(format!("{path}: align is left, center, right or justify, not {a}")),
        })
    }

    fn draw_heading(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let level = el
            .get("level")
            .and_then(Value::as_i64)
            .filter(|l| (1..=6).contains(l))
            .ok_or_else(|| format!("{path}: a heading needs its level, 1 to 6"))?;
        let mut look = self.body.clone();
        look.bold = true;
        look.size = f(self.body.size * HEADING_SIZES[(level - 1) as usize]);
        let look = self.style(&format!("heading{level}"), &look)?;
        let look = look.with(el).map_err(|e| format!("{path}: {e}"))?;
        let mut paragraph = self.paragraph(pdf, &el["heading"], &look, path)?;
        if el.get("align").is_some() {
            paragraph.set_text_alignment(Self::alignment(el, path)?);
        }
        paragraph.set_structure_type(&format!("H{level}"));
        let size = self.body.size;
        let name = format!("heading{level}");
        let line_height = self.line_height(&name)?;
        self.gap_heading(f(size * if level <= 2 { 1.4 } else { 1.1 }));
        // Kept with what follows it: on the next page, unless a line of the
        // text after it fits below it, as the library's Markdown keeps its
        // headings
        if may_break && !self.dry && !self.at_top {
            let (y, at_top, after) = (self.y, self.at_top, self.after);
            let height = self.measure(pdf, std::slice::from_ref(el), x, width, path)?;
            (self.y, self.at_top, self.after) = (y, at_top, after);
            let body = self.face(pdf, &self.body.clone())?;
            let line = f(pdf.fonts[body].get_body_height(size) + f(size * 0.75));
            if f(f(self.y + height) + line) > self.bottom() {
                self.new_page();
            }
        }
        self.draw_paragraph(pdf, paragraph, line_height, x, width, may_break, path)?;
        if self.style_number(&name, "spaceAfter", 0.0, 1000.0)?.is_none() {
            self.y = f(self.y + f(size * 0.25));
        }
        Ok(())
    }

    fn draw_text_paragraph(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        // "maxLines": the text cut with … to as many lines (2 December 2026,
        // for pdfjet.com's QR codes' words; labels, cells of a column)
        if let Some(v) = el.get("maxLines") {
            let n = v
                .as_u64()
                .filter(|n| (1..=1000).contains(n))
                .ok_or_else(|| format!("{path}.maxLines: a whole number from 1 to 1000"))? as usize;
            let mut cut = el.clone();
            cut.as_object_mut().unwrap().remove("maxLines");
            let cut = self.cut_to_lines(pdf, cut, n, x, width, path)?;
            return self.draw_text_paragraph(pdf, &cut, x, width, may_break, path);
        }
        let name = self.band.unwrap_or("body");
        let base = self.style(name, &self.body.clone())?;
        let look = base.with(el).map_err(|e| format!("{path}: {e}"))?;
        let mut paragraph = self.paragraph(pdf, &el["paragraph"], &look, path)?;
        if el.get("align").is_some() {
            paragraph.set_text_alignment(Self::alignment(el, path)?);
        }
        // A block of code's lines as they are measured, one apart, whatever
        // the body's lineHeight
        let line_height = if self.code_block { None } else { self.line_height(name)? };
        self.gap(f(self.body.size * 0.75));
        self.draw_paragraph(pdf, paragraph, line_height, x, width, may_break, path)
    }

    /// The paragraph cut to the most of its text, with … after it, that its
    /// width sets in n lines; as it was when it fits. The lines' height
    /// measured on n lines of … in its look; the longest beginning that fits
    /// found by halving (as the text grows, its lines never fewer)
    fn cut_to_lines(
        &mut self,
        pdf: &mut Pdf,
        el: Value,
        n: usize,
        x: f64,
        width: f64,
        path: &str,
    ) -> Result<Value, String> {
        let saved = (self.y, self.at_top, self.after);
        let mut height = |flow: &mut Self, e: &Value| -> Result<f64, String> {
            flow.measure(pdf, std::slice::from_ref(e), x, width, path)
        };
        // The runs: a string is one run of the paragraph's look
        let runs: Vec<Value> = match &el["paragraph"] {
            Value::String(s) => vec![serde_json::json!({ "text": s })],
            Value::Array(a) => a.clone(),
            _ => return Err(format!("{path}: the text is a string or a list of runs")),
        };
        let with_runs = |runs: Vec<Value>| {
            let mut e = el.clone();
            e["paragraph"] = Value::Array(runs);
            e
        };
        let mut lines_of_dots = el.clone();
        lines_of_dots["paragraph"] = Value::String(vec!["…"; n].join("\n"));
        let room = height(self, &lines_of_dots)?;
        let result = if height(self, &el)? <= room {
            el.clone()
        } else {
            // The characters, each with its run, and the beginning of k of them
            let chars: Vec<(usize, char)> = runs
                .iter()
                .enumerate()
                .flat_map(|(i, r)| r.get("text").and_then(Value::as_str).unwrap_or("").chars().map(move |c| (i, c)))
                .collect();
            let head = |k: usize| -> Vec<Value> {
                let mut out: Vec<Value> = Vec::new();
                let mut last: Option<usize> = None;
                for &(i, c) in &chars[..k] {
                    if last != Some(i) {
                        let mut r = runs[i].clone();
                        r["text"] = Value::String(String::new());
                        out.push(r);
                        last = Some(i);
                    }
                    if let Some(Value::String(s)) = out.last_mut().and_then(|r| r.get_mut("text")) {
                        s.push(c);
                    }
                }
                // Its spaces at the end left out, the … after it, in the
                // look of its last run
                let mut r = out.pop().unwrap_or_else(|| runs[0].clone());
                let text = r.get("text").and_then(Value::as_str).unwrap_or("").trim_end().to_string() + "…";
                r["text"] = Value::String(text);
                out.push(r);
                out
            };
            let (mut lo, mut hi) = (0usize, chars.len());
            while lo < hi {
                let mid = (lo + hi).div_ceil(2);
                if height(self, &with_runs(head(mid)))? <= room {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            with_runs(head(lo))
        };
        (self.y, self.at_top, self.after) = saved;
        Ok(result)
    }

    /// A list: L, its items LI, each a label Lbl and a body LBody; an array
    /// of strings and arrays after an item, the item's own list
    #[allow(clippy::too_many_arguments)]
    fn draw_list(
        &mut self,
        pdf: &mut Pdf,
        items: &[Value],
        numbered: bool,
        start: i64,
        item_space: Option<f64>,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let look = self.style("list", &self.body.clone())?;
        let size = look.size;
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..look.clone() })?;
        let indent = f(size * if numbered { 2.0 } else { 1.4 });
        self.gap(f(size * 0.5));
        self.open_container(pdf, "L");
        let mut number = start;
        let mut i = 0;
        while i < items.len() {
            let item = &items[i];
            let here = at(path, "list", i);
            let sub =
                items.get(i + 1).filter(|n| n.as_array().is_some_and(|a| a.first().is_some_and(|v| !v.is_object())));
            if i > 0 {
                self.gap(item_space.unwrap_or(f(size * 0.2)));
            }
            if may_break {
                self.ensure(pdf.fonts[regular].get_body_height(size));
            }
            self.open_container(pdf, "LI");
            let paragraph = self.paragraph(pdf, item, &look, &here)?;
            // A right to left item: its label on the right, its text left of it
            let rtl = paragraph.is_right_to_left();
            let task = self.tasks.get(&here).copied();
            if !self.dry
                && let Some(done) = task
            {
                let ascent = pdf.fonts[regular].get_ascent(size);
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                draw_task_box(&mut p, done, x, width, indent, size, f(self.y + ascent), rtl);
            } else if !self.dry {
                let label = if numbered { format!("{number}.") } else { "•".to_string() };
                let mut text = TextLine::new(regular, size, &label);
                text.structure_type = "Lbl".into();
                text.set_text_color(look.color);
                let label_w = text.get_width(&pdf.fonts);
                let label_x = match (rtl, numbered) {
                    (false, true) => f(f(f(x + indent) - f(size * 0.4)) - label_w),
                    (false, false) => f(x + f(size * 0.3)),
                    (true, true) => f(f(f(x + width) - indent) + f(size * 0.4)),
                    (true, false) => f(f(f(x + width) - f(size * 0.3)) - label_w),
                };
                text.set_location(label_x, f(self.y + pdf.fonts[regular].get_ascent(size)));
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                text.draw_on(&mut p);
            }
            self.open_container(pdf, "LBody");
            self.at_top = true; // The item's text is on its label's line.
            let line_height = self.line_height("list")?;
            let text_x = if rtl { x } else { f(x + indent) };
            let empty = paragraph.lines.is_empty();
            self.draw_paragraph(pdf, paragraph, line_height, text_x, f(width - indent), may_break, &here)?;
            if empty {
                // An item of no text: its label's line, so that the next
                // item and what follows the list start under it
                self.y = f(self.y + pdf.fonts[regular].get_body_height(size));
                self.at_top = false;
            }
            if let Some(sub) = sub {
                let sub = sub.as_array().unwrap();
                let sub_path = at(path, "list", i + 1);
                let sub_numbered = self.sub_lists.get(&sub_path).copied().unwrap_or(numbered);
                self.draw_list(pdf, sub, sub_numbered, 1, item_space, text_x, f(width - indent), may_break, &sub_path)?;
                i += 1;
            }
            self.close_container();
            self.close_container();
            number += 1;
            i += 1;
        }
        self.close_container();
        Ok(())
    }

    /// A cell's text and its looks: one look for a string or runs of one
    /// look and no link or language of their own, else the look of each
    /// character (an index into the looks). The runs of a cell share one
    /// size, the table's
    fn cell_text(&self, cell: &Value, look: &Look, path: &str) -> Result<CellText, String> {
        match cell {
            Value::String(s) => {
                refuse_unshaped(s, path)?;
                Ok((runes_of(s), vec![look.clone()], Vec::new()))
            }
            Value::Array(runs) if !runs.is_empty() => {
                let mut text = Vec::new();
                let mut looks: Vec<Look> = Vec::new();
                let mut styles = Vec::new();
                for (i, run) in runs.iter().enumerate() {
                    let here = at(path, "runs", i);
                    let t = run
                        .get("text")
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("{here}: a run needs its text"))?;
                    refuse_unshaped(t, &here)?;
                    let t = runes_of(t);
                    let l = look.with(run).map_err(|e| format!("{here}: {e}"))?;
                    if l.size != look.size {
                        return Err(format!("{here}: the runs of a table cell share one size, the table's"));
                    }
                    let k = match looks.iter().position(|o| {
                        o.family == l.family
                            && o.bold == l.bold
                            && o.weight() == l.weight()
                            && o.width() == l.width()
                            && o.italic == l.italic
                            && o.color == l.color
                            && o.link == l.link
                            && o.language == l.language
                    }) {
                        Some(k) => k,
                        None => {
                            if looks.len() == 255 {
                                return Err(format!("{here}: too many looks in one cell"));
                            }
                            looks.push(l);
                            looks.len() - 1
                        }
                    };
                    styles.extend(std::iter::repeat_n(k as u8, t.len()));
                    text.extend(t);
                }
                if looks.len() == 1 && looks[0].link.is_empty() && looks[0].language == look.language {
                    styles.clear();
                }
                Ok((text, looks, styles))
            }
            _ => Err(format!("{path}: a cell is a string or a list of runs")),
        }
    }

    /// A large table, "large": true: drawn by BigTable (big_table.rs), each
    /// field one line of plain text, numbers aligned right, the header on
    /// every page, every other row shaded with styles.table.stripe. Its
    /// columns as wide as their widest fields, or their widths' shares of
    /// the page; a table wider than the page set smaller, down to 8 points,
    /// then its last columns cut; a field wider than its column cut with …
    fn draw_large_table(&mut self, pdf: &mut Pdf, t: &Value, x: f64, width: f64, path: &str) -> Result<(), String> {
        let here = format!("{path}.table");
        let strings = |row: &Value, at_: &str| -> Result<Vec<String>, String> {
            let cells = row.as_array().ok_or_else(|| format!("{at_}: a row is a list of cells"))?;
            cells
                .iter()
                .enumerate()
                .map(|(c, v)| match v {
                    Value::String(s) => Ok(single_spaced(s)),
                    Value::Number(n) => Ok(n.to_string()),
                    _ => Err(format!("{at_}[{c}]: a large table's cells are text, not runs")),
                })
                .collect()
        };
        let mut header = strings(
            t.get("header").ok_or_else(|| format!("{path}: a table needs its header, for screen readers"))?,
            &format!("{here}.header"),
        )?;
        let n = header.len();
        if n == 0 {
            return Err(format!("{here}.header: a table has a column at least"));
        }
        if t.get("footer").is_some() {
            return Err(format!("{here}.footer: a large table has no footer rows"));
        }
        let empty = Vec::new();
        let mut rows = Vec::new();
        for (i, row) in t.get("rows").and_then(Value::as_array).unwrap_or(&empty).iter().enumerate() {
            let at_ = at(&here, "rows", i);
            let fields = strings(row, &at_)?;
            if fields.len() != n {
                return Err(format!("{at_}: {} cells, and a header of {n}", fields.len()));
            }
            for f_ in &fields {
                refuse_unshaped(f_, &at_)?;
            }
            rows.push(fields);
        }
        let columns = t.get("columns").and_then(Value::as_array);
        if let Some(c) = columns {
            if c.len() != n {
                return Err(columns_and_header(path, c.len(), n));
            }
            if c.iter().any(|c| c.get("align").is_some()) {
                return Err(format!(
                    "{here}.columns: a large table aligns its numbers right and its text left, not as its columns say"
                ));
            }
        }
        let style = self.styles.get("table").cloned().unwrap_or(Value::Null);
        let look = self.body.with(&style).map_err(|e| format!("styles.table: {e}"))?;
        let header_background = style.get("headerBackground").and_then(color_of).unwrap_or(TABLE_HEADER_BACKGROUND);
        let lines = style.get("lines").and_then(color_of).unwrap_or(TABLE_LINES);
        let stripe = style.get("stripe").and_then(color_of);
        let bold = self.face(pdf, &Look { bold: true, italic: false, ..look.clone() })?;
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..look.clone() })?;
        const PADDING: f64 = 4.0;
        const MIN_SIZE: f64 = 8.0;
        let units = |font: FontId, text: &str| pdf.fonts[font].string_width(1.0, &runes_of(text));
        // Each field measured once, at a size of 1
        let header_units: Vec<f64> = header.iter().map(|h| units(bold, h)).collect();
        let row_units: Vec<Vec<f64>> = rows.iter().map(|r| r.iter().map(|s| units(regular, s)).collect()).collect();
        let shares: Option<Vec<f64>> = columns
            .map(|cs| cs.iter().filter_map(|c| c.get("width").and_then(Value::as_f64)).collect::<Vec<f64>>())
            .filter(|w| !w.is_empty());
        let mut size = look.size;
        let widths: Vec<f64> = if let Some(shares) = shares {
            if shares.len() != n || shares.iter().any(|w| *w <= 0.0) {
                return Err(format!("{here}.columns: every column has a width, more than 0, or none has"));
            }
            let total: f64 = shares.iter().sum();
            shares.iter().map(|s| f(f(width * s) / total)).collect()
        } else {
            let widest = |size: f64| -> Vec<f64> {
                let mut w: Vec<f64> = header_units.iter().map(|u| f(f(u * size) + f(2.0 * PADDING))).collect();
                for r in &row_units {
                    for (i, u) in r.iter().enumerate() {
                        w[i] = w[i].max(f(f(u * size) + f(2.0 * PADDING)));
                    }
                }
                w
            };
            // Set smaller to fit the page, down to 8 points
            let natural: f64 = widest(1.0).iter().map(|w| f(w - f(2.0 * PADDING))).sum();
            let room = f(width - f(f(n as f64 * 2.0) * PADDING));
            if natural > 0.0 && f(natural * size) > room {
                size = f(size * room / f(natural * size)).max(MIN_SIZE.min(size));
            }
            let mut w = widest(size);
            // The last columns cut, down to an ellipsis's width, while the
            // table is wider than the page
            let least = f(pdf.fonts[bold].string_width(size, &[0x2026]) + f(2.0 * PADDING));
            let mut total: f64 = w.iter().fold(0.0, |a, b| f(a + b));
            for i in (0..n).rev() {
                if total <= width {
                    break;
                }
                let cut = f(total - width).min(f(w[i] - least));
                if cut > 0.0 {
                    w[i] = f(w[i] - cut);
                    total = f(total - cut);
                }
            }
            w
        };
        self.gap(f(self.body.size * 0.75));
        if self.dry {
            // Measured: the rows' height, as BigTable steps them
            let step = |font: FontId| f(f(pdf.fonts[font].get_ascent(size) + pdf.fonts[font].get_descent(size)) + 4.0);
            self.y = f(self.y + f(step(bold) + f(rows.len() as f64 * step(regular))));
            self.at_top = false;
            return Ok(());
        }
        // A field wider than its column cut with …, in its place: the fields
        // that fit are left as they are, not copied
        let fit = |font: FontId, text: &mut String, units_: f64, w: f64| {
            let room = f(w - f(2.0 * PADDING));
            if f(units_ * size) <= room {
                return;
            }
            let mut runes = runes_of(text);
            // Start a little past where the characters' own widths add up
            // to the room, not at the end: a long field measured again for
            // each character taken off took time that grew with its square
            let mut sum = 0.0;
            let mut n = 0;
            while n < runes.len() && sum <= room {
                sum += pdf.fonts[font].string_width(size, &runes[n..n + 1]);
                n += 1;
            }
            runes.truncate((n + 16).min(runes.len()));
            runes.push(0x2026);
            while runes.len() > 1 && pdf.fonts[font].string_width(size, &runes) > room {
                runes.pop();
                runes.pop();
                runes.push(0x2026);
            }
            *text = runes.iter().filter_map(|&c| char::from_u32(c)).collect();
        };
        for ((h, u), w) in header.iter_mut().zip(&header_units).zip(&widths) {
            fit(bold, h, *u, *w);
        }
        for (r, us) in rows.iter_mut().zip(&row_units) {
            for ((s, u), w) in r.iter_mut().zip(us).zip(&widths) {
                fit(regular, s, *u, *w);
            }
        }
        drop(row_units);
        let (old_bold, old_regular) = (pdf.fonts[bold].size, pdf.fonts[regular].size);
        pdf.fonts[bold].size = size;
        pdf.fonts[regular].size = size;
        let first = self.page.expect("a page");
        let bottom = f(self.page_size.1 - self.bottom());
        let parent = self.containers.last().copied();
        let mut b = BigTable::new(bold, regular, self.page_size);
        b.set_table_rows(header, Vec::new());
        b.set_column_widths(&widths)
            .set_padding(PADDING)
            .set_vertical_padding(2.0)
            .set_header_color(header_background)
            .set_border_color(lines)
            .set_fields_fit()
            .right_align_numbers()
            .set_location(x, self.top())
            .set_bottom_margin(bottom)
            .set_first_page(first, self.y);
        if let Some(s) = stripe {
            b.set_shading_color(s);
        }
        let mut pages = FlowPages { pdf, pages: &mut self.pages, parent };
        let drawn = b.complete_rows(&mut pages, &rows);
        let last = b.get_pages().last().copied().unwrap_or(first);
        let end = b.end_y(&pdf.fonts);
        pdf.fonts[bold].size = old_bold;
        pdf.fonts[regular].size = old_regular;
        drawn.map_err(|e| format!("{here}: {e}"))?;
        self.page = Some(last);
        self.y = end;
        self.at_top = false;
        Ok(())
    }

    fn draw_table(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let t = &el["table"];
        match t.get("large") {
            None | Some(Value::Bool(false)) => {}
            Some(Value::Bool(true)) if !may_break => {
                return Err(format!("{path}: a large table is not drawn in a column"));
            }
            Some(Value::Bool(true)) => return self.draw_large_table(pdf, t, x, width, path),
            Some(_) => return Err(format!("{path}.table.large: true or false")),
        }
        let header = t
            .get("header")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{path}: a table needs its header, for screen readers"))?;
        let n = header.len();
        if n == 0 {
            return Err(format!("{path}.table.header: a table has a column at least"));
        }
        let columns = t.get("columns").and_then(Value::as_array);
        if let Some(c) = columns
            && c.len() != n
        {
            return Err(columns_and_header(path, c.len(), n));
        }
        let style = self.styles.get("table").cloned().unwrap_or(Value::Null);
        let look = self.body.with(&style).map_err(|e| format!("styles.table: {e}"))?;
        let header_background = style.get("headerBackground").and_then(color_of).unwrap_or(TABLE_HEADER_BACKGROUND);
        let lines = style.get("lines").and_then(color_of).unwrap_or(TABLE_LINES);
        let stripe = style.get("stripe").and_then(color_of);
        // The header row's own size and alignment, when its style sets them
        let header_size = self.style_number("table", "headerSize", 1.0, 500.0)?;
        let header_align = match style.get("headerAlign") {
            None => None,
            Some(v) => Some(match v.as_str() {
                Some("left") => CellAlignment::Left,
                Some("center") => CellAlignment::Center,
                Some("right") => CellAlignment::Right,
                _ => return Err("styles.table.headerAlign: left, center or right".into()),
            }),
        };
        // The least height of the rows (not the header's), or "fill": the
        // rows share the room left on the page
        enum RowHeight {
            Least(f64),
            Fill,
        }
        let row_height = match t.get("rowHeight") {
            None => None,
            Some(Value::String(s)) if s == "fill" => {
                if !may_break {
                    return Err(format!(
                        "{path}.table.rowHeight: \"fill\" fills a page, and a table in a column does not break over pages"
                    ));
                }
                Some(RowHeight::Fill)
            }
            Some(v) => Some(RowHeight::Least(
                v.as_f64()
                    .filter(|h| *h > 0.0 && *h <= 2000.0)
                    .ok_or_else(|| format!("{path}.table.rowHeight: points, more than 0, or \"fill\""))?,
            )),
        };
        // A column's own background, under its rows (not the header)
        let background_of = |c: usize| -> Result<Option<i64>, String> {
            match columns.and_then(|cs| cs[c].get("background")) {
                None => Ok(None),
                Some(v) => color_of(v).map(Some).ok_or_else(|| {
                    format!("{path}.table.columns[{c}].background: {v} is not a color: write it as \"#1a2b3c\"")
                }),
            }
        };
        let align_of = |c: usize| -> CellAlignment {
            match columns.and_then(|cs| cs[c].get("align")).and_then(Value::as_str) {
                Some("right") => CellAlignment::Right,
                Some("center") => CellAlignment::Center,
                _ => CellAlignment::Left,
            }
        };
        let empty = Vec::new();
        let body = t.get("rows").and_then(Value::as_array).unwrap_or(&empty);
        let footer = t.get("footer").and_then(Value::as_array).unwrap_or(&empty);
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..look.clone() })?;
        let regular_ascent = pdf.fonts[regular].get_ascent(look.size);
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        let all: Vec<(&Value, &str, usize)> = std::iter::once((&t["header"], "header", 0))
            .chain(body.iter().enumerate().map(|(i, r)| (r, "rows", i)))
            .chain(footer.iter().enumerate().map(|(i, r)| (r, "footer", i)))
            .collect();
        for (r, (row, part, i)) in all.iter().enumerate() {
            let here =
                if *part == "header" { format!("{path}.table.header") } else { at(&format!("{path}.table"), part, *i) };
            let cells = row.as_array().ok_or_else(|| format!("{here}: a row is a list of cells"))?;
            if cells.len() != n {
                return Err(format!("{here}: {} cells, and a header of {n}", cells.len()));
            }
            let mut out = Vec::new();
            for (c, cell) in cells.iter().enumerate() {
                let base = if r == 0 {
                    Look { bold: true, size: header_size.unwrap_or(look.size), ..look.clone() }
                } else {
                    look.clone()
                };
                let (text, looks, mut styles) = self.cell_text(cell, &base, &format!("{here}[{c}]"))?;
                let l = looks[0].clone();
                let font = self.face(pdf, &l)?;
                // Right to left text: a cell of runs, of one look when it
                // has one, wrapped and drawn by the engine's own code
                let rtl = is_right_to_left_paragraph(&text);
                if rtl && styles.is_empty() {
                    styles = vec![0; text.len()];
                }
                let mut cell = if styles.is_empty() {
                    Cell::new(font, l.size, text)
                } else {
                    let mut faces = Vec::new();
                    for k in &looks {
                        faces.push(CellFace {
                            font: self.face(pdf, k)?,
                            color: if k.link.is_empty() { k.color } else { self.link_color() },
                            uri: k.link.clone(),
                            language: if k.language == look.language { String::new() } else { k.language.clone() },
                        });
                    }
                    Cell::new_styled(faces, l.size, text, styles)
                };
                cell.border_width = 0.5;
                cell.line_breaks = true;
                cell.alignment = align_of(c);
                cell.rtl = rtl;
                let column_align = columns.and_then(|cs| cs[c].get("align")).is_some();
                // In a right to left document, or of right to left text, a
                // cell starts at its right, unless its column says otherwise
                if (rtl || self.rtl_document) && !column_align {
                    cell.alignment = CellAlignment::Right;
                }
                cell.set_text_color(l.color);
                let ascent = pdf.fonts[font].get_ascent(l.size);
                // The header's text set on its own size's line
                let row_ascent = if r == 0 && header_size.is_some() {
                    pdf.fonts[regular].get_ascent(base.size)
                } else {
                    regular_ascent
                };
                cell.set_padding(Side::Top, f(2.0 + f(row_ascent - ascent).max(0.0)));
                if r == 0 {
                    // The header row's look set here, not by
                    // set_header_row_style, which sizes it as its font was
                    // first loaded (a heading's, perhaps)
                    cell.set_background_color(header_background);
                }
                if let Some(s) = stripe
                    && r > 0
                    && r <= body.len()
                    && r % 2 == 0
                {
                    cell.set_background_color(s);
                }
                if r == 0
                    && let Some(a) = header_align
                {
                    cell.alignment = a;
                }
                if r > 0 && r <= body.len() {
                    if let Some(b) = background_of(c)? {
                        cell.set_background_color(b);
                    }
                    if let Some(RowHeight::Least(h)) = row_height {
                        cell.min_height = h;
                    }
                }
                if r > body.len() {
                    cell.properties |= FOOTER;
                }
                out.push(cell);
            }
            rows.push(out);
        }
        let mut table = Table::new(rows);
        table.mirrored = self.rtl_document;
        table.set_cell_border_color(lines);
        let widths: Option<Vec<f64>> =
            columns.map(|cs| cs.iter().filter_map(|c| c.get("width").and_then(Value::as_f64)).collect());
        match widths {
            Some(w) if !w.is_empty() => {
                if w.len() != n || w.iter().any(|v| *v <= 0.0) {
                    return Err(format!("{path}: every column has a width, more than 0, or none has"));
                }
                table.set_column_widths_in_percent(&w);
                table.set_width(width)?;
            }
            _ => {
                table.auto_adjust_column_widths(&pdf.fonts);
                if table.get_width() > width {
                    table.fit_to_width(width);
                }
            }
        }
        self.gap(f(self.body.size * 0.75));
        if let Some(RowHeight::Fill) = row_height
            && !body.is_empty()
        {
            // A table whose rows at their own height do not fit what is
            // left of the page starts the next; then its rows as tall as
            // the room under its header (as wrapped) shares out
            let natural = table.get_total_height(&pdf.fonts);
            if !self.dry && !self.at_top && f(self.y + natural) > self.bottom() {
                self.new_page();
            }
            let header = table.wrapped_header_height;
            let room = f(self.bottom() - self.y);
            // Rounded down to the quarter point, so that rounding never
            // makes the table taller than the room
            let h = f((f(f(room - header) / body.len() as f64) * 4.0).floor() / 4.0 - 0.01);
            table.set_row_min_heights(1, body.len(), h);
        }
        let height = table.get_total_height(&pdf.fonts);
        if self.dry {
            self.y = f(self.y + height);
            self.at_top = false;
            return Ok(());
        }
        if !may_break {
            // In a column: on this page, whole
            if f(self.y + height) > self.bottom() {
                return Err(format!(
                    "{path}: a table {height} points tall, taller than the room left on the page, in a row of columns that does not break over pages"
                ));
            }
            table.set_location(x, self.y);
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            table.draw_on(&mut p);
            self.y = f(self.y + height);
            self.at_top = false;
            return Ok(());
        }
        let room = f(self.bottom() - self.top());
        if !self.at_top && f(self.y + height) > self.bottom() && height <= room {
            self.new_page();
        }
        let index = self.page.expect("a page");
        table.set_location(x, self.top());
        table.set_first_page_top_margin(self.y);
        table.set_bottom_margin(self.margins[2]);
        let before = self.pages.len();
        let y = table.draw_on_pages_from(pdf, &mut self.pages, index, self.page_size)?;
        if self.pages.len() > before {
            let last = self.pages.len() - 1;
            self.page = Some(last);
            self.pages[last].struct_parent = self.containers.last().copied();
        }
        self.y = y;
        self.at_top = false;
        Ok(())
    }

    fn image_x(el: &Value, x: f64, width: f64, w: f64) -> f64 {
        match el.get("align").and_then(Value::as_str) {
            Some("center") => f(x + f(f(width - w) / 2.0)),
            Some("right") => f(f(x + width) - w),
            _ => x,
        }
    }

    fn draw_image(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let id = el["image"].as_str().ok_or_else(|| format!("{path}: an image is the id of its bytes"))?;
        let data = self.images.get(id).ok_or_else(|| {
            format!(
                "{path}: no image \"{id}\" was given: the element names the image, {{ \"image\": \"logo\" }}, \
             and the options give its bytes by that name, pdf(document, {{ images: {{ logo: bytes }} }}); \
             not a path or a URL"
            )
        })?;
        let decorative = el.get("decorative").and_then(Value::as_bool).unwrap_or(false);
        let alt = el.get("alt").and_then(Value::as_str).unwrap_or("");
        if !decorative && alt.trim().is_empty() {
            return Err(format!("{path}: an image needs its alt, or \"decorative\": true"));
        }
        let wanted = el.get("width").and_then(Value::as_f64);
        if wanted.is_some_and(|w| w.is_nan() || w <= 0.0) {
            return Err(format!("{path}.width: points, more than 0"));
        }
        // "fit": "page": as large as the room left on the page lets it be,
        // in the middle of that room
        let fit_page = match el.get("fit") {
            None => false,
            Some(Value::String(s)) if s == "page" => true,
            Some(_) => return Err(format!("{path}.fit: \"page\"")),
        };
        let turn = match el.get("turnPage") {
            None => false,
            Some(Value::Bool(b)) if fit_page || !*b => *b,
            Some(Value::Bool(_)) => {
                return Err(format!(
                    "{path}.turnPage: an image fitted to the page (\"fit\": \"page\") turns its page, no other"
                ));
            }
            Some(_) => return Err(format!("{path}.turnPage: true or false")),
        };
        if fit_page && (wanted.is_some() || el.get("align").is_some()) {
            return Err(format!("{path}: an image fitted to the page has no width or align of its own"));
        }
        if fit_page && !may_break {
            return Err(format!("{path}: an image fitted to the page is not in a column, a header or a footer"));
        }
        self.gap(f(self.body.size * 0.75));
        let start = data.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let is_svg = data[start..].starts_with(b"<");
        if is_svg {
            // A measure takes the size read before; a drawing reads the SVG
            let mut svg = None;
            let (natural, natural_h) = match self.svg_sizes.get(id) {
                Some(&size) if self.dry => size,
                _ => {
                    let read = match self.filtered_svgs.get(id) {
                        Some(kept) => kept.deep_clone(),
                        None => SvgImage::new_with_text(&decode_svg(data)?).map_err(|e| format!("{path}: {e}"))?,
                    };
                    if read.has_filters() && !self.filtered_svgs.contains_key(id) {
                        self.filtered_svgs.insert(id.to_string(), read.deep_clone());
                    }
                    let size = (read.get_width(), read.get_height());
                    self.svg_sizes.insert(id.to_string(), size);
                    svg = Some(read);
                    size
                }
            };
            let (x, width, room) =
                if fit_page { self.fit_box(natural, natural_h, turn, x, width) } else { (x, width, 0.0) };
            let (w, down) = if fit_page {
                fitted(natural, natural_h, width, room)
            } else {
                (wanted.unwrap_or(natural).min(width), 0.0)
            };
            // scale_by's height: f(h * f(factor))
            let scale = f(w / natural);
            let h = if fit_page { room } else { f(natural_h * scale) };
            if let Some(svg) = &mut svg {
                match self.filtered_svgs.get(id) {
                    Some(kept) => *svg = kept.scaled_copy(scale),
                    None => svg.scale_by(scale),
                }
            }
            if may_break && !fit_page {
                self.ensure(h);
            }
            if let Some(mut svg) = svg.filter(|_| !self.dry) {
                let left = if fit_page { f(x + f(f(width - w) / 2.0)) } else { Self::image_x(el, x, width, w) };
                svg.set_location(left, f(self.y + down));
                let language = pdf.language.clone();
                let (regular, bold) =
                    (self.face(pdf, &self.body.clone())?, self.face(pdf, &Look { bold: true, ..self.body.clone() })?);
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                if decorative {
                    p.add_artifact_bmc();
                }
                p.core.svg_filter_work.get_or_insert(0);
                draw_svg_on(&mut p, &svg, alt, &language, Some(regular), Some(bold))?;
                if decorative {
                    p.add_emc();
                }
            }
            self.y = f(self.y + h);
        } else {
            if !self.made.contains_key(id) {
                // An image read before the document (prepareImage) is
                // drawn from what was read: its samples copied, not read again
                let image = if let Some(read) = crate::image::prepared_image(id) {
                    Image::new(&mut pdf.core, &read)
                } else {
                    let read = read_image_with(data, self.low_memory).map_err(|e| format!("{path}: {e}"))?;
                    if read.color_space == "DeviceCMYK" {
                        return Err(format!("{path}: {}", crate::image::CMYK_REFUSED));
                    }
                    Image::from(&mut pdf.core, read)
                };
                self.made.insert(id.to_string(), image);
            }
            let mut image = self.made[id].clone();
            let (nw, nh) = (image.width(), image.height());
            let (x, width, room) = if fit_page { self.fit_box(nw, nh, turn, x, width) } else { (x, width, 0.0) };
            let (w, down) = if fit_page { fitted(nw, nh, width, room) } else { (wanted.unwrap_or(nw).min(width), 0.0) };
            let s = f(w / nw);
            let h = if fit_page { room } else { f(nh * s) };
            if may_break && !fit_page {
                self.ensure(h);
            }
            if !self.dry {
                image.scale_by_width_and_height(s, s);
                image.set_alt_description(alt);
                let left = if fit_page { f(x + f(f(width - w) / 2.0)) } else { Self::image_x(el, x, width, w) };
                image.set_location(left, f(self.y + down));
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                if decorative {
                    p.add_artifact_bmc();
                }
                image.draw_on(&mut p);
                if decorative {
                    p.add_emc();
                }
            }
            self.y = f(self.y + h);
        }
        self.at_top = false;
        Ok(())
    }

    /// The room an image fitted to the page has: x, the width, and the
    /// height from y to the foot of the page; its page turned first, when
    /// asked, to landscape for a wide image and portrait for a tall one, a
    /// new page unless the image starts this one
    fn fit_box(&mut self, nw: f64, nh: f64, turn: bool, x: f64, width: f64) -> (f64, f64, f64) {
        if !turn {
            // Too little room left for an image to be seen: the next page
            if !self.dry && !self.at_top && f(self.bottom() - self.y) < f(self.body.size * 4.0) {
                self.new_page();
            }
            return (x, width, f(self.bottom() - self.y));
        }
        let (a, b) = (self.page_size.0.min(self.page_size.1), self.page_size.0.max(self.page_size.1));
        let size = if nw > nh { (b, a) } else { (a, b) };
        if !self.dry {
            if !self.at_top {
                self.new_page();
            }
            if size != self.page_size {
                self.page_size = size;
                let index = self.page.expect("a page");
                let parent = self.pages[index].struct_parent;
                self.pages[index] = Page::new(size.0, size.1).expect("a page size of the schema's");
                self.pages[index].struct_parent = parent;
            }
            self.y = self.top();
        }
        (self.left(), self.width(), f(self.bottom() - self.y))
    }

    fn draw_barcode(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let text = el["barcode"]
            .as_str()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| format!("{path}: a barcode needs its text"))?;
        let alt = el
            .get("alt")
            .and_then(Value::as_str)
            .filter(|a| !a.trim().is_empty())
            .ok_or_else(|| format!("{path}: a barcode needs its alt: say what it holds"))?;
        let kind = match el.get("type").and_then(Value::as_str) {
            Some("qr") => None,
            Some("code128") => Some(Kind::Code128),
            Some("ean13") => Some(Kind::Ean13),
            Some("upca") => Some(Kind::UpcA),
            _ => return Err(format!("{path}: the barcode type is qr, code128, ean13 or upca")),
        };
        if el.get("width").and_then(Value::as_f64).is_some_and(|w| w.is_nan() || w <= 0.0) {
            return Err(format!("{path}.width: points, more than 0"));
        }
        // A QR code's error correction, the share of it that may be lost
        // and still read: L 7%, M 15% (unless given), Q 25%, H 30%
        let level = match el.get("errorCorrection") {
            None => LEVEL_M,
            Some(_) if kind.is_some() => {
                return Err(format!("{path}.errorCorrection: a QR code's, and this barcode is not one"));
            }
            Some(v) => match v.as_str() {
                Some("L") => LEVEL_L,
                Some("M") => LEVEL_M,
                Some("Q") => LEVEL_Q,
                Some("H") => LEVEL_H,
                _ => return Err(format!("{path}.errorCorrection: L, M, Q or H")),
            },
        };
        if let Some(kind) = kind {
            return self.draw_linear(pdf, el, kind, text, alt, x, width, may_break, path);
        }
        let modules = qr_modules(text, level).map_err(|e| format!("{path}: {e}"))?.len() as f64;
        let w = el.get("width").and_then(Value::as_f64).unwrap_or(f(modules * 2.0)).min(width);
        let module = f(w / modules);
        let size = f(module * modules);
        self.gap(f(self.body.size * 0.75));
        if may_break {
            self.ensure(size);
        }
        if !self.dry {
            let qx = Self::image_x(el, x, width, size);
            let y = self.y;
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            draw_qr_code(&mut p, text, qx, y, module, alt, level).map_err(|e| format!("{path}: {e}"))?;
        }
        self.y = f(self.y + size);
        self.at_top = false;
        Ok(())
    }

    /// A bar chart (bar_chart.rs): `width` its own, the width it is in
    /// unless given, aligned; never broken over pages. Its text the body's
    /// face, the title and the highlighted bar the bold one
    fn draw_bar_chart(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let chart = bar_chart_of(el, path)?;
        let w = match el.get("width") {
            None => width,
            Some(v) => {
                v.as_f64().filter(|w| *w > 0.0).ok_or_else(|| format!("{path}.width: points, more than 0"))?.min(width)
            }
        };
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..self.body.clone() })?;
        let bold = self.face(pdf, &Look { bold: true, italic: false, ..self.body.clone() })?;
        let fonts = ChartFonts { bold, regular, title_size: f(self.body.size * 1.15), size: self.body.size };
        let height = chart.height(&pdf.fonts, fonts);
        self.gap(f(self.body.size * 0.75));
        if may_break {
            self.ensure(height);
        }
        if !self.dry {
            let cx = Self::image_x(el, x, width, w);
            let y = self.y;
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            chart.draw(&mut p, fonts, cx, y, w).map_err(|e| format!("{path}: {e}"))?;
        }
        self.y = f(self.y + height);
        self.at_top = false;
        Ok(())
    }

    /// A line chart (line_chart.rs): `width` its own, the width it is in
    /// unless given, aligned, and `height` its own, three quarters of its
    /// width unless given, as the four ports' 400 by 300; never broken over
    /// pages. Its text the body's face, the title and the highlighted line
    /// the bold one
    fn draw_line_chart(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let chart = line_chart_of(el, path)?;
        let points = |key: &str| -> Result<Option<f64>, String> {
            match el.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|v| *v > 0.0 && *v <= 14400.0)
                    .map(Some)
                    .ok_or_else(|| format!("{path}.{key}: points, more than 0 and at most 14400")),
            }
        };
        let w = f(points("width")?.map_or(width, |w| w.min(width)));
        // No taller than a page's room: three quarters of the width unless
        // given, at most the room (23 December 2026: on a landscape page the
        // chart ran over the bottom margin, and a height given off the page)
        let room = f(self.bottom() - self.top());
        let h = match points("height")? {
            Some(h) if h > room => {
                return Err(format!("{path}.height: {h} points, taller than a page's room, {room}"));
            }
            Some(h) => f(h),
            None => f((0.75 * w).min(room)),
        };
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..self.body.clone() })?;
        let bold = self.face(pdf, &Look { bold: true, italic: false, ..self.body.clone() })?;
        let fonts =
            PlotFonts { bold, regular, title_size: f(self.body.size * 1.15) as f32, size: self.body.size as f32 };
        self.gap(f(self.body.size * 0.75));
        if may_break {
            self.ensure(h);
        }
        if !self.dry {
            let cx = Self::image_x(el, x, width, w);
            let y = self.y;
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            chart.draw(&mut p, fonts, cx as f32, y as f32, w as f32, h as f32).map_err(|e| format!("{path}: {e}"))?;
        }
        self.y = f(self.y + h);
        self.at_top = false;
        Ok(())
    }

    /// A donut chart (donut_chart.rs): the `diameter` of its circle its own,
    /// half the width it is in unless given; made smaller when its names,
    /// beside the circle, have no room in the width, and, unless it is
    /// given, when the chart is taller than a page's room; the chart, its
    /// names and all, aligned, its title from its left edge; never broken
    /// over pages. Its text the body's face, the title, the percentages and
    /// the text in the hole the bold one
    fn draw_donut_chart(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let chart = donut_chart_of(el, path)?;
        let diameter = match el.get("diameter") {
            None => None,
            Some(v) => Some(
                v.as_f64()
                    .filter(|d| *d > 0.0 && *d <= 14400.0)
                    .ok_or_else(|| format!("{path}.diameter: points, more than 0 and at most 14400"))?,
            ),
        };
        let regular = self.face(pdf, &Look { bold: false, italic: false, ..self.body.clone() })?;
        let bold = self.face(pdf, &Look { bold: true, italic: false, ..self.body.clone() })?;
        let size = self.body.size as f32;
        let plot = PlotFonts { bold, regular, title_size: f(self.body.size * 1.15) as f32, size };
        let fonts = DonutFonts {
            bold,
            regular,
            title_size: plot.title_size,
            subtitle_size: subtitle_size(plot),
            size,
            percent_size: 0.9 * size,
        };
        // The radius, made smaller by half of what the chart is too large by
        // until it fits: a name is shortened as the circle gets smaller
        let room = f(self.bottom() - self.top()) as f32;
        let mut radius = diameter.map_or(0.5 * width, |d| d.min(width)) as f32 / 2.0;
        let [left, top, right, bottom] = loop {
            let bounds = chart.measure(&pdf.fonts, fonts, 0.0, 0.0, radius);
            let wide = bounds[2] - bounds[0] - width as f32;
            let tall = bounds[3] - bounds[1] - room;
            if tall > 0.01 && diameter.is_some() && wide <= 0.01 {
                return Err(format!(
                    "{path}.diameter: the chart is {:.0} points tall, taller than a page's room, {room}",
                    bounds[3] - bounds[1]
                ));
            }
            let over = if diameter.is_some() { wide } else { wide.max(tall) };
            if over <= 0.01 {
                break bounds;
            }
            radius -= (over / 2.0).max(0.05);
            if radius < 1.5 * size {
                let legend = if chart.legend { "" } else { "; \"legend\": true puts them under it" };
                return Err(format!("{path}: a donut chart has no room for its circle and its names here{legend}"));
            }
        };
        let (w, h) = (f((right - left) as f64), f((bottom - top) as f64));
        self.gap(f(self.body.size * 0.75));
        if may_break {
            self.ensure(h);
        }
        if !self.dry {
            let cx = Self::image_x(el, x, width, w) as f32;
            let y = self.y as f32;
            // The title as wide as the room to its right
            let title_room = (x + width) as f32 - cx;
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            chart
                .draw(&mut p, fonts, cx - left, y - top, radius, cx, title_room)
                .map_err(|e| format!("{path}: {e}"))?;
        }
        self.y = f(self.y + h);
        self.at_top = false;
        Ok(())
    }

    /// A barcode of bars: `width` the bars' (a module 0.75 points without
    /// it), the quiet zones a scanner needs kept clear beside them, all of
    /// it made smaller to fit; the digits under the bars in the body's
    /// face, sized to the module (10 points at 0.75). One Figure of its alt,
    /// bars and digits
    #[allow(clippy::too_many_arguments)]
    fn draw_linear(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        kind: Kind,
        text: &str,
        alt: &str,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let code = linear(kind, text).map_err(|e| format!("{path}: {e}"))?;
        let (ql, qr) = (code.quiet.0 as f64, code.quiet.1 as f64);
        let modules = code.modules as f64;
        let mut module = match el.get("width").and_then(Value::as_f64) {
            Some(w) => f(w / modules),
            None => 0.75,
        };
        let all = f(ql + f(modules + qr));
        if f(module * all) > width {
            module = f(width / all);
        }
        let font = self.face(pdf, &Look { bold: false, italic: false, ..self.body.clone() })?;
        let size = digits_size(kind, &code, module, &pdf.fonts[font]);
        let (size, h) = if kind == Kind::Code128 {
            // ISO/IEC 15417: bars 15% of the symbol's length, 6.35 mm at
            // least; the text the body's size at most, smaller with the bars
            let length = f(modules * module);
            (size.min(self.body.size), f(length * 0.15).max(f(6.35 / 25.4 * 72.0)))
        } else {
            // EAN-13 and UPC-A: the bars 50 modules high
            (size, f(module * BAR_HEIGHT))
        };
        let height = linear_height(&code, module, h, Some((&pdf.fonts[font], size)));
        self.gap(f(self.body.size * 0.75));
        if may_break {
            self.ensure(height);
        }
        if !self.dry {
            // The box of the quiet zones and the bars, aligned
            let bx = f(Self::image_x(el, x, width, f(module * all)) + f(module * ql));
            let y = self.y;
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            draw_linear(&mut p, &code, bx, y, module, h, Some((font, size)), 0x000000, alt);
        }
        self.y = f(self.y + height);
        self.at_top = false;
        Ok(())
    }

    /// Markdown's blocks, each drawn as the element of the JSON it is: a
    /// heading, a paragraph of runs, code a paragraph in Cascadia Mono, a
    /// list, a table, an image by its id; a quote a BlockQuote of its
    /// blocks, set in; a rule a line, an artifact
    fn draw_markdown(
        &mut self,
        pdf: &mut Pdf,
        blocks: &[MarkdownBlock],
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        for (i, block) in blocks.iter().enumerate() {
            let here = format!("{path}, block {}", i + 1);
            match block.kind {
                MarkdownKind::Quote => {
                    let indent = f(self.body.size * 1.5);
                    self.gap(f(self.body.size * 0.75));
                    // A line of the quote's text fits below, or it starts the
                    // next page (its first block is drawn at the top of it)
                    if may_break {
                        self.ensure(f(self.body.size * 1.4));
                    }
                    self.open_container(pdf, "BlockQuote");
                    let (from_page, from_y) = (self.page, self.y);
                    // The quote's first block starts where its bar does,
                    // with no space of its own above it
                    let top = self.at_top;
                    self.at_top = true;
                    self.after = None;
                    self.draw_markdown(pdf, &block.children, f(x + indent), f(width - indent), may_break, &here)?;
                    self.at_top = top && self.at_top;
                    self.close_container();
                    // The bar beside the quote, on each page it is on, from
                    // the top of its first line to the foot of its last
                    if !self.dry
                        && let (Some(first), Some(last)) = (from_page, self.page)
                    {
                        let bar_x = f(x + 2.0);
                        for n in first..=last {
                            let y1 = if n == first { from_y } else { self.top() };
                            let y2 = if n == last { self.y } else { self.bottom() };
                            if y2 > y1 {
                                let mut p = Self::p(pdf, &mut self.pages, Some(n));
                                draw_line_shape(&mut p, bar_x, y1, bar_x, y2, QUOTE_BAR_COLOR, 2.0);
                            }
                        }
                    }
                }
                MarkdownKind::Code => {
                    self.draw_markdown_code(pdf, block.text.trim_end_matches('\n'), x, width, may_break, &here)?
                }
                MarkdownKind::Rule => {
                    self.gap(f(self.body.size * 0.75));
                    let y = f(self.y + f(self.body.size * 0.5));
                    if !self.dry {
                        let mut p = Self::p(pdf, &mut self.pages, self.page);
                        p.add_artifact_bmc();
                        p.save_graphics_state();
                        p.set_pen_color(TABLE_LINES);
                        p.set_pen_width(0.75);
                        p.move_to(x, y);
                        p.line_to(f(x + width), y);
                        p.stroke_path();
                        p.restore_graphics_state();
                        p.add_emc();
                    }
                    self.y = f(y + f(self.body.size * 0.5));
                    self.at_top = false;
                }
                _ => {
                    if block.kind == MarkdownKind::List {
                        task_paths(block, &here, &mut self.tasks, &mut self.sub_lists);
                    }
                    if let Some(mut el) = markdown_element(block).map_err(|e| format!("{here}: {e}"))? {
                        // A loose list, its items apart by an empty line:
                        // as far apart as paragraphs
                        if block.kind == MarkdownKind::List && block.loose {
                            let size = self.style("list", &self.body.clone())?.size;
                            el["itemSpace"] = serde_json::json!(f(size * 0.75));
                        }
                        let drawn = self.draw_element(pdf, &el, x, width, may_break, &here);
                        self.tasks.clear();
                        drawn?;
                    }
                }
            }
        }
        Ok(())
    }

    /// A block of code of Markdown: Cascadia Mono a tenth smaller than the
    /// text, its indents kept, on a shaded background; over pages a part
    /// on each, each its own background
    fn draw_markdown_code(
        &mut self,
        pdf: &mut Pdf,
        code: &str,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        if code.is_empty() {
            return Ok(());
        }
        self.code_block = true;
        let drawn = self.draw_code_lines(pdf, code, x, width, may_break, path);
        self.code_block = false;
        drawn
    }

    fn draw_code_lines(
        &mut self,
        pdf: &mut Pdf,
        code: &str,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let size = f(self.body.size * 0.9);
        let padding = f(self.body.size * 0.5);
        let inner = f(width - f(2.0 * padding));
        let line_of = |text: &str| serde_json::json!({ "paragraph": if text.is_empty() { " " } else { text }, "font": "Cascadia Mono", "size": size });
        let lines: Vec<&str> = code.split('\n').collect();
        let mut heights = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            heights.push(self.measure(pdf, &[line_of(line)], f(x + padding), inner, &at(path, "lines", i))?);
        }
        self.gap(f(self.body.size * 0.75));
        let mut i = 0;
        while i < lines.len() {
            // The lines that fit on this page, one at least
            let room = if self.dry { f64::MAX } else { f(f(self.bottom() - self.y) - f(2.0 * padding)) };
            let mut count = 0;
            let mut height = 0.0;
            while i + count < lines.len() && (count == 0 || f(height + heights[i + count]) <= room) {
                height = f(height + heights[i + count]);
                count += 1;
            }
            if count < lines.len() - i && !may_break && !self.dry {
                return Err(format!(
                    "{path}: the code is taller than the room left on the page, in a row of columns that does not break over pages"
                ));
            }
            if !self.dry && !self.at_top && f(f(self.y + heights[i]) + f(2.0 * padding)) > self.bottom() {
                self.new_page();
                continue;
            }
            let y = self.y;
            if !self.dry {
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                fill_rect(&mut p, x, y, width, f(height + f(2.0 * padding)), CODE_BACKGROUND);
            }
            self.y = f(y + padding);
            self.at_top = true;
            self.after = None;
            let text = lines[i..i + count].join("\n");
            self.draw_element(pdf, &line_of(&text), f(x + padding), inner, false, path)?;
            self.y = f(f(y + height) + f(2.0 * padding));
            self.at_top = false;
            self.after = None;
            i += count;
            if i < lines.len() && !self.dry {
                self.new_page();
            }
        }
        Ok(())
    }

    /// One element of a column, a header or a footer: never broken over pages
    fn draw_in_box(&mut self, pdf: &mut Pdf, el: &Value, x: f64, width: f64, path: &str) -> Result<(), String> {
        self.draw_element(pdf, el, x, width, false, path)
    }

    /// The element drawn; then the space after it, its style's spaceAfter,
    /// kept for the element that follows
    fn draw_element(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        self.draw_element_only(pdf, el, x, width, may_break, path)?;
        let o = el.as_object().expect("an object, drawn");
        let style = if o.contains_key("heading") {
            el.get("level").and_then(Value::as_i64).map(|l| format!("heading{l}"))
        } else if o.contains_key("paragraph") {
            Some(self.band.unwrap_or("body").to_string())
        } else if o.contains_key("list") {
            Some("list".to_string())
        } else if o.contains_key("table") {
            Some("table".to_string())
        } else {
            None
        };
        self.after = match style {
            Some(name) => self.style_number(&name, "spaceAfter", 0.0, 1000.0)?,
            // A row of columns: styles.columns.spaceAfter, else the space
            // after its columns' last elements (draw_columns)
            None if o.contains_key("columns") => {
                self.style_number("columns", "spaceAfter", 0.0, 1000.0)?.or(self.after)
            }
            None => None,
        };
        Ok(())
    }

    fn draw_element_only(
        &mut self,
        pdf: &mut Pdf,
        el: &Value,
        x: f64,
        width: f64,
        may_break: bool,
        path: &str,
    ) -> Result<(), String> {
        let o = el.as_object().ok_or_else(|| format!("{path}: an element is an object"))?;
        // { "heading": ..., "paragraph": ... } drew the heading alone, or
        // was refused for the heading's level
        let kinds: Vec<&str> = ELEMENTS
            .iter()
            .chain(PRO_ELEMENTS.iter().map(|(k, _)| k))
            .copied()
            .filter(|k| o.contains_key(*k))
            .collect();
        if kinds.len() > 1 {
            return Err(format!(
                "{path}: one element to an object, and this has {}: give each an object of its own",
                kinds.join(" and ")
            ));
        }
        if o.contains_key("heading") {
            self.draw_heading(pdf, el, x, width, may_break, path)
        } else if o.contains_key("paragraph") {
            self.draw_text_paragraph(pdf, el, x, width, may_break, path)
        } else if let Some(items) = o.get("list") {
            let items = items
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or_else(|| format!("{path}: a list is a list of items"))?;
            let numbered = o.get("numbered").and_then(Value::as_bool).unwrap_or(false);
            // The first number of a numbered list, 1 unless given
            let start = match o.get("start") {
                None => 1,
                Some(v) => match v.as_i64().filter(|n| (0..=999_999).contains(n)) {
                    Some(_) if !numbered => {
                        return Err(format!(
                            "{path}.start: the first number of a numbered list, and the list is not numbered"
                        ));
                    }
                    Some(n) => n,
                    None => {
                        return Err(format!(
                            "{path}.start: the first number of a numbered list, a whole number from 0 to 999999"
                        ));
                    }
                },
            };
            // The space between the items, points: the list's own, its
            // style's, or a fifth of its size
            let item_space =
                match o.get("itemSpace") {
                    None => self.style_number("list", "itemSpace", 0.0, 1000.0)?,
                    Some(v) => Some(v.as_f64().filter(|n| (0.0..=1000.0).contains(n)).ok_or_else(|| {
                        format!("{path}.itemSpace: the space between the items, points from 0 to 1000")
                    })?),
                };
            self.draw_list(pdf, items, numbered, start, item_space, x, width, may_break, path)
        } else if o.contains_key("image") {
            self.draw_image(pdf, el, x, width, may_break, path)
        } else if o.contains_key("barcode") {
            self.draw_barcode(pdf, el, x, width, may_break, path)
        } else if o.contains_key("barChart") {
            if self.band.is_some() {
                return Err(format!("{path}: a bar chart is not drawn in a header or a footer"));
            }
            self.draw_bar_chart(pdf, el, x, width, may_break, path)
        } else if o.contains_key("lineChart") {
            if self.band.is_some() {
                return Err(format!("{path}: a line chart is not drawn in a header or a footer"));
            }
            self.draw_line_chart(pdf, el, x, width, may_break, path)
        } else if o.contains_key("donutChart") {
            if self.band.is_some() {
                return Err(format!("{path}: a donut chart is not drawn in a header or a footer"));
            }
            self.draw_donut_chart(pdf, el, x, width, may_break, path)
        } else if o.contains_key("table") {
            if self.band.is_some() {
                return Err(format!("{path}: a table is not drawn in a header or a footer"));
            }
            self.draw_table(pdf, el, x, width, may_break, path)
        } else if o.contains_key("columns") {
            if !may_break && !path.starts_with("header") && !path.starts_with("footer") {
                return Err(format!("{path}: no columns in a column"));
            }
            self.draw_columns(pdf, el, x, width, path)
        } else if o.contains_key("pageBreak") {
            if !may_break {
                return Err(format!("{path}: a page break is not in a column"));
            }
            // The page's size and orientation from this page on, when given
            if let Some(page) = o.get("page") {
                if page.get("margins").is_some() {
                    return Err(format!(
                        "{path}.page: a page break's page has a size and an orientation; the margins are the document's"
                    ));
                }
                self.page_size = page_size(page).map_err(|e| format!("{path}.{e}"))?;
                if self.at_top && !self.dry {
                    // The page begun and still empty takes the new size
                    let index = self.page.expect("a page");
                    let parent = self.pages[index].struct_parent;
                    self.pages[index] = Page::new(self.page_size.0, self.page_size.1)?;
                    self.pages[index].struct_parent = parent;
                    return Ok(());
                }
            }
            if !self.at_top {
                self.new_page();
            }
            Ok(())
        } else if let Some(text) = o.get("markdown") {
            let text = text.as_str().ok_or_else(|| format!("{path}: markdown is a string"))?;
            let blocks = MarkdownParser::new().parse(text);
            self.draw_markdown(pdf, &blocks, x, width, may_break, &format!("{path}.markdown"))
        } else {
            match PRO_ELEMENTS.iter().find(|(k, _)| o.contains_key(*k)) {
                Some((k, why)) => Err(format!("{path}: {k}: {why}")),
                None => Err(format!(
                    "{path}: not an element of the JSON: heading, paragraph, list, table, image, barcode, barChart, lineChart, donutChart, \
                     markdown, pageBreak or columns"
                )),
            }
        }
    }

    /// The height of a column's content, measured, nothing drawn
    fn measure(&mut self, pdf: &mut Pdf, content: &[Value], x: f64, width: f64, path: &str) -> Result<f64, String> {
        let (y, at_top, dry, after) = (self.y, self.at_top, self.dry, self.after);
        self.dry = true;
        self.after = None;
        self.y = 0.0;
        self.at_top = true;
        let mut result = Ok(());
        for (i, el) in content.iter().enumerate() {
            result = self.draw_in_box(pdf, el, x, width, &at(path, "content", i));
            if result.is_err() {
                break;
            }
        }
        let height = self.y;
        self.y = y;
        self.at_top = at_top;
        self.dry = dry;
        self.after = after;
        result.map(|_| height)
    }

    /// A row of columns: each column a width and a
    /// stack; read column by column, each a section; moved to the next page
    /// whole if it does not fit
    fn draw_columns(&mut self, pdf: &mut Pdf, el: &Value, x: f64, width: f64, path: &str) -> Result<(), String> {
        let columns = el["columns"]
            .as_array()
            .filter(|c| c.len() >= 2)
            .ok_or_else(|| format!("{path}: columns are two or more"))?;
        let given: Vec<Option<f64>> = columns.iter().map(|c| c.get("width").and_then(Value::as_f64)).collect();
        let shares: Vec<f64> = if given.iter().all(Option::is_none) {
            vec![1.0; columns.len()]
        } else if given.iter().all(|w| w.is_some_and(|v| v > 0.0)) {
            given.iter().map(|w| w.unwrap()).collect()
        } else {
            return Err(format!("{path}: every column has a width, more than 0, or none has"));
        };
        let gutter = f(self.body.size * 1.5);
        let room = f(width - f(gutter * (columns.len() - 1) as f64));
        let total: f64 = shares.iter().sum();
        let widths: Vec<f64> = shares.iter().map(|s| f(f(room * s) / total)).collect();
        // The first column on the left, or, in a right to left document,
        // on the right; drawn and tagged first either way
        let mut xs = Vec::new();
        let mut cx = x;
        for w in &widths {
            xs.push(if self.rtl_document { f(f(f(x + width) - f(cx - x)) - w) } else { cx });
            cx = f(f(cx + w) + gutter);
        }
        let empty = Vec::new();
        let mut height: f64 = 0.0;
        for (c, column) in columns.iter().enumerate() {
            let content = column.get("content").and_then(Value::as_array).unwrap_or(&empty);
            height = height.max(self.measure(pdf, content, xs[c], widths[c], &at(path, "columns", c))?);
        }
        self.gap(f(self.body.size * 0.75));
        // A header or footer is drawn in its margin, outside the content's
        // room: never moved to another page
        if self.band.is_none() && f(self.y + height) > self.bottom() {
            if height > f(self.bottom() - self.top()) {
                return Err(format!("{path}: a row of columns {height} points tall, taller than a page"));
            }
            if !self.dry {
                self.new_page();
            }
        }
        let start = self.y;
        // The space after the row: the largest of its columns' last
        // elements' spaceAfter, when their styles set one
        let mut after: Option<f64> = None;
        for (c, column) in columns.iter().enumerate() {
            let content = column.get("content").and_then(Value::as_array).unwrap_or(&empty);
            self.y = start;
            self.at_top = true;
            self.after = None;
            // In a header or footer, an artifact, no section: nothing of a
            // band is in the structure
            let tagged = self.band.is_none();
            if tagged {
                self.open_container(pdf, "Sect");
            }
            for (i, e) in content.iter().enumerate() {
                self.draw_in_box(pdf, e, xs[c], widths[c], &at(&at(path, "columns", c), "content", i))?;
            }
            if tagged {
                self.close_container();
            }
            after = match (after, self.after) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
        }
        self.y = f(start + height);
        self.at_top = false;
        self.after = after;
        Ok(())
    }

    /// The header or footer on every page, an artifact, its {page} and
    /// {pages} filled in
    fn draw_band(&mut self, pdf: &mut Pdf, band: &[Value], name: &str, footer: bool) -> Result<(), String> {
        let count = self.pages.len();
        let size = self.page_size;
        self.band = Some(if footer { "footer" } else { "header" });
        self.after = None;
        for n in 0..count {
            if footer && self.foot_page == Some(n) {
                continue;
            }
            // Each page's own size: a page break may change it
            self.page_size = (self.pages[n].width, self.pages[n].height);
            let (x, width) = (self.left(), self.width());
            let filled: Vec<Value> = band.iter().map(|e| fill_numbers(e, n + 1, count)).collect();
            let height = self.measure(pdf, &filled, x, width, name)?;
            let y = if footer {
                f(self.bottom() + f(f(self.margins[2] - height) / 2.0))
            } else {
                f(f(self.margins[0] - height) / 2.0)
            };
            self.page = Some(n);
            self.y = y;
            self.at_top = true;
            // A link of the band is the document's, not of the list or
            // table the page began in
            self.pages[n].struct_parent = None;
            Self::p(pdf, &mut self.pages, self.page).add_artifact_bmc();
            for (i, e) in filled.iter().enumerate() {
                self.draw_in_box(pdf, e, x, width, &at(name, "", i))?;
            }
            Self::p(pdf, &mut self.pages, self.page).add_emc();
        }
        self.band = None;
        self.page_size = size;
        Ok(())
    }
}

/// Text of a script whose letters a text engine
/// must shape (Devanagari to Sinhala, Lao, Myanmar, Khmer), which needs a
/// shaper such as HarfBuzz that this engine has not yet: refused rather than drawn
/// with its letters apart
fn refuse_unshaped(text: &str, path: &str) -> Result<(), String> {
    // Each of these scripts is at U+0900 or past it, three bytes or four in
    // UTF-8, whose first byte is 0xE0 or more: text without such a byte has
    // none, and its characters need not be read one by one (23 December
    // 2026: the check took 4% of the report's time in WebAssembly)
    if !text.bytes().any(|b| b >= 0xE0) {
        return Ok(());
    }
    let needs = text.chars().map(|c| c as u32).any(|r| {
        (0x0900..=0x0DFF).contains(&r)
            || (0x0E80..=0x0EFF).contains(&r)
            || (0x1000..=0x109F).contains(&r)
            || (0x1780..=0x17FF).contains(&r)
            || (0x19E0..=0x19FF).contains(&r)
            || (0xA8E0..=0xA8FF).contains(&r)
            || (0xA9E0..=0xA9FF).contains(&r)
            || (0xAA60..=0xAA7F).contains(&r)
            || (0x111E0..=0x111FF).contains(&r)
    });
    if needs {
        return Err(format!(
            "{path}: text of a script that needs shaping (Hindi, Bengali, Tamil, Khmer, Burmese and others) is not drawn yet"
        ));
    }
    Ok(())
}

/// The runs of Markdown's inline text: bold, italic, code in Cascadia Mono,
/// links
fn markdown_runs(text: &str) -> Vec<Value> {
    markup_runs(text)
        .into_iter()
        .filter(|r| !r.text.is_empty())
        .map(|r| {
            let mut run = Map::new();
            run.insert("text".into(), Value::String(r.text));
            if r.bold {
                run.insert("bold".into(), Value::Bool(true));
            }
            if r.italic {
                run.insert("italic".into(), Value::Bool(true));
            }
            if r.code {
                run.insert("font".into(), Value::String("Cascadia Mono".into()));
            }
            if r.strike {
                run.insert("strikethrough".into(), Value::Bool(true));
            }
            if !r.link.is_empty() {
                run.insert("link".into(), Value::String(r.link));
            }
            Value::Object(run)
        })
        .collect()
}

/// The text of a list item, runs, and its own list: its paragraphs one
/// after another, each on its line; code as it is
fn markdown_item(item: &MarkdownBlock) -> Result<(Value, Option<Value>), String> {
    let mut runs: Vec<Value> = Vec::new();
    let mut sub = None;
    let mut has_text = false;
    // A task's [ ] or [x] is its box, drawn in place of the bullet
    // (task_paths), not text
    for child in &item.children {
        let more = match child.kind {
            MarkdownKind::Paragraph | MarkdownKind::Heading => markdown_runs(&child.text),
            MarkdownKind::Code => vec![serde_json::json!({ "text": child.text.trim_end_matches('\n'), "font": "Cascadia Mono" })],
            MarkdownKind::List => {
                sub = Some(markdown_list_items(child)?);
                continue;
            }
            _ => return Err("a list item holds paragraphs, code and lists, not quotes, tables, rules or images, in PDFjet's Markdown".into()),
        };
        if more.is_empty() {
            continue;
        }
        if has_text && let Some(Value::Object(last)) = runs.last_mut() {
            let t = last["text"].as_str().unwrap_or("").to_string() + "\n";
            last.insert("text".into(), Value::String(t));
        }
        has_text = true;
        runs.extend(more);
    }
    if runs.is_empty() {
        runs.push(serde_json::json!({ "text": " " }));
    }
    Ok((Value::Array(runs), sub))
}

fn markdown_list_items(list: &MarkdownBlock) -> Result<Value, String> {
    let mut items = Vec::new();
    for item in &list.children {
        let (text, sub) = markdown_item(item)?;
        items.push(text);
        if let Some(sub) = sub {
            items.push(sub);
        }
    }
    Ok(Value::Array(items))
}

/// The paths the items of a list of Markdown have in its element of the
/// JSON (markdown_list_items), its tasks', done or not, put in the map, and
/// its sub-lists', numbered or not
fn task_paths(
    list: &MarkdownBlock,
    path: &str,
    tasks: &mut HashMap<String, bool>,
    sub_lists: &mut HashMap<String, bool>,
) {
    let mut i = 0;
    for item in &list.children {
        if item.task != MarkdownTask::None {
            tasks.insert(at(path, "list", i), item.task == MarkdownTask::Done);
        }
        i += 1;
        // An item's list, the last of its children that is one, is the
        // element after it
        if let Some(sub) = item.children.iter().rev().find(|c| c.kind == MarkdownKind::List) {
            sub_lists.insert(at(path, "list", i), sub.ordered);
            task_paths(sub, &at(path, "list", i), tasks, sub_lists);
            i += 1;
        }
    }
}

/// A task's box in place of a list item's bullet:
/// rounded, checked white on green when done, an empty outline when not;
/// its label ☑ or ☐ to a screen reader
#[allow(clippy::too_many_arguments)]
fn draw_task_box(p: &mut PageRef, done: bool, x: f64, width: f64, indent: f64, size: f64, baseline: f64, rtl: bool) {
    let side = f(size * f(0.8));
    let mut left = f(x + f(f(f(indent - f(size * f(0.4))) - side) / 2.0));
    if rtl {
        left = f(f(f(x + width) - f(left - x)) - side);
    }
    let top = f(f(baseline - f(size * f(0.36))) - f(side / 2.0));
    let actual_text = if done { "☑" } else { "☐" };
    p.add_bdc("Lbl", "", actual_text, actual_text);
    p.save_graphics_state();
    let rounded = rounded_box(left, top, side, f(side * f(0.2)));
    if done {
        p.set_brush_color(TASK_CHECK_COLOR);
        p.draw_path(&rounded, "f");
        p.set_pen_color(0xffffff);
        p.set_pen_width(f(side * f(0.14)));
        p.set_line_cap_style(ROUND_CAP);
        p.set_line_join_style(ROUND_JOIN);
        p.move_to(f(left + f(side * f(0.24))), f(top + f(side * f(0.52))));
        p.line_to(f(left + f(side * f(0.43))), f(top + f(side * f(0.7))));
        p.line_to(f(left + f(side * f(0.77))), f(top + f(side * f(0.31))));
        p.stroke_path();
    } else {
        p.set_brush_color(0xffffff);
        p.set_pen_color(TASK_BOX_COLOR);
        p.set_pen_width(f(size * f(0.08)));
        p.draw_path(&rounded, "b");
    }
    p.restore_graphics_state();
    p.add_emc();
}

/// The green of a task done, pdfjet.com's Markdown to PDF's
const TASK_CHECK_COLOR: i64 = 0x1a7f37;

/// The element of the JSON a block of Markdown is; None for one that draws
/// nothing
fn markdown_element(block: &MarkdownBlock) -> Result<Option<Value>, String> {
    // A cell of one run of plain text is its string, which cell_text reads
    // as it reads the run: a table of 10,000 rows made an object a cell. Not
    // text that needs shaping, whose refusal names the run
    let cells = |row: &[String]| {
        Value::Array(
            row.iter()
                .map(|c| {
                    let mut r = markdown_runs(c);
                    if r.is_empty() {
                        return Value::String(String::new());
                    }
                    if r.len() == 1
                        && let Value::Object(run) = &mut r[0]
                        && run.len() == 1
                        && run.get("text").and_then(Value::as_str).is_some_and(|t| refuse_unshaped(t, "").is_ok())
                    {
                        return run.remove("text").unwrap();
                    }
                    Value::Array(r)
                })
                .collect(),
        )
    };
    Ok(match block.kind {
        MarkdownKind::Heading => {
            let runs = markdown_runs(&block.text);
            (!runs.is_empty()).then(|| serde_json::json!({ "heading": runs, "level": block.level.clamp(1, 6) }))
        }
        MarkdownKind::Paragraph => {
            let runs = markdown_runs(&block.text);
            (!runs.is_empty()).then(|| serde_json::json!({ "paragraph": runs }))
        }
        MarkdownKind::Code => {
            let code = block.text.trim_end_matches('\n');
            (!code.is_empty()).then(|| serde_json::json!({ "paragraph": code, "font": "Cascadia Mono" }))
        }
        MarkdownKind::List => {
            let mut list = serde_json::json!({ "list": markdown_list_items(block)?, "numbered": block.ordered });
            if block.ordered && block.start != 1 {
                list["start"] = serde_json::json!(block.start.clamp(0, 999_999));
            }
            Some(list)
        }
        MarkdownKind::Table => {
            if block.too_wide {
                return Err(format!("a table of more than {MAX_TABLE_COLUMNS} columns"));
            }
            let Some((header, rows)) = block.rows.split_first() else { return Ok(None) };
            let align = |a: &CellAlignment| match a {
                CellAlignment::Right => "right",
                CellAlignment::Center => "center",
                CellAlignment::Left => "left",
            };
            let columns: Vec<Value> =
                block.alignments.iter().map(|a| serde_json::json!({ "align": align(a) })).collect();
            let mut table = Map::new();
            if columns.len() == header.len() {
                table.insert("columns".into(), Value::Array(columns));
            }
            table.insert("header".into(), cells(header));
            table.insert("rows".into(), Value::Array(rows.iter().map(|r| cells(r)).collect()));
            Some(serde_json::json!({ "table": table }))
        }
        MarkdownKind::Image => Some(serde_json::json!({ "image": block.source, "alt": block.text })),
        MarkdownKind::Quote | MarkdownKind::Rule | MarkdownKind::Item => None,
    })
}

/// An image of the natural size fitted to a room: its width, and how far its
/// top is below the room's, so that it is in the middle
fn fitted(nw: f64, nh: f64, width: f64, room: f64) -> (f64, f64) {
    let s = f(width / nw).min(f(room / nh));
    (f(nw * s), f(f(room - f(nh * s)) / 2.0))
}

/// The element with {page} and {pages} of its texts filled in
fn fill_numbers(v: &Value, page: usize, pages: usize) -> Value {
    match v {
        Value::String(s) => {
            Value::String(s.replace("{pages}", &pages.to_string()).replace("{page}", &page.to_string()))
        }
        Value::Array(a) => Value::Array(a.iter().map(|e| fill_numbers(e, page, pages)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, e)| (k.clone(), fill_numbers(e, page, pages))).collect()),
        other => other.clone(),
    }
}

fn page_size(page: &Value) -> Result<(f64, f64), String> {
    // "page": "A4" was read as no page at all, and made Letter
    if !page.is_null() && !page.is_object() {
        return Err(format!("page: {page} is not an object; the size goes in it: \"page\": {{ \"size\": \"A4\" }}"));
    }
    // A size of its own, [width, height] in points: a label, a card
    if let Some(Value::Array(a)) = page.get("size") {
        let size: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
        let [w, h] = size[..] else {
            return Err(format!("page.size: {} is not a name or [width, height] in points", page["size"]));
        };
        if !((3.0..=14400.0).contains(&w) && (3.0..=14400.0).contains(&h)) {
            return Err(format!("page.size: [{w}, {h}]: a page is from 3 to 14400 points wide and high"));
        }
        return orient(page, (w, h));
    }
    let (w, h) = match page.get("size").map(|s| s.as_str().unwrap_or("?")) {
        None | Some("Letter") => LETTER,
        Some("Legal") => (612.0, 1008.0),
        Some("Tabloid") => (792.0, 1224.0),
        Some("A3") => (842.0, 1191.0),
        Some("A4") => (595.0, 842.0),
        Some("A5") => (420.0, 595.0),
        Some(s) => {
            return Err(format!(
                "page.size: {s} is not Letter, Legal, Tabloid, A3, A4, A5 or [width, height] in points"
            ));
        }
    };
    orient(page, (w, h))
}

/// The size as "orientation" says: landscape its longer side across,
/// portrait its longer side up, the size as given without one
fn orient(page: &Value, (w, h): (f64, f64)) -> Result<(f64, f64), String> {
    Ok(match page.get("orientation").and_then(Value::as_str) {
        Some("landscape") => (w.max(h), w.min(h)),
        Some("portrait") => (w.min(h), w.max(h)),
        None => (w, h),
        Some(o) => return Err(format!("page.orientation: {o} is not portrait or landscape")),
    })
}

/// The PDF of PDFjet's JSON, its images given by their ids, or the words of
/// its refusal
/// A part of the document the core does not draw: PDFjet Pro's, such as
/// the "invoice" of an e-invoice. The core gives it the document, the PDF
/// once its pages and attachments are in, before it is completed, and the
/// files given; a top-level key of the document that is neither the core's
/// nor the extension's is refused.
pub struct Extension {
    pub keys: &'static [&'static str],
    pub apply: ExtensionFn,
    /// Before anything is drawn: the document made of the core's elements
    /// alone, Pro's (such as an EPC QR code) turned into them
    pub prepare: Option<PrepareFn>,
    /// The room it draws in at the foot of the last page, such as a Swiss
    /// QR-bill's: a page of its own when the content reaches into it, and
    /// no footer drawn under it
    pub foot: Option<FootFn>,
    /// A document drawn from a design rather than from its content (PDFjet
    /// Pro's templates of PDFjet Forms): its pages placed as Forms places
    /// them, for draw.rs to draw, or None for a document of content
    pub template: Option<TemplateFn>,
    /// The faces the extension carries beyond the core's, by name
    /// (IBMPlexSans-SemiBold), looked for before the core's loader
    pub fonts: Option<FontsFn>,
}

/// The pages of a document made from a design, placed, as draw.rs draws a
/// document of PDFjet Forms ({ pages, images }), with its title and
/// language; None for a document that is not of a design. Its fonts are
/// those of the loader, which it measures with
/// The faces an extension carries, by name
pub type FontsFn = fn(&str) -> Option<Arc<[u8]>>;

pub type TemplateFn =
    fn(doc: &Value, files: &HashMap<String, Vec<u8>>, fonts: FontLoader) -> Result<Option<Placed>, String>;

/// A document made from a design, its pages placed
pub struct Placed {
    pub document: Value,
    pub title: String,
    pub language: String,
}

/// The height, in points from the bottom edge of the page, that the
/// extension draws in at the foot of the last page, and the family of the
/// fonts it draws with; None when the document has nothing there
pub type FootFn = fn(doc: &Value) -> Result<Option<(f64, String)>, String>;

/// Where the extension draws at the foot: the last page, and the regular
/// and bold faces of the family it asked for
pub struct Foot {
    pub page: PageId,
    pub regular: FontId,
    pub bold: FontId,
}

/// What an extension does to the document before it is drawn
pub type PrepareFn = fn(doc: &mut Value, files: &HashMap<String, Vec<u8>>) -> Result<(), String>;

/// What an extension does: the document, the PDF, the files given
pub type ExtensionFn =
    fn(doc: &Value, pdf: &mut Pdf, files: &HashMap<String, Vec<u8>>, foot: Option<&Foot>) -> Result<(), String>;

/// The top-level keys of the document the core draws
const CORE_KEYS: [&str; 11] = [
    "$schema", "title", "language", "ligatures", "kerning", "page", "styles", "header", "footer", "content",
    "attachments",
];

/// The elements of PDFjet Pro, for the words that refuse them without it
/// A table's columns, given for some of its columns only
fn columns_and_header(path: &str, given: usize, n: usize) -> String {
    let column = if given == 1 { "column" } else { "columns" };
    format!("{path}.columns: {given} {column}, and a header of {n}: give one for each column of the header, or none")
}

/// The keys that tell the core's elements
const ELEMENTS: [&str; 12] = [
    "heading", "paragraph", "list", "table", "image", "barcode", "barChart", "lineChart", "donutChart", "markdown",
    "pageBreak", "columns",
];

/// The most bars of a bar chart: a few to compare, not a table's rows
const MAX_BARS: usize = 50;

/// The bar chart of the element, its keys checked
fn bar_chart_of(el: &Value, path: &str) -> Result<BarChart, String> {
    let text = |key: &str| -> Result<String, String> {
        match el.get(key) {
            None => Ok(String::new()),
            Some(v) => v.as_str().map(String::from).ok_or_else(|| format!("{path}.{key}: a string")),
        }
    };
    let title = el["barChart"].as_str().ok_or_else(|| format!("{path}.barChart: the title, a string"))?.to_string();
    let bars = el
        .get("bars")
        .and_then(Value::as_array)
        .filter(|b| !b.is_empty())
        .ok_or_else(|| format!("{path}.bars: the bars, a list of {{ \"name\": \"...\", \"value\": 1.5 }}"))?;
    if bars.len() > MAX_BARS {
        return Err(format!("{path}.bars: {} bars, and a bar chart has {MAX_BARS} at most", bars.len()));
    }
    let (mut names, mut values) = (Vec::new(), Vec::new());
    for (i, bar) in bars.iter().enumerate() {
        let here = format!("{path}.bars[{i}]");
        let name = bar.get("name").and_then(Value::as_str).ok_or_else(|| format!("{here}.name: a string"))?;
        let value = bar
            .get("value")
            .and_then(Value::as_f64)
            .filter(|v| v.abs() < 1e15)
            .ok_or_else(|| format!("{here}.value: a number, less than 10^15"))?;
        names.push(name.to_string());
        values.push(value);
    }
    let highlight = match el.get("highlight") {
        None => Highlight::None,
        Some(Value::String(s)) if s == "lowest" => Highlight::Lowest,
        Some(Value::String(s)) if s == "highest" => Highlight::Highest,
        Some(v) => match v.as_u64().filter(|&i| (i as usize) < bars.len()) {
            Some(i) => Highlight::Index(i as usize),
            None => {
                return Err(format!(
                    "{path}.highlight: \"lowest\", \"highest\", or the index of a bar, from 0 to {}",
                    bars.len() - 1
                ));
            }
        },
    };
    let reference = match el.get("reference") {
        None => None,
        Some(r) => {
            let value = r
                .get("value")
                .and_then(Value::as_f64)
                .filter(|v| (0.0..1e15).contains(v))
                .ok_or_else(|| format!("{path}.reference.value: a number from 0, less than 10^15"))?;
            let label = match r.get("label") {
                None => String::new(),
                Some(l) => l.as_str().ok_or_else(|| format!("{path}.reference.label: a string"))?.to_string(),
            };
            Some((value, label))
        }
    };
    let fraction_digits = match el.get("fractionDigits") {
        None => None,
        Some(v) => Some(
            v.as_u64()
                .filter(|d| *d <= 6)
                .ok_or_else(|| format!("{path}.fractionDigits: the digits after the decimal point, 0 to 6"))?
                as usize,
        ),
    };
    Ok(BarChart {
        title,
        subtitle: text("subtitle")?,
        names,
        values,
        highlight,
        reference,
        fraction_digits,
        alt: text("alt")?,
    })
}

/// The most lines of a line chart, and the most values of a line: a few
/// lines, each labeled at its end, over the categories of a page's width
const MAX_LINES: usize = 10;
const MAX_POINTS: usize = 500;

/// The line chart of the element, its keys checked
fn line_chart_of(el: &Value, path: &str) -> Result<LineChart, String> {
    let text = |key: &str| -> Result<String, String> {
        match el.get(key) {
            None => Ok(String::new()),
            Some(v) => v.as_str().map(String::from).ok_or_else(|| format!("{path}.{key}: a string")),
        }
    };
    let flag = |key: &str| -> Result<bool, String> {
        match el.get(key) {
            None => Ok(false),
            Some(v) => v.as_bool().ok_or_else(|| format!("{path}.{key}: true or false")),
        }
    };
    let number = |v: &Value| v.as_f64().filter(|v| v.abs() < 1e15).map(|v| v as f32);
    let title = el["lineChart"].as_str().ok_or_else(|| format!("{path}.lineChart: the title, a string"))?.to_string();
    let categories = match el.get("categories") {
        None => Vec::new(),
        Some(v) => {
            let list = v.as_array().filter(|c| c.len() <= MAX_POINTS).ok_or_else(|| {
                format!("{path}.categories: the names under the plot, a list of {MAX_POINTS} at most")
            })?;
            let mut names = Vec::with_capacity(list.len());
            for (i, c) in list.iter().enumerate() {
                names.push(c.as_str().ok_or_else(|| format!("{path}.categories[{i}]: a string"))?.to_string());
            }
            names
        }
    };
    let list = el.get("lines").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or_else(|| {
        format!("{path}.lines: the lines, a list of {{ \"name\": \"...\", \"values\": [1.5, 2, null] }}")
    })?;
    if list.len() > MAX_LINES {
        return Err(format!("{path}.lines: {} lines, and a line chart has {MAX_LINES} at most", list.len()));
    }
    let mut lines = Vec::with_capacity(list.len());
    let mut any = false;
    for (i, line) in list.iter().enumerate() {
        let here = format!("{path}.lines[{i}]");
        let name = line.get("name").and_then(Value::as_str).ok_or_else(|| format!("{here}.name: a string"))?;
        let given = line
            .get("values")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty() && v.len() <= MAX_POINTS)
            .ok_or_else(|| format!("{here}.values: 1 to {MAX_POINTS} numbers, null where the line has none"))?;
        if !categories.is_empty() && given.len() > categories.len() {
            return Err(format!(
                "{here}.values: {} values, and {} categories: a value for each category at most",
                given.len(),
                categories.len()
            ));
        }
        let mut values = Vec::with_capacity(given.len());
        for (j, v) in given.iter().enumerate() {
            values.push(match v {
                Value::Null => f32::NAN,
                v => number(v).ok_or_else(|| format!("{here}.values[{j}]: a number, less than 10^15, or null"))?,
            });
        }
        any = any || values.iter().any(|v| v.is_finite());
        lines.push(Line { name: name.to_string(), values });
    }
    if !any {
        return Err(format!("{path}.lines: no values: a line chart has a number to draw at least"));
    }
    let highlight = match el.get("highlight") {
        None => None,
        Some(v) => Some(
            v.as_u64()
                .filter(|&i| (i as usize) < lines.len())
                .ok_or_else(|| format!("{path}.highlight: the index of a line, from 0 to {}", lines.len() - 1))?
                as usize,
        ),
    };
    let y_range = match el.get("yAxisRange") {
        None => None,
        Some(v) => {
            let ends: Option<Vec<f32>> =
                v.as_array().filter(|a| a.len() == 2).map(|a| a.iter().filter_map(number).collect());
            match ends.as_deref() {
                Some(&[lo, hi]) if hi > lo => Some((lo, hi)),
                _ => {
                    return Err(format!(
                        "{path}.yAxisRange: [from, to], two numbers less than 10^15, the second more than the first"
                    ));
                }
            }
        }
    };
    Ok(LineChart {
        title,
        subtitle: text("subtitle")?,
        x_axis_title: text("xAxisTitle")?,
        y_axis_title: text("yAxisTitle")?,
        alt: text("alt")?,
        categories,
        lines,
        highlight,
        markers: flag("markers")?,
        value_labels: flag("valueLabels")?,
        area_filled: flag("areaFilled")?,
        y_range,
    })
}

/// The most slices of a donut chart: shares of a whole that can be told apart
const MAX_SLICES: usize = 20;

/// The donut chart of the element, its keys checked
fn donut_chart_of(el: &Value, path: &str) -> Result<DonutChart, String> {
    let text = |key: &str| -> Result<String, String> {
        match el.get(key) {
            None => Ok(String::new()),
            Some(v) => v.as_str().map(String::from).ok_or_else(|| format!("{path}.{key}: a string")),
        }
    };
    let title = el["donutChart"].as_str().ok_or_else(|| format!("{path}.donutChart: the title, a string"))?.to_string();
    let list = el
        .get("slices")
        .and_then(Value::as_array)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{path}.slices: the slices, a list of {{ \"name\": \"...\", \"value\": 1.5 }}"))?;
    if list.len() > MAX_SLICES {
        return Err(format!("{path}.slices: {} slices, and a donut chart has {MAX_SLICES} at most", list.len()));
    }
    let mut slices = Vec::with_capacity(list.len());
    for (i, slice) in list.iter().enumerate() {
        let here = format!("{path}.slices[{i}]");
        let name = slice.get("name").and_then(Value::as_str).ok_or_else(|| format!("{here}.name: a string"))?;
        let value = slice
            .get("value")
            .and_then(Value::as_f64)
            .filter(|v| (0.0..1e15).contains(v))
            .ok_or_else(|| format!("{here}.value: a number from 0, less than 10^15"))?;
        let color = match slice.get("color") {
            None => None,
            Some(v) => Some(color_of(v).ok_or_else(|| format!("{here}.color: a color as \"#1a2b3c\""))?),
        };
        slices.push(Slice { name: name.to_string(), value: value as f32, color });
    }
    let hole = match el.get("hole") {
        None => 0.6,
        Some(v) => v
            .as_f64()
            .filter(|h| (0.0..=0.9).contains(h))
            .ok_or_else(|| format!("{path}.hole: its share of the circle, from 0, a pie chart, to 0.9"))?
            as f32,
    };
    let legend = match el.get("legend") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| format!("{path}.legend: true or false"))?,
    };
    let chart = DonutChart {
        title,
        subtitle: text("subtitle")?,
        center_text: text("centerText")?,
        alt: text("alt")?,
        slices,
        hole,
        legend,
    };
    if !chart.has_slices() {
        return Err(format!("{path}.slices: no value above 0: a donut chart has one to draw at least"));
    }
    Ok(chart)
}

const PRO_ELEMENTS: [(&str, &str); 1] = [("epcQrCode", "the EPC QR code of a SEPA credit transfer is PDFjet Pro's")];

/// The keys of PDFjet Pro, for the words that refuse them without it
const PRO_KEYS: [(&str, &str); 4] = [
    ("template", "documents from a design of PDFjet Forms are PDFjet Pro's"),
    ("invoice", "e-invoices (ZUGFeRD, Factur-X, XRechnung) are PDFjet Pro's"),
    ("swissQrBill", "the Swiss QR-bill is PDFjet Pro's"),
    ("hyphenation", "hyphenation (English, French, Spanish and German) is PDFjet Pro's"),
];

/// The PDF of a document of PDFjet's JSON, the core's alone: see
/// write_json_with
pub fn write_json(
    data: &[u8],
    images: &HashMap<String, Vec<u8>>,
    files: &HashMap<String, Vec<u8>>,
    fonts: FontLoader,
    user_fonts: &HashMap<String, Arc<[u8]>>,
    options: PdfOptions,
) -> Result<Pieces, String> {
    write_json_with(data, images, files, fonts, user_fonts, options, None)
}

/// The PDF of a document of PDFjet's JSON: `images` and the `files` it
/// attaches by their ids; `fonts` loads the bundled faces by their files'
/// names; `user_fonts` holds the faces of the user's fonts, by
/// user_face_key
/// `extension`, Pro's, for the keys the core does not draw
#[allow(clippy::too_many_arguments)]
pub fn write_json_with(
    data: &[u8],
    images: &HashMap<String, Vec<u8>>,
    files: &HashMap<String, Vec<u8>>,
    fonts: FontLoader,
    user_fonts: &HashMap<String, Arc<[u8]>>,
    mut options: PdfOptions,
    extension: Option<&Extension>,
) -> Result<Pieces, String> {
    let mut doc: Value = serde_json::from_slice(data).map_err(|e| format!("not JSON: {e}"))?;
    // The extension's faces (Pro's): a design's first, the faces of PDFjet
    // Forms it was made with (Plex Sans SemiBold, static, whose widths are
    // not the variable font's at 600); a document of content's after the
    // core's, so that its weights are the core's (13 December 2026)
    let extra = extension.and_then(|e| e.fonts);
    let extra_first = |name: &str| -> Result<Arc<[u8]>, String> {
        if let Some(bytes) = extra.and_then(|f| f(name)) {
            return Ok(bytes);
        }
        fonts(name)
    };
    let core_first =
        |name: &str| -> Result<Arc<[u8]>, String> { fonts(name).or_else(|e| extra.and_then(|f| f(name)).ok_or(e)) };
    let content_fonts: FontLoader = &core_first;
    let fonts: FontLoader = &extra_first;
    if let Some(prepare) = extension.and_then(|e| e.prepare) {
        prepare(&mut doc, files)?;
    }
    // The standard ligatures, fi, fl, ffi, of every font: off unless asked
    // for, in a document of content and in one made from a template
    options.ligatures = match doc.get("ligatures") {
        None => false,
        Some(Value::Bool(on)) => *on,
        Some(_) => return Err("ligatures: true or false".into()),
    };
    // The kerning of the fonts, the pairs as AV and To: off unless asked
    // for, as the ligatures; a report or an invoice reads as well without
    options.kerning = match doc.get("kerning") {
        None => false,
        Some(Value::Bool(on)) => *on,
        Some(_) => return Err("kerning: true or false".into()),
    };
    if let Some(template) = extension.and_then(|e| e.template)
        && let Some(placed) = template(&doc, files, fonts)?
    {
        // As a document of content has them: its title for screen
        // readers, its attachments checked before anything is drawn,
        // and the extension's apply only for a document of its keys
        if placed.title.trim().is_empty() {
            return Err("the document needs its title, for screen readers (PDF/UA)".into());
        }
        let attachments = attachments_of(&doc, files)?;
        options.compliance = Compliance::PdfA3aUa1;
        let too_much = "its pages are more than 64 MB: give its tables fewer rows";
        let mut pdf =
            crate::draw::draw_document(&placed.document, &placed.title, &placed.language, fonts, options, too_much)?;
        for a in &attachments {
            pdf.add_associated_file(&a.name, a.data, &a.media_type, &format!("/{}", a.relationship), &a.description);
        }
        let e = extension.expect("the extension of the template");
        if e.keys.iter().any(|k| doc.get(*k).is_some()) {
            (e.apply)(&doc, &mut pdf, files, None)?;
        }
        return pdf.complete();
    }
    let object = doc.as_object().ok_or("the document is a JSON object")?;
    for key in object.keys() {
        if CORE_KEYS.contains(&key.as_str()) || extension.is_some_and(|e| e.keys.contains(&key.as_str())) {
            continue;
        }
        if let Some((_, why)) = PRO_KEYS.iter().find(|(k, _)| k == key) {
            return Err(format!("{key}: {why}"));
        }
        return Err(format!("{key}: not a key of the document, which has {}", CORE_KEYS[1..].join(", ")));
    }
    let title = doc
        .get("title")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or("the document needs its title, for screen readers (PDF/UA)")?;
    let language = doc
        .get("language")
        .and_then(Value::as_str)
        .filter(|l| !l.is_empty())
        .ok_or("the document needs its language, such as \"en-US\" (PDF/UA)")?;
    if !is_language_tag(language) {
        return Err(format!("language: {} is not a language tag, such as \"en-US\"", quote(language)));
    }
    let content = match doc.get("content") {
        Some(Value::Array(c)) if !c.is_empty() => c,
        Some(Value::Array(_)) | None => return Err("the document needs its content".into()),
        Some(_) => return Err("content: an array of elements, [{ \"paragraph\": \"...\" }], not one element".into()),
    };
    let page = doc.get("page").cloned().unwrap_or(Value::Null);
    let size = page_size(&page)?;
    let margins = match page.get("margins").and_then(Value::as_array) {
        Some(m) if m.len() == 4 && m.iter().all(|v| v.as_f64().is_some_and(|x| x >= 0.0)) => {
            [m[0].as_f64().unwrap(), m[1].as_f64().unwrap(), m[2].as_f64().unwrap(), m[3].as_f64().unwrap()]
        }
        Some(_) => return Err("page.margins: four points, top, right, bottom, left".into()),
        None => [54.0; 4],
    };
    options.compliance = Compliance::PdfA3aUa1;
    let low_memory = options.low_memory_images;
    let mut pdf = Pdf::new(options);
    pdf.set_title(title);
    pdf.set_language(language);
    let styles = doc.get("styles").and_then(Value::as_object).cloned().unwrap_or_default();
    let base = Look {
        family: "Plex Sans".into(),
        size: BODY_SIZE,
        color: TEXT_COLOR,
        bold: false,
        weight: None,
        width: None,
        italic: false,
        link: String::new(),
        language: language.into(),
        strike: false,
    };
    let mut flow = Flow {
        loader: content_fonts,
        images,
        user_fonts,
        faces: HashMap::new(),
        faces_by_bytes: HashMap::new(),
        styles,
        body: base.clone(),
        page_size: size,
        margins,
        pages: Vec::new(),
        page: None,
        y: 0.0,
        at_top: true,
        dry: false,
        containers: Vec::new(),
        rtl_document: matches!(
            language.split('-').next().unwrap_or("").to_ascii_lowercase().as_str(),
            "he" | "iw" | "ar" | "fa" | "ur" | "yi"
        ),
        after: None,
        band: None,
        made: HashMap::new(),
        svg_sizes: HashMap::new(),
        filtered_svgs: HashMap::new(),
        low_memory,
        code_block: false,
        foot_page: None,
        tasks: HashMap::new(),
        sub_lists: HashMap::new(),
    };
    let attachments = attachments_of(&doc, files)?;
    flow.body = flow.style("body", &base)?;
    flow.new_page();
    for (i, el) in content.iter().enumerate() {
        // The width of the page it starts on: a page break may change it
        let (x, width) = (flow.left(), flow.width());
        flow.draw_element(&mut pdf, el, x, width, true, &at("", "content", i)[1..])?;
    }
    let active = extension.filter(|e| e.keys.iter().any(|k| object.contains_key(*k)));
    // The room the extension draws in at the foot of the last page: a page
    // of its own when the content reaches into it
    let mut foot_faces = None;
    if let Some((height, family)) = match active.and_then(|e| e.foot) {
        Some(foot) => foot(&doc)?,
        None => None,
    } {
        if !flow.at_top && f(flow.y) > f(flow.page_size.1 - height) {
            flow.new_page();
        }
        flow.foot_page = flow.page;
        let look = Look { family, bold: false, ..base.clone() };
        let regular = flow.face(&mut pdf, &look)?;
        let bold = flow.face(&mut pdf, &Look { bold: true, ..look })?;
        foot_faces = Some((regular, bold));
    }
    for (name, footer) in [("header", false), ("footer", true)] {
        if let Some(band) = doc.get(name).and_then(Value::as_array) {
            let band = band.clone();
            flow.draw_band(&mut pdf, &band, name, footer)?;
        }
    }
    let mut last = None;
    for page in std::mem::take(&mut flow.pages) {
        last = Some(pdf.add_page(page));
    }
    for a in &attachments {
        // The relationship a PDF name, its slash written with it
        pdf.add_associated_file(&a.name, a.data, &a.media_type, &format!("/{}", a.relationship), &a.description);
    }
    if let Some(e) = active {
        let foot = foot_faces.map(|(regular, bold)| Foot { page: last.expect("a page"), regular, bold });
        (e.apply)(&doc, &mut pdf, files, foot.as_ref())?;
    }
    pdf.complete()
}

/// A file the document carries (PDF/A-3's associated files): its name, its
/// bytes, its media type, how it relates to the document and what it is
struct Attachment<'a> {
    name: String,
    data: &'a [u8],
    media_type: String,
    relationship: String,
    description: String,
}

/// The media type of a file by the extension of its name, for an attachment
/// that does not give one
fn media_type_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "xml" => "text/xml",
        "csv" => "text/csv",
        "txt" => "text/plain",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "html" | "htm" => "text/html",
        "md" => "text/markdown",
        "zip" => "application/zip",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        _ => "application/octet-stream",
    }
}

/// The attachments of the document, checked before anything is drawn: each
/// of a file given, a name of its own, a relationship of PDF/A-3's
fn attachments_of<'a>(doc: &Value, files: &'a HashMap<String, Vec<u8>>) -> Result<Vec<Attachment<'a>>, String> {
    let Some(list) = doc.get("attachments") else { return Ok(Vec::new()) };
    let list = list.as_array().ok_or("attachments: a list of the files the document carries")?;
    let mut out: Vec<Attachment> = Vec::new();
    for (i, a) in list.iter().enumerate() {
        let here = format!("attachments[{i}]");
        let id = a
            .get("file")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{here}: an attachment needs its file, the id of its bytes"))?;
        let data = files.get(id).ok_or_else(|| format!("{here}: no file \"{id}\" was given"))?;
        let name = a
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.trim().is_empty())
            .ok_or_else(|| format!("{here}: an attachment needs its name, such as \"invoice.xml\""))?;
        if out.iter().any(|o| o.name == name) {
            return Err(format!("{here}: a second attachment named \"{name}\""));
        }
        let relationship = match a.get("relationship").map(|r| r.as_str().unwrap_or("?")) {
            None => "Unspecified",
            Some(r @ ("Source" | "Data" | "Alternative" | "Supplement" | "Unspecified")) => r,
            Some(r) => {
                return Err(format!(
                    "{here}: the relationship is Source, Data, Alternative, Supplement or Unspecified, not {r}"
                ));
            }
        };
        let media_type = match a.get("mediaType") {
            None => media_type_of(name).to_string(),
            Some(m) => m
                .as_str()
                .filter(|m| m.contains('/') && !m.contains(char::is_whitespace))
                .ok_or_else(|| format!("{here}: a media type such as \"text/xml\""))?
                .to_string(),
        };
        let description = match a.get("description") {
            None => name.to_string(),
            Some(d) => d.as_str().ok_or_else(|| format!("{here}: a description is text"))?.to_string(),
        };
        out.push(Attachment {
            name: name.to_string(),
            data,
            media_type,
            relationship: relationship.to_string(),
            description,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod page_size_tests {
    use super::page_size;
    use serde_json::json;

    #[test]
    fn sizes_by_name_and_in_points() {
        assert_eq!(page_size(&json!({ "size": "A4" })), Ok((595.0, 842.0)));
        assert_eq!(page_size(&json!({ "size": "A4", "orientation": "landscape" })), Ok((842.0, 595.0)));
        assert_eq!(page_size(&json!({ "size": [288, 432] })), Ok((288.0, 432.0)));
        assert_eq!(page_size(&json!({ "size": [432, 288] })), Ok((432.0, 288.0)));
        assert_eq!(page_size(&json!({ "size": [288, 432], "orientation": "landscape" })), Ok((432.0, 288.0)));
        assert_eq!(page_size(&json!({ "size": [432, 288], "orientation": "portrait" })), Ok((288.0, 432.0)));
    }

    #[test]
    fn sizes_refused() {
        assert!(page_size(&json!({ "size": [288] })).unwrap_err().contains("[width, height]"));
        assert!(page_size(&json!({ "size": [288, "432"] })).is_err());
        assert!(page_size(&json!({ "size": [2, 432] })).unwrap_err().contains("3 to 14400"));
        assert!(page_size(&json!({ "size": "B5" })).unwrap_err().contains("[width, height]"));
    }
}
