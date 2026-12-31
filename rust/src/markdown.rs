//! Markdown drawn on as many pages as it takes: headings tagged H1 to H6
//! and kept with what follows them, paragraphs of inline Markdown, code on
//! a shaded background split over pages, quotes with a bar beside them,
//! lists and task lists, rules, tables of automatic widths fitted to the
//! page, and an image alone in its paragraph; sizes and places computed in
//! float32, so the same text always gives the same bytes. Its images are
//! the SVG files it is given by their names (set_images), as pdfjet.com's
//! Markdown to PDF has the SVGs pasted in the text; any other image, one it
//! is not given, is drawn as its text. An SVG's text is in the regular
//! font, and its bold text in the bold one.
//!
//! Its pages are detached (Page::new): the caller draws on them after (a
//! footer of "n of N") and adds them to the PDF in order (Pdf::add_page). A
//! page draws with the id it gets then.

use std::collections::HashMap;

use crate::font::{Font, FontId, f, runes_of};
use crate::line_breaking::{saturating_int, split_on_whitespace};
use crate::markdown_parser::{
    MAX_TABLE_CELLS, MAX_TABLE_COLUMNS, MarkdownBlock, MarkdownKind, MarkdownParser, MarkdownTask, table_cells,
};
use crate::markup::{Markup, SizedFont, trim_ascii_space as trim_space};
use crate::page::{
    BUTT, Page, PageRef, Point, ROUND_CAP, ROUND_JOIN, TRANSPARENT, color_to_rgb, control_point_c, point,
};
use crate::paragraph::Paragraph;
use crate::pdf::{ElemId, Pdf};
use crate::svg_image::SvgImage;
use crate::table::{Cell, Side, Table};
use crate::text_frame::TextFrame;
use crate::text_line::TextLine;

const HEADING_SIZES: [f64; 6] = [2.0, 1.6, 1.3, 1.15, 1.0, 0.9];
pub(crate) const CODE_BACKGROUND: i64 = 0xf3f5f8;
const RULE_COLOR: i64 = 0xc8ccd2;
pub(crate) const QUOTE_BAR_COLOR: i64 = 0xb0b6bf;
const TABLE_HEADER_BACKGROUND: i64 = 0xeef0f3;
pub(crate) const TASK_BOX_COLOR: i64 = 0x8c959f;
const MIN_WIDTH: f64 = 10.0;
const CHECK_MARK: &str = "✓";
const WHITE: i64 = 0xffffff;

/// A detached page of `pages` and what it draws with, by the id it gets
/// when the pages are added to the PDF in order after its own
pub fn detached<'a>(pdf: &'a mut Pdf, pages: &'a mut [Page], index: usize) -> PageRef<'a> {
    let id = pdf.pages.len() + index;
    PageRef { id, page: &mut pages[index], core: &mut pdf.core, fonts: &pdf.fonts }
}

/// A line, its color and width, a decoration
pub(crate) fn draw_line_shape(p: &mut PageRef, x1: f64, y1: f64, x2: f64, y2: f64, color: i64, width: f64) {
    p.add_artifact_bmc();
    p.save_graphics_state();
    p.set_pen_color_rgb(color_to_rgb(color));
    p.set_pen_width(width);
    p.set_line_cap_style(BUTT);
    p.set_stroke_dash_pattern("[] 0");
    p.draw_line(f(x1), f(y1), f(x2), f(y2));
    p.restore_graphics_state();
    p.add_emc();
}

/// A rectangle, filled, with no border, a decoration
pub(crate) fn fill_rect(p: &mut PageRef, x: f64, y: f64, w: f64, h: f64, color: i64) {
    p.add_artifact_bmc();
    p.save_graphics_state();
    p.set_brush_color_rgb(color_to_rgb(color));
    p.move_to(x, y);
    p.line_to(f(x + w), y);
    p.line_to(f(x + w), f(y + h));
    p.line_to(x, f(y + h));
    p.line_to(x, y);
    p.fill_path();
    p.restore_graphics_state();
    p.add_emc();
}

fn draw_quote_bar(p: &mut PageRef, x: f64, top: f64, to: f64) {
    if to > top {
        draw_line_shape(p, x, top, x, to, QUOTE_BAR_COLOR, 2.0);
    }
}

/// filepath.Base: the last element of the path
fn base_name(path: &str) -> String {
    let p = path.trim_end_matches('/');
    if p.is_empty() {
        return if path.is_empty() { ".".into() } else { "/".into() };
    }
    p.rsplit('/').next().unwrap_or(p).to_string()
}

/// A block known by where it is: the blocks are not changed while drawn
fn id_of(block: &MarkdownBlock) -> usize {
    block as *const MarkdownBlock as usize
}

struct ImageOf {
    svg: Option<SvgImage>,
    height: f64,
    failed: bool,
    svg_alt: String,
}

pub struct Markdown {
    markup: Markup,
    regular: SizedFont,
    bold: SizedFont,
    italic: SizedFont,
    bold_italic: SizedFont,
    code: SizedFont,
    heading_font: SizedFont,
    heading_color: i64,
    full_width_tables: bool,
    check_color: i64,
    margin_left: f64,
    margin_top: f64,
    margin_right: f64,
    margin_bottom: f64,
    images: Option<HashMap<String, Vec<u8>>>,

    pages: Vec<Page>,
    page_size: (f64, f64),
    page: Option<usize>,
    y: f64,
    bottom: f64,
    at_top: bool,
    heading_level: i64,
    containers: Vec<ElemId>,
    quote_bars: Vec<[f64; 2]>,
    allow_split: bool,
    tables: HashMap<usize, Table>,
    images_of: HashMap<usize, ImageOf>,
    keeps: HashMap<(usize, u64, bool), f64>,
    /// The heights of paragraphs laid out to be measured, by block, width and
    /// the height of the page's room: a paragraph next to a table was laid
    /// out up to three times
    paragraph_heights: HashMap<(usize, u64, u64), f64>,
}

impl Markdown {
    pub fn new(
        fonts: &[Font],
        regular: FontId,
        bold: FontId,
        italic: FontId,
        bold_italic: FontId,
        code: FontId,
    ) -> Markdown {
        let s = |id| SizedFont::of(fonts, id);
        let (regular, bold, italic, bold_italic, code) = (s(regular), s(bold), s(italic), s(bold_italic), s(code));
        Markdown {
            markup: Markup::new(regular, bold, italic, bold_italic, code),
            regular,
            bold,
            italic,
            bold_italic,
            code,
            heading_font: bold,
            heading_color: TRANSPARENT,
            full_width_tables: false,
            check_color: 0x1a7f37,
            margin_left: 72.0,
            margin_top: 72.0,
            margin_right: 72.0,
            margin_bottom: 72.0,
            images: None,
            pages: Vec::new(),
            page_size: (612.0, 792.0),
            page: None,
            y: 0.0,
            bottom: 0.0,
            at_top: false,
            heading_level: 0,
            containers: Vec::new(),
            quote_bars: Vec::new(),
            allow_split: false,
            tables: HashMap::new(),
            images_of: HashMap::new(),
            keeps: HashMap::new(),
            paragraph_heights: HashMap::new(),
        }
    }

    pub fn set_heading_color(&mut self, heading_color: i64) {
        self.heading_color = heading_color;
    }

    pub fn set_link_color(&mut self, link_color: i64) {
        self.markup.set_link_color(link_color);
    }

    pub fn set_check_color(&mut self, check_color: i64) {
        if check_color != TRANSPARENT {
            self.check_color = check_color;
        }
    }

    /// setImages: the SVG files of the images, by their names, as an image
    /// directory of them (SetImageDirectory)
    pub fn set_images(&mut self, images: HashMap<String, Vec<u8>>) {
        self.images = Some(images);
    }

    fn size(&self) -> f64 {
        self.regular.size
    }

    /// The size times the factor, in float32
    fn sz(&self, k: f64) -> f64 {
        f(self.size() * f(k))
    }

    /// DrawOnPages: the Markdown on as many detached pages as it takes, of
    /// the size; the pages, and where the text ends on the last
    pub fn draw_on_pages(&mut self, pdf: &mut Pdf, text: &str, page_size: (f64, f64)) -> (Vec<Page>, (f64, f64)) {
        self.pages = Vec::new();
        self.page_size = page_size;
        self.page = None;
        self.heading_level = 0;
        self.containers.clear();
        self.quote_bars.clear();
        self.tables.clear();
        self.images_of.clear();
        self.keeps.clear();
        self.paragraph_heights.clear();
        let blocks = MarkdownParser::new().parse(text);
        let width = f(f(page_size.0 - self.margin_left) - self.margin_right);
        let (cells, too_wide) = table_cells(&blocks);
        let end = (f(self.margin_left + width), self.margin_top);
        if too_wide {
            pdf.fail(&format!(
                "A table of the Markdown has more than {MAX_TABLE_COLUMNS} columns, more than a page can show."
            ));
            return (std::mem::take(&mut self.pages), end);
        }
        if cells > MAX_TABLE_CELLS {
            pdf.fail(&format!("The tables of the Markdown have more than {MAX_TABLE_CELLS} cells: draw a table that large with BigTable."));
            return (std::mem::take(&mut self.pages), end);
        }
        if !blocks.is_empty() {
            self.new_page(pdf);
            let x = self.margin_left;
            self.draw_blocks(pdf, &blocks, x, width, false);
            self.finish_quote_bars(pdf);
        }
        let y = if self.page.is_none() { self.margin_top } else { self.y };
        (std::mem::take(&mut self.pages), (f(self.margin_left + width), y))
    }

    /// The page being drawn on
    fn p<'a>(pdf: &'a mut Pdf, pages: &'a mut [Page], page: Option<usize>) -> PageRef<'a> {
        detached(pdf, pages, page.expect("a page"))
    }

    fn new_page(&mut self, pdf: &mut Pdf) {
        if let Some(left) = self.page {
            self.finish_quote_bars(pdf);
            // The page left behind is in no container any more: what is drawn on it
            // afterwards, such as a footer, is not a kid of a list or a quote that
            // goes on (PDF/UA-1, 7.2-19)
            self.pages[left].struct_parent = None;
        }
        self.pages.push(Page::new(self.page_size.0, self.page_size.1).expect("a page size of Markdown's"));
        let index = self.pages.len() - 1;
        self.page = Some(index);
        self.y = self.margin_top;
        self.bottom = f(self.page_size.1 - self.margin_bottom);
        self.at_top = true;
        self.pages[index].struct_parent = self.containers.last().copied();
        for bar in &mut self.quote_bars {
            bar[1] = self.y;
        }
    }

    fn ensure(&mut self, pdf: &mut Pdf, height: f64) {
        if !self.at_top && f(self.y + height) > self.bottom {
            self.new_page(pdf);
        }
    }

    fn gap(&mut self, space: f64) {
        if !self.at_top {
            self.y = f(self.y + space);
        }
    }

    fn open_container(&mut self, pdf: &mut Pdf, structure: &str) {
        let mut p = Self::p(pdf, &mut self.pages, self.page);
        let parent = p.page.struct_parent;
        if let Some(element) = p.add_struct_element(parent, structure, "", true) {
            self.containers.push(element);
            p.page.struct_parent = Some(element);
        }
    }

    fn close_container(&mut self) {
        let index = self.page.expect("a page");
        if self.pages[index].struct_parent.is_some() && !self.containers.is_empty() {
            self.containers.pop();
            self.pages[index].struct_parent = self.containers.last().copied();
        }
    }

    fn finish_quote_bars(&mut self, pdf: &mut Pdf) {
        let bars = self.quote_bars.clone();
        let y = self.y;
        let mut p = Self::p(pdf, &mut self.pages, self.page);
        for bar in bars {
            draw_quote_bar(&mut p, bar[0], bar[1], y);
        }
    }

    fn draw_blocks(&mut self, pdf: &mut Pdf, blocks: &[MarkdownBlock], x: f64, width: f64, tight: bool) {
        for (i, block) in blocks.iter().enumerate() {
            match block.kind {
                MarkdownKind::Heading => {
                    if trim_space(&block.text).is_empty() {
                        continue;
                    }
                    let keep = self.heading_keep(pdf, blocks, i, width, tight);
                    self.draw_heading(pdf, block, x, width, keep);
                }
                MarkdownKind::Paragraph => {
                    let gap = if tight { self.sz(0.25) } else { self.sz(0.75) };
                    if i + 1 < blocks.len() && leads_into_table(block, &blocks[i + 1]) {
                        self.keep_with_table(pdf, block, &blocks[i + 1], gap, x, width);
                    }
                    self.gap(gap);
                    let paragraph = self.markup.paragraph(&block.text);
                    self.draw_paragraph(pdf, paragraph, x, width);
                }
                MarkdownKind::Code => self.draw_code(pdf, &block.text, x, width),
                MarkdownKind::Quote => self.draw_quote(pdf, block, x, width),
                MarkdownKind::List => self.draw_list(pdf, block, x, width),
                MarkdownKind::Rule => self.draw_rule(pdf, x, width),
                MarkdownKind::Table => self.draw_table(pdf, block, x, width),
                MarkdownKind::Image => self.draw_image(pdf, block, x, width),
                MarkdownKind::Item => {}
            }
        }
    }

    fn heading_keep(&mut self, pdf: &mut Pdf, blocks: &[MarkdownBlock], i: usize, width: f64, tight: bool) -> f64 {
        let keep = self.keep_height(pdf, blocks, i, width, tight);
        if keep <= f(self.bottom - self.margin_top) {
            return keep;
        }
        let line = pdf.fonts[self.regular.id].get_body_height(self.size());
        let heading = self.heading_height(pdf, &blocks[i], width);
        if i + 1 < blocks.len() && blocks[i + 1].kind == MarkdownKind::Table {
            self.allow_split = true;
            return f(f(heading + self.sz(0.75)) + f(4.0 * line));
        }
        if i + 2 < blocks.len() && self.kept_with_table(pdf, &blocks[i + 1], &blocks[i + 2], width) {
            self.allow_split = true;
            let paragraph = self.paragraph_height(pdf, &blocks[i + 1], width);
            return f(f(f(f(heading + self.paragraph_gap(tight)) + paragraph) + self.sz(0.75)) + f(4.0 * line));
        }
        f(heading + f(2.0 * line))
    }

    fn first_keep(&mut self, pdf: &mut Pdf, blocks: &[MarkdownBlock], width: f64, tight: bool) -> f64 {
        if blocks.is_empty() {
            return pdf.fonts[self.regular.id].get_body_height(self.size());
        }
        let keep = if blocks[0].kind == MarkdownKind::Heading {
            self.heading_keep(pdf, blocks, 0, width, tight)
        } else {
            self.keep_height(pdf, blocks, 0, width, tight)
        };
        keep.min(f(self.bottom - self.margin_top))
    }

    fn key_of(block: &MarkdownBlock, width: f64, tight: bool) -> (usize, u64, bool) {
        (id_of(block), width.to_bits(), tight)
    }

    fn keep_height(&mut self, pdf: &mut Pdf, blocks: &[MarkdownBlock], i: usize, width: f64, tight: bool) -> f64 {
        let block = &blocks[i];
        let line = pdf.fonts[self.regular.id].get_body_height(self.size());
        let room = f(self.bottom - self.margin_top);
        match block.kind {
            MarkdownKind::Heading => {
                if let Some(&known) = self.keeps.get(&Self::key_of(block, width, tight)) {
                    return known;
                }
                let mut end = i + 1;
                while end < blocks.len() && blocks[end].kind == MarkdownKind::Heading {
                    end += 1;
                }
                let mut keep = 0.0;
                if end < blocks.len() {
                    keep = self.keep_height(pdf, blocks, end, width, tight);
                }
                for j in (i..end).rev() {
                    let heading = self.heading_height(pdf, &blocks[j], width);
                    if j + 1 < blocks.len() {
                        let next = &blocks[j + 1];
                        let mut gap = self.sz(0.75);
                        if next.kind == MarkdownKind::Paragraph {
                            gap = self.paragraph_gap(tight);
                        } else if next.kind == MarkdownKind::Heading {
                            gap = self.heading_gap(next);
                        }
                        keep = f(heading + f(gap + keep).max(f(2.0 * line)));
                    } else {
                        keep = f(heading + f(2.0 * line));
                    }
                    self.keeps.insert(Self::key_of(&blocks[j], width, tight), keep);
                }
                keep
            }
            MarkdownKind::Paragraph => {
                if i + 1 < blocks.len() && self.kept_with_table(pdf, block, &blocks[i + 1], width) {
                    let paragraph = self.paragraph_height(pdf, block, width);
                    let table = self.table_height(pdf, &blocks[i + 1], width);
                    let keep = f(f(paragraph + self.sz(0.75)) + table);
                    if keep <= room {
                        return keep;
                    }
                }
                line
            }
            MarkdownKind::Table => {
                let height = self.table_height(pdf, block, width);
                if height <= room { height } else { f(4.0 * line) }
            }
            MarkdownKind::Image => {
                self.image_of(pdf, block, width);
                let image = &self.images_of[&id_of(block)];
                if image.svg.is_none() { line } else { image.height }
            }
            MarkdownKind::Code => {
                if block.text.is_empty() {
                    0.0
                } else {
                    self.code_height(pdf, &block.text, width)
                }
            }
            MarkdownKind::Quote => {
                if block.children.is_empty() {
                    return line;
                }
                let indent = self.indent_within(self.sz(1.2), width);
                self.keep_height(pdf, &block.children, 0, f(width - indent), false)
            }
            MarkdownKind::List => {
                if block.children.is_empty() || block.children[0].children.is_empty() {
                    return line;
                }
                let factor = if block.ordered { f(2.0) } else { f(1.4) };
                let indent = self.indent_within(f(self.size() * factor), width);
                self.keep_height(pdf, &block.children[0].children, 0, f(width - indent), !block.loose)
            }
            _ => line,
        }
    }

    fn paragraph_gap(&self, tight: bool) -> f64 {
        if tight { self.sz(0.25) } else { self.sz(0.75) }
    }

    fn heading_height(&self, pdf: &Pdf, block: &MarkdownBlock, width: f64) -> f64 {
        let mut frame = TextFrame::new(vec![self.heading_paragraph(block)]);
        frame.set_location(0.0, 0.0);
        frame.set_width(width);
        frame.set_height(f(self.bottom - self.margin_top));
        frame.draw_on(&pdf.fonts, None);
        f(frame.get_text_bottom() + self.sz(0.25))
    }

    fn kept_with_table(&mut self, pdf: &mut Pdf, paragraph: &MarkdownBlock, next: &MarkdownBlock, width: f64) -> bool {
        if paragraph.kind != MarkdownKind::Paragraph || next.kind != MarkdownKind::Table {
            return false;
        }
        leads_into_table(paragraph, next)
            || self.paragraph_height(pdf, paragraph, width)
                <= f(f(3.5) * pdf.fonts[self.regular.id].get_body_height(self.size()))
    }

    fn paragraph_height(&mut self, pdf: &Pdf, block: &MarkdownBlock, width: f64) -> f64 {
        let room = f(self.bottom - self.margin_top);
        let key = (id_of(block), width.to_bits(), room.to_bits());
        if let Some(&height) = self.paragraph_heights.get(&key) {
            return height;
        }
        let mut frame = TextFrame::new(vec![self.markup.paragraph(&block.text)]);
        frame.set_location(0.0, 0.0);
        frame.set_width(width);
        frame.set_height(room);
        frame.draw_on(&pdf.fonts, None);
        let height = frame.get_text_bottom();
        self.paragraph_heights.insert(key, height);
        height
    }

    /// codeLines: the lines of the code, each broken where it is wider than
    /// the shaded box, at any character
    fn code_lines(&self, pdf: &Pdf, text: &str, width: f64) -> Vec<String> {
        let code = &pdf.fonts[self.code.id];
        let room = f(width - f(f(2.0 * self.size()) * 0.5));
        let mut lines = Vec::new();
        for line in text.split('\n') {
            let chars = runes_of(line);
            let mut start = 0;
            let mut used = 0.0;
            for i in 0..chars.len() {
                let advance = code.string_width(self.code.size, &chars[i..i + 1]);
                if i > start && f(used + advance) > room {
                    lines.push(crate::markup::str_of(&chars[start..i]));
                    start = i;
                    used = 0.0;
                }
                used = f(used + advance);
            }
            lines.push(crate::markup::str_of(&chars[start..]));
        }
        lines
    }

    fn code_height(&self, pdf: &Pdf, text: &str, width: f64) -> f64 {
        let code = &pdf.fonts[self.code.id];
        let leading = f(code.get_body_height(self.code.size) * f(1.2));
        let count = self.code_lines(pdf, text, width).len().min(3) as f64;
        f(f(count * leading) + f(f(2.0 * self.size()) * 0.5))
    }

    fn draw_paragraph(&mut self, pdf: &mut Pdf, paragraph: Paragraph, x: f64, width: f64) {
        if paragraph.lines.is_empty() {
            return;
        }
        let first = TextFrame::first_row_height(&pdf.fonts, vec![paragraph.clone()], width, None);
        self.ensure(pdf, first);
        let mut frame = TextFrame::new(vec![paragraph]);
        frame.set_location(x, self.y);
        frame.set_width(width);
        frame.set_height(f(self.bottom - self.y));
        {
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            let fonts = p.fonts;
            frame.draw_on(fonts, Some(&mut p));
        }
        while frame.has_more_text() {
            self.new_page(pdf);
            frame.set_location(x, self.y);
            frame.set_height(f(self.bottom - self.y));
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            let fonts = p.fonts;
            frame.draw_on(fonts, Some(&mut p));
        }
        self.y = frame.paragraphs[0].y2;
        self.at_top = false;
    }

    fn draw_heading(&mut self, pdf: &mut Pdf, block: &MarkdownBlock, x: f64, width: f64, keep: f64) {
        let mut paragraph = self.heading_paragraph(block);
        if paragraph.lines.is_empty() {
            return;
        }
        self.gap(self.heading_gap(block));
        self.heading_level = block.level.min(self.heading_level + 1);
        paragraph.set_structure_type(&format!("H{}", self.heading_level));
        self.ensure(pdf, keep);
        self.draw_paragraph(pdf, paragraph, x, width);
        self.y = f(self.y + self.sz(0.25));
    }

    fn heading_gap(&self, block: &MarkdownBlock) -> f64 {
        if block.level <= 2 { self.sz(1.4) } else { self.sz(1.1) }
    }

    fn heading_paragraph(&self, block: &MarkdownBlock) -> Paragraph {
        let font_size = f(self.size() * f(HEADING_SIZES[(block.level - 1) as usize]));
        let mut paragraph = self.markup.paragraph(&block.text);
        for line in &mut paragraph.lines {
            if line.font == self.regular.id {
                line.set_font(self.heading_font.id);
            } else if line.font == self.italic.id {
                line.set_font(self.bold_italic.id);
            }
            line.set_font_size(font_size);
            if line.uri.is_empty() {
                line.set_text_color(self.heading_color);
            }
        }
        paragraph
    }

    fn draw_code(&mut self, pdf: &mut Pdf, text: &str, x: f64, width: f64) {
        if text.is_empty() {
            return; // An empty block of code has nothing to tag, and no background
        }
        let code = self.code;
        self.gap(self.sz(0.75));
        let padding = self.sz(0.5);
        let (body, ascent) = {
            let font = &pdf.fonts[code.id];
            (font.get_body_height(code.size), font.get_ascent(code.size))
        };
        let leading = f(body * f(1.2));
        let lines = self.code_lines(pdf, text, width);
        let height = self.code_height(pdf, text, width);
        self.ensure(pdf, height);
        self.open_container(pdf, "P");
        self.open_container(pdf, "Code");
        let mut i = 0;
        while i < lines.len() {
            let mut fit = (lines.len() - i) as i64; // Lines of no height all fit
            if leading > 0.0 {
                fit = saturating_int(f(f(f(self.bottom - self.y) - f(2.0 * padding)) / leading)).max(1);
            }
            let count = (fit as usize).min(lines.len() - i);
            let y = self.y;
            {
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                fill_rect(&mut p, x, y, width, f(f(count as f64 * leading) + f(2.0 * padding)), CODE_BACKGROUND);
                let mut baseline = f(f(f(y + padding) + ascent) + f(f(leading - body) / 2.0));
                for _ in 0..count {
                    if !trim_space(&lines[i]).is_empty() {
                        let mut line = TextLine::new(code.id, code.size, &lines[i]);
                        line.structure_type = "Span".into();
                        line.set_location(f(x + padding), baseline);
                        line.draw_on(&mut p);
                    }
                    baseline = f(baseline + leading);
                    i += 1;
                }
            }
            self.y = f(self.y + f(f(count as f64 * leading) + f(2.0 * padding)));
            self.at_top = false;
            if i < lines.len() {
                self.new_page(pdf);
            }
        }
        self.close_container();
        self.close_container();
    }

    fn draw_quote(&mut self, pdf: &mut Pdf, block: &MarkdownBlock, x: f64, width: f64) {
        self.gap(self.sz(0.75));
        let indent = self.indent_within(self.sz(1.2), width);
        let keep = self.first_keep(pdf, &block.children, f(width - indent), false);
        self.ensure(pdf, keep);
        self.quote_bars.push([f(x + 2.0), self.y]);
        self.open_container(pdf, "BlockQuote");
        let top = self.at_top;
        self.at_top = true; // The first block of the quote starts where the bar does.
        self.draw_blocks(pdf, &block.children, f(x + indent), f(width - indent), false);
        self.at_top = top && self.at_top;
        self.close_container();
        let bar = self.quote_bars.pop().expect("the quote's bar");
        let y = self.y;
        let mut p = Self::p(pdf, &mut self.pages, self.page);
        draw_quote_bar(&mut p, bar[0], bar[1], y);
    }

    fn indent_within(&self, indent: f64, width: f64) -> f64 {
        indent.min(f(width - f(MIN_WIDTH * self.size()))).max(0.0)
    }

    fn draw_list(&mut self, pdf: &mut Pdf, list: &MarkdownBlock, x: f64, width: f64) {
        let regular = self.regular;
        self.gap(self.sz(0.75));
        let mut indent = if list.ordered { f(self.size() * 2.0) } else { self.sz(1.4) };
        indent = self.indent_within(indent, width);
        self.open_container(pdf, "L");
        for (k, (item, number)) in list.children.iter().zip(list.start..).enumerate() {
            if k > 0 {
                self.gap(if list.loose { self.sz(0.5) } else { self.sz(0.2) });
            }
            let keep = self.first_keep(pdf, &item.children, f(width - indent), !list.loose);
            self.ensure(pdf, keep);
            self.open_container(pdf, "LI");
            if item.task != MarkdownTask::None {
                self.draw_task_box(pdf, item.task == MarkdownTask::Done, x, indent);
            } else {
                let label = if list.ordered { format!("{number}.") } else { "•".to_string() };
                let mut text = TextLine::new(regular.id, regular.size, &label);
                text.structure_type = "Lbl".into();
                let mut label_x = f(x + self.sz(0.3));
                if list.ordered {
                    label_x = f(f(f(x + indent) - self.sz(0.4)) - text.get_width(&pdf.fonts));
                }
                let baseline = f(self.y + pdf.fonts[regular.id].get_ascent(self.size()));
                text.set_location(label_x, baseline);
                let mut p = Self::p(pdf, &mut self.pages, self.page);
                text.draw_on(&mut p);
            }
            self.open_container(pdf, "LBody");
            self.at_top = true; // The first block of the item is on the line of its label.
            self.draw_blocks(pdf, &item.children, f(x + indent), f(width - indent), !list.loose);
            if self.at_top {
                self.y = f(self.y + pdf.fonts[regular.id].get_body_height(self.size()));
            }
            self.at_top = false;
            self.close_container();
            self.close_container();
        }
        self.close_container();
    }

    fn draw_task_box(&mut self, pdf: &mut Pdf, done: bool, x: f64, indent: f64) {
        let size = self.size();
        let side = f(size * f(0.8));
        let left = f(x + f(f(f(indent - f(size * f(0.4))) - side) / 2.0));
        let baseline = f(self.y + pdf.fonts[self.regular.id].get_ascent(size));
        let top = f(f(baseline - f(size * f(0.36))) - f(side / 2.0));
        let actual_text = if done { "☑" } else { "☐" };
        let check_color = self.check_color;
        let mut p = Self::p(pdf, &mut self.pages, self.page);
        p.add_bdc("Lbl", "", actual_text, actual_text);
        p.save_graphics_state();
        let rounded = rounded_box(left, top, side, f(side * f(0.2)));
        if done {
            p.set_brush_color(check_color);
            p.draw_path(&rounded, "f");
            p.set_pen_color(WHITE);
            p.set_pen_width(f(side * f(0.14)));
            p.set_line_cap_style(ROUND_CAP);
            p.set_line_join_style(ROUND_JOIN);
            p.move_to(f(left + f(side * f(0.24))), f(top + f(side * f(0.52))));
            p.line_to(f(left + f(side * f(0.43))), f(top + f(side * f(0.7))));
            p.line_to(f(left + f(side * f(0.77))), f(top + f(side * f(0.31))));
            p.stroke_path();
        } else {
            p.set_brush_color(WHITE);
            p.set_pen_color(TASK_BOX_COLOR);
            p.set_pen_width(f(size * f(0.08)));
            p.draw_path(&rounded, "b");
        }
        p.restore_graphics_state();
        p.add_emc();
    }

    fn draw_rule(&mut self, pdf: &mut Pdf, x: f64, width: f64) {
        self.gap(self.sz(0.75));
        self.ensure(pdf, self.size());
        let middle = f(self.y + self.sz(0.5));
        {
            let mut p = Self::p(pdf, &mut self.pages, self.page);
            draw_line_shape(&mut p, x, middle, f(x + width), middle, RULE_COLOR, 1.0);
        }
        self.y = f(self.y + self.size());
        self.at_top = false;
    }

    fn keep_with_table(
        &mut self,
        pdf: &mut Pdf,
        paragraph: &MarkdownBlock,
        table: &MarkdownBlock,
        gap: f64,
        x: f64,
        width: f64,
    ) {
        if self.at_top || self.allow_split {
            return; // Its table starts under it, after a heading that keeps them
        }
        let room = f(self.bottom - self.margin_top);
        let mut frame = TextFrame::new(vec![self.markup.paragraph(&paragraph.text)]);
        frame.set_location(x, f(self.y + gap));
        frame.set_width(width);
        frame.set_height(room);
        frame.draw_on(&pdf.fonts, None);
        let table_height = self.table_height(pdf, table, width);
        let needed = f(f(f(frame.get_text_bottom() - self.y) + self.sz(0.75)) + table_height);
        if f(self.y + needed) > self.bottom && f(needed - gap) <= room {
            self.new_page(pdf);
        }
    }

    fn draw_table(&mut self, pdf: &mut Pdf, block: &MarkdownBlock, x: f64, width: f64) {
        self.gap(self.sz(0.75));
        let height = self.table_height(pdf, block, width);
        if !self.at_top
            && !self.allow_split
            && f(self.y + height) > self.bottom
            && height <= f(self.bottom - self.margin_top)
        {
            self.new_page(pdf);
        }
        self.allow_split = false;
        let row_height = f(2.0 * pdf.fonts[self.regular.id].get_body_height(self.size()));
        if f(self.y + height) > self.bottom {
            let header = self.tables[&id_of(block)].wrapped_header_height;
            self.ensure(pdf, f(2.0 * row_height).max(f(header + row_height)));
        }
        let before = self.pages.len();
        let index = self.page.expect("a page");
        let table = self.tables.get_mut(&id_of(block)).expect("the table measured");
        table.set_location(x, self.margin_top);
        table.set_first_page_top_margin(self.y);
        table.set_bottom_margin(self.margin_bottom);
        let y = match table.draw_on_pages_from(pdf, &mut self.pages, index, self.page_size) {
            Ok(y) => y,
            Err(e) => {
                pdf.fail(&e);
                self.y
            }
        };
        if self.pages.len() > before {
            let bars = self.quote_bars.clone();
            let (bottom, top) = (self.bottom, self.margin_top);
            for bar in &bars {
                draw_quote_bar(&mut detached(pdf, &mut self.pages, index), bar[0], bar[1], bottom);
                for page in before..self.pages.len() - 1 {
                    draw_quote_bar(&mut detached(pdf, &mut self.pages, page), bar[0], top, bottom);
                }
            }
            let last = self.pages.len() - 1;
            self.page = Some(last);
            self.pages[last].struct_parent = self.containers.last().copied();
            for bar in &mut self.quote_bars {
                bar[1] = top;
            }
        }
        self.y = y;
        self.at_top = false;
    }

    fn table_height(&mut self, pdf: &Pdf, block: &MarkdownBlock, width: f64) -> f64 {
        let id = id_of(block);
        if !self.tables.contains_key(&id) {
            let table = self.make_table(pdf, block, width);
            self.tables.insert(id, table);
        }
        self.tables.get_mut(&id).unwrap().get_total_height(&pdf.fonts)
    }

    fn make_table(&self, pdf: &Pdf, block: &MarkdownBlock, width: f64) -> Table {
        let fonts = &pdf.fonts;
        let regular_ascent = fonts[self.regular.id].get_ascent(self.regular.size);
        let rows: Vec<Vec<Cell>> = block
            .rows
            .iter()
            .enumerate()
            .map(|(r, cells)| {
                cells
                    .iter()
                    .enumerate()
                    .map(|(c, text)| {
                        let font = if r == 0 { self.bold } else { self.cell_font(text) };
                        let plain = self.plain_text(text);
                        let mut cell = Cell::new(font.id, font.size, runes_of(&plain));
                        cell.border_width = 0.5;
                        cell.line_breaks = true; // At its <br>
                        cell.alignment = block.alignments[c];
                        let ascent = fonts[font.id].get_ascent(font.size);
                        cell.set_padding(Side::Top, f(2.0 + f(regular_ascent - ascent).max(0.0)));
                        if r > 0 && plain.starts_with(CHECK_MARK) {
                            cell.set_text_color(self.check_color);
                        }
                        cell
                    })
                    .collect()
            })
            .collect();
        // The width of the longest word of each column, with its padding
        let columns = rows.first().map_or(0, |row| row.len());
        let mut longest = vec![0.0; columns];
        for row in &rows {
            for (i, cell) in row.iter().enumerate().take(columns) {
                let padding = f(cell.padding(Side::Left) + cell.padding(Side::Right));
                for word in split_on_whitespace(&cell.text) {
                    longest[i] = f64::max(longest[i], f(cell.width_of(fonts, &word) + padding));
                }
            }
        }
        let mut table = Table::new(rows);
        table.set_header_row_style(fonts, self.bold.id, 0x000000, TABLE_HEADER_BACKGROUND);
        table.set_cell_border_color(0xc8ccd2);
        table.auto_adjust_column_widths(fonts);
        if table.get_width() > width {
            shrink_columns(&mut table, &longest, width);
        } else if self.full_width_tables {
            table.fit_to_width(width);
        }
        table
    }

    /// cellFont: the font of the cell's text when it is all in one, or regular
    fn cell_font(&self, text: &str) -> SizedFont {
        let mut font: Option<FontId> = None;
        for line in &self.markup.paragraph(text).lines {
            if trim_space(&line.text).is_empty() {
                continue;
            }
            match font {
                None => font = Some(line.font),
                Some(id) if id != line.font => return self.regular,
                _ => {}
            }
        }
        match font {
            Some(id) => [self.regular, self.bold, self.italic, self.bold_italic, self.code]
                .into_iter()
                .find(|s| s.id == id)
                .unwrap_or(self.regular),
            None => self.regular,
        }
    }

    fn alt_text(&self, block: &MarkdownBlock) -> String {
        trim_space(&self.plain_text(&block.text).replace('\n', " ")).to_string()
    }

    /// plainText: the text of the inline Markdown, a line feed for each line
    /// break of it
    fn plain_text(&self, text: &str) -> String {
        let mut buf = String::new();
        let paragraph = self.markup.paragraph(text);
        for (i, line) in paragraph.lines.iter().enumerate() {
            if i > 0 && paragraph.lines[i - 1].line_breaks > 0 {
                // An empty line in the cell for each more <br>
                buf.push_str(&"\n".repeat(paragraph.lines[i - 1].line_breaks as usize));
            } else if i > 0 && !paragraph.joins_previous(i) {
                buf.push(' ');
            }
            buf.push_str(trim_space(&line.text));
        }
        buf
    }

    fn draw_image(&mut self, pdf: &mut Pdf, block: &MarkdownBlock, x: f64, width: f64) {
        self.gap(self.sz(0.75));
        self.image_of(pdf, block, width);
        let id = id_of(block);
        if self.images_of[&id].failed {
            return;
        }
        if self.images_of[&id].svg.is_none() {
            let mut text = self.alt_text(block);
            if text.is_empty() {
                text = block.source.clone();
            }
            let mut paragraph = Paragraph::new();
            paragraph.add(TextLine::new(self.italic.id, self.italic.size, &text));
            self.draw_paragraph(pdf, paragraph, x, width);
            return;
        }
        let height = self.images_of[&id].height;
        self.ensure(pdf, height);
        let y = self.y;
        let (regular, bold) = (self.regular.id, self.bold.id);
        let more =
            crate::svg::MarkdownFonts { italic: self.italic.id, bold_italic: self.bold_italic.id, mono: self.code.id };
        let image = self.images_of.get_mut(&id).unwrap();
        let svg = image.svg.as_mut().unwrap();
        svg.set_location(x, y);
        let language = pdf.language.clone();
        let mut p = detached(pdf, &mut self.pages, self.page.expect("a page"));
        draw_svg_with_text(&mut p, svg, &image.svg_alt, &language, regular, bold, more);
        self.y = f(self.y + height);
        self.at_top = false;
    }

    fn image_of(&mut self, pdf: &mut Pdf, block: &MarkdownBlock, width: f64) {
        let id = id_of(block);
        if self.images_of.contains_key(&id) {
            return;
        }
        let mut image = ImageOf { svg: None, height: 0.0, failed: false, svg_alt: String::new() };
        let Some(data) = self.image_data(&block.source) else {
            self.images_of.insert(id, image);
            return;
        };
        let mut alt = self.alt_text(block);
        if alt.is_empty() {
            alt = base_name(&block.source);
        }
        let mut svg = match read_svg_with_text(&data) {
            Ok(svg) => svg,
            Err(e) => {
                pdf.fail(&format!("The image {} could not be read: {e}", block.source));
                image.failed = true;
                self.images_of.insert(id, image);
                return;
            }
        };
        image.svg_alt = alt;
        let image_width = svg.get_width();
        let image_height = svg.get_height();
        let scale = 1f64.min(f(width / image_width).min(f(f(self.bottom - self.margin_top) / image_height)));
        svg.scale_by(scale);
        image.height = f(image_height * scale);
        image.svg = Some(svg);
        self.images_of.insert(id, image);
    }

    /// imageData: the SVG of the source, a name of the images, as imagePath
    /// finds a file of the image directory: not above it, not absolute, not
    /// a URL; none for none
    fn image_data(&self, source: &str) -> Option<Vec<u8>> {
        let images = self.images.as_ref()?;
        if source.starts_with('/') || source.starts_with('\\') || source.contains(':') || source.contains('\\') {
            return None;
        }
        let parts: Vec<&str> = source.split('/').collect();
        let last = *parts.last().unwrap();
        if last.is_empty() || last == "." {
            return None;
        }
        let mut names = Vec::new();
        for part in parts {
            if part == ".." {
                return None;
            }
            if !part.is_empty() && part != "." {
                names.push(part);
            }
        }
        let name = names.join("/");
        if !name.to_lowercase().ends_with(".svg") {
            return None;
        }
        images.get(&name).cloned()
    }
}

fn leads_into_table(block: &MarkdownBlock, next: &MarkdownBlock) -> bool {
    let text = trim_space(&block.text);
    block.kind == MarkdownKind::Paragraph
        && next.kind == MarkdownKind::Table
        && (text.ends_with(':') || text.ends_with('：'))
}

/// roundedBox: the square of the side with corners of the radius
pub(crate) fn rounded_box(x: f64, y: f64, side: f64, r: f64) -> Vec<Point> {
    let c = f(r * f(0.55228));
    let xs = f(x + side);
    let ys = f(y + side);
    vec![
        point(f(x + r), y),
        point(f(xs - r), y),
        control_point_c(f(f(xs - r) + c), y),
        control_point_c(xs, f(f(y + r) - c)),
        point(xs, f(y + r)),
        point(xs, f(ys - r)),
        control_point_c(xs, f(f(ys - r) + c)),
        control_point_c(f(f(xs - r) + c), ys),
        point(f(xs - r), ys),
        point(f(x + r), ys),
        control_point_c(f(f(x + r) - c), ys),
        control_point_c(x, f(f(ys - r) + c)),
        point(x, f(ys - r)),
        point(x, f(y + r)),
        control_point_c(x, f(f(y + r) - c)),
        control_point_c(f(f(x + r) - c), y),
        point(f(x + r), y),
    ]
}

/// An SVG read with its text, which is drawn as text, not as paths
fn read_svg_with_text(data: &[u8]) -> Result<SvgImage, String> {
    let text = crate::svg_image::decode_svg(data)?;
    SvgImage::new_with_text(&text)
}

/// The SVG drawn with the fonts of its text, in the PDF's language: its
/// italic, bold italic and monospace text in the document's fonts of them;
/// with the fonts given it is never refused
fn draw_svg_with_text(
    p: &mut PageRef,
    svg: &SvgImage,
    alt: &str,
    language: &str,
    regular: FontId,
    bold: FontId,
    more: crate::svg::MarkdownFonts,
) {
    if let Err(e) = crate::svg::draw_svg_in_fonts(p, svg, alt, language, Some(regular), Some(bold), Some(more)) {
        p.core.fail(&e);
    }
}

/// shrinkColumns: a table wider than the width made as wide as it, each
/// column keeping the width of its longest word and giving up a share of the
/// rest of its width by how much of it it has. The columns were all narrowed
/// by the same share, and a column of short text, as a number or a time,
/// beside one of long text was narrowed below its words, one letter a line
/// (the PDF of a script, 11 December 2026). When the longest words take more
/// than the width, the columns are narrowed by the same share, as they were
fn shrink_columns(table: &mut Table, longest: &[f64], width: f64) {
    let columns = longest.len();
    let natural: Vec<f64> = (0..columns).map(|i| table.get_column_width(i)).collect();
    let least: Vec<f64> = (0..columns).map(|i| f64::min(longest[i], natural[i])).collect();
    let (mut natural_sum, mut least_sum) = (0.0, 0.0);
    for i in 0..columns {
        natural_sum = f(natural_sum + natural[i]);
        least_sum = f(least_sum + least[i]);
    }
    if least_sum >= width {
        table.fit_to_width(width);
        return;
    }
    let room = f(width - least_sum);
    let stretch = f(natural_sum - least_sum);
    for i in 0..columns {
        table.set_column_width(i, f(least[i] + f(f(f(natural[i] - least[i]) * room) / stretch)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of three columns of the widths given, each of one cell
    fn table_of(widths: &[f64]) -> Table {
        let mut table = Table::new(vec![widths.iter().map(|_| Cell::new(0, 10.0, runes_of("x"))).collect()]);
        for (i, &w) in widths.iter().enumerate() {
            table.set_column_width(i, w);
        }
        table
    }

    /// Each column keeps its longest word, and the columns of long text give
    /// up the rest by how much of it they have: 20 of 20, 35 of 40 and 120 of
    /// 600 kept, and the 293 left of the 468 shared 5 to 480. When the longest
    /// words take more than the width, each column is narrowed by the same
    /// share, as before
    #[test]
    fn a_narrow_column_of_a_wide_table_keeps_its_words() {
        let mut table = table_of(&[20.0, 40.0, 600.0]);
        shrink_columns(&mut table, &[20.0, 35.0, 120.0], 468.0);
        let widths: Vec<f64> = (0..3).map(|i| table.get_column_width(i)).collect();
        let want = [20.0, 35.0 + 5.0 * 293.0 / 485.0, 120.0 + 480.0 * 293.0 / 485.0];
        for i in 0..3 {
            assert!((widths[i] - want[i]).abs() < 0.001, "column {i}: {} not {}", widths[i], want[i]);
        }
        let mut table = table_of(&[100.0, 300.0]);
        shrink_columns(&mut table, &[90.0, 250.0], 200.0);
        assert!((table.get_column_width(0) - 50.0).abs() < 0.001, "{}", table.get_column_width(0));
        assert!((table.get_column_width(1) - 150.0).abs() < 0.001, "{}", table.get_column_width(1));
    }
}
