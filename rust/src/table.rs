//! A table of cells, laid out and drawn in float32. DrawOn
//! draws one page, and the rows that do not fit are not drawn; DrawOnPages
//! and DrawOnPagesFrom draw on as many detached pages as the table takes,
//! the header again at the top of each, as pdfjet.com's Markdown to PDF
//! draws its tables.

use crate::bidi::reorder_visually_origins;
use crate::font::{Font, FontId, f, string_width_fb};
use crate::line_breaking::cell_lines;
use crate::page::to_utf16_hex;
use crate::page::{Page, PageRef, TRANSPARENT, color_to_rgb};
use crate::pdf::{ElemId, Pdf, link_annotation};
use crate::table_lines::TableLines;

// A piece of a cell's line in one face: the face, its characters, its x,
// the characters of the text they stand for, and where in it they start
type Piece<'a> = (usize, &'a [u32], f64, Vec<u32>, usize);

pub const TOP: i64 = 0x00010000;
pub const BOTTOM: i64 = 0x00020000;
pub const LEFT: i64 = 0x00040000;
pub const RIGHT: i64 = 0x00080000;
pub const ALL: i64 = 0x000f0000;
const CONTINUED: i64 = 0x00400000;
/// A cell of the table's footer rows, the totals: a table with such rows
/// tags its rows in THead, TBody and TFoot (PDF 32000-1, 14.8.4.3.3), and
/// one without, its TRs under the Table
pub const FOOTER: i64 = 0x00800000;

fn fit_tolerance() -> f64 {
    f(0.01)
}

/// A face of a cell of runs: its font, its text color, the link of its
/// text and its language, "" for none and for the document's
#[derive(Clone)]
pub struct CellFace {
    pub font: FontId,
    pub color: i64,
    pub uri: String,
    pub language: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum CellAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone)]
pub struct Cell {
    pub text: Vec<u32>,
    pub has_text: bool,
    pub font: FontId,
    pub fallback_font: FontId,
    pub font_size: f64,
    pub width: f64,
    paddings: [i64; 4],
    pub background_color: i64,
    pub text_color: i64,
    pub border_width: f64,
    pub border_color: i64,
    pub properties: i64,
    /// The cell's text broken at its line feeds too
    pub line_breaks: bool,
    pub alignment: CellAlignment,
    /// The faces of a cell whose runs differ, and the face of each
    /// character of the text in `styles`; both empty for a cell of one
    /// face, as most are
    pub faces: Vec<CellFace>,
    pub styles: Vec<u8>,
    /// A cell of right to left text, a cell of runs: its lines wrapped in
    /// logical order, measured and drawn reordered (bidi.rs)
    pub rtl: bool,
    /// The least height of the cell's row, the padding in it, points; 0
    /// for none (a row of wrapped text is as tall as its text)
    pub min_height: f64,
}

impl Cell {
    /// NewCell: the font is the fallback font too; `size` is the font's size
    pub fn new(font: FontId, size: f64, text: Vec<u32>) -> Cell {
        Cell {
            text,
            has_text: true,
            font,
            fallback_font: font,
            font_size: size,
            width: 75.0,
            paddings: [8; 4],
            background_color: TRANSPARENT,
            text_color: 0,
            border_width: 0.0,
            border_color: TRANSPARENT,
            properties: TOP | LEFT,
            line_breaks: false,
            alignment: CellAlignment::Left,
            faces: Vec::new(),
            styles: Vec::new(),
            rtl: false,
            min_height: 0.0,
        }
    }

    /// A cell of runs: the text with the face of each character, the faces
    /// of one size, the first face the cell's font and color
    pub fn new_styled(faces: Vec<CellFace>, size: f64, text: Vec<u32>, styles: Vec<u8>) -> Cell {
        let mut cell = Cell::new(faces[0].font, size, text);
        cell.text_color = faces[0].color;
        cell.faces = faces;
        cell.styles = styles;
        cell
    }

    fn styled(&self) -> bool {
        !self.faces.is_empty()
    }

    /// The width of the text in its faces: the characters of each face
    /// measured in its font, one stretch at a time
    fn styled_width(&self, fonts: &[Font], text: &[u32], styles: &[u8]) -> f64 {
        if self.rtl {
            let (chars, origins) = reorder_visually_origins(text);
            let visual: Vec<u8> = origins.iter().map(|&o| styles[o]).collect();
            return self.stretches_width(fonts, &chars, &visual);
        }
        self.stretches_width(fonts, text, styles)
    }

    fn stretches_width(&self, fonts: &[Font], text: &[u32], styles: &[u8]) -> f64 {
        let mut w = 0.0;
        for (start, end) in stretches(styles) {
            let font = self.faces[styles[start] as usize].font;
            w = f(w + string_width_fb(fonts, font, font, self.font_size, self.font_size, &text[start..end]));
        }
        w
    }

    pub fn set_font_size(&mut self, size: f64) {
        self.font_size = f(size);
    }

    /// SetFont: the fallback font follows it while it is the font
    pub fn set_font(&mut self, font: FontId) {
        if self.fallback_font == self.font {
            self.fallback_font = font;
        }
        self.font = font;
    }

    pub fn set_text(&mut self, text: Vec<u32>) {
        self.text = text;
        self.has_text = true;
    }

    fn set_line(&mut self, line: Line) {
        self.styles = line.1;
        self.set_text(line.0);
    }

    pub fn set_background_color(&mut self, c: i64) {
        self.background_color = if c == TRANSPARENT { TRANSPARENT } else { c & 0xffffff };
    }

    pub fn set_text_color(&mut self, c: i64) {
        if c != TRANSPARENT {
            self.text_color = c & 0xffffff;
        }
    }

    pub fn set_border(&mut self, bits: i64, visible: bool) {
        if visible {
            self.properties |= bits & ALL;
        } else {
            self.properties &= !(bits & ALL);
        }
    }

    pub fn set_padding(&mut self, side: Side, points: f64) {
        let quarters = if points.is_nan() || points <= 0.0 {
            0
        } else if points >= 255.0 / 4.0 {
            255
        } else {
            f(f(points * 4.0) + 0.5).trunc() as i64
        };
        self.paddings[side as usize] = quarters;
    }

    pub fn padding(&self, side: Side) -> f64 {
        f(self.paddings[side as usize] as f64 / 4.0)
    }

    /// GetHeight: a cell with text is as tall as the body of its font, or of
    /// its fallback font, and its padding
    pub fn get_height(&self, fonts: &[Font]) -> f64 {
        if !self.has_text {
            return self.min_height;
        }
        let mut h = fonts[self.font].get_body_height(self.font_size);
        let fb = fonts[self.fallback_font].get_body_height(self.font_size);
        if fb > h {
            h = fb;
        }
        f(f(h + self.padding(Side::Top)) + self.padding(Side::Bottom)).max(self.min_height)
    }

    fn text_width(&self, fonts: &[Font]) -> f64 {
        if self.styled() {
            return self.styled_width(fonts, &self.text, &self.styles);
        }
        self.width_of(fonts, &self.text)
    }

    pub(crate) fn width_of(&self, fonts: &[Font], text: &[u32]) -> f64 {
        string_width_fb(fonts, self.font, self.fallback_font, self.font_size, self.font_size, text)
    }

    fn draw_on(&self, p: &mut PageRef, lines: &mut Option<TableLines>, x: f64, y: f64, w: f64, h: f64) {
        if self.background_color != TRANSPARENT {
            let top = f(y + f(self.border_width / 2.0));
            if let Some(l) = lines {
                l.before_fill(p, x, top, f(x + w), f(top + h));
            }
            p.add_artifact_bmc();
            p.set_brush_color(self.background_color);
            p.fill_rect(x, top, w, h);
            p.add_emc();
        }
        if !self.text.is_empty() {
            self.draw_text(p, x, y, w);
        }
        self.draw_borders(p, lines, x, y, w, h);
    }

    /// A line of right to left text, reordered: one P (the cell's, when its
    /// text is wrapped) of its pieces of one face, drawn left to right but
    /// written in the order they are read, each with its text as written
    /// as its ActualText; a link's a Link with its annotation
    fn draw_rtl(&self, p: &mut PageRef, x_text: f64, y_text: f64) {
        let previous = p.page.mcid_parent;
        if previous.is_none() {
            let parent = p.page.struct_parent;
            if let Some(element) = p.add_struct_element(parent, "P", "", false) {
                p.page.mcid_parent = Some(element);
            }
        }
        let (chars, origins) = reorder_visually_origins(&self.text);
        // The pieces of one face, left to right: the face, the characters,
        // x, and the characters of the text they stand for
        let mut pieces: Vec<Piece<'_>> = Vec::new();
        let (mut k, mut x) = (0, x_text);
        while k < chars.len() {
            let face = self.styles[origins[k]] as usize;
            let mut e = k + 1;
            while e < chars.len() && self.styles[origins[e]] as usize == face {
                e += 1;
            }
            let font = self.faces[face].font;
            let w = string_width_fb(p.fonts, font, font, self.font_size, self.font_size, &chars[k..e]);
            let lo = *origins[k..e].iter().min().unwrap();
            let hi = *origins[k..e].iter().max().unwrap();
            let logical: Vec<u32> =
                (lo..=hi).filter(|&o| self.styles[o] as usize == face).map(|o| self.text[o]).collect();
            pieces.push((face, &chars[k..e], x, logical, lo));
            x = f(x + w);
            k = e;
        }
        // Written in the order they are read
        pieces.sort_by_key(|piece| piece.4);
        for (face, text, x, logical, _) in &pieces {
            let face = &self.faces[*face];
            let link = if face.uri.is_empty() {
                p.add_bdc("P", &face.language, "", "");
                None
            } else {
                p.add_link_bdc("P", &face.language, "", "")
            };
            let actual: String = logical.iter().filter_map(|&c| char::from_u32(c)).collect();
            p.s(&format!("/Span <</ActualText <{}>>> BDC\n", to_utf16_hex(&actual)));
            p.draw_string_using_fallback_font(
                face.font,
                face.font,
                self.font_size,
                text,
                *x,
                y_text,
                color_to_rgb(face.color),
            );
            p.s("EMC\n"); // The Span, written as it was opened
            p.add_emc();
            if !face.uri.is_empty() {
                let w = string_width_fb(p.fonts, face.font, face.font, self.font_size, self.font_size, text);
                let (ascent, descent) =
                    (p.fonts[face.font].get_ascent(self.font_size), p.fonts[face.font].get_descent(self.font_size));
                p.add_annotation(link_annotation(
                    *x,
                    f(y_text - ascent),
                    f(*x + w),
                    f(y_text + descent),
                    &face.uri,
                    "",
                    "",
                    "",
                    link,
                ));
            }
        }
        p.page.mcid_parent = previous;
    }

    /// A line of runs with a link or a language of their own: one P (the
    /// cell's, when its text is wrapped) of marked stretches, a link's a
    /// Link with its annotation, a language's with its /Lang
    fn draw_marked(&self, p: &mut PageRef, x_text: f64, y_text: f64) {
        let previous = p.page.mcid_parent;
        if previous.is_none() {
            let parent = p.page.struct_parent;
            if let Some(element) = p.add_struct_element(parent, "P", "", false) {
                p.page.mcid_parent = Some(element);
            }
        }
        let mut x = x_text;
        for (start, end) in stretches(&self.styles) {
            let face = &self.faces[self.styles[start] as usize];
            let text = &self.text[start..end];
            let w = string_width_fb(p.fonts, face.font, face.font, self.font_size, self.font_size, text);
            if face.uri.is_empty() {
                p.add_bdc("P", &face.language, "", "");
                p.draw_string_using_fallback_font(
                    face.font,
                    face.font,
                    self.font_size,
                    text,
                    x,
                    y_text,
                    color_to_rgb(face.color),
                );
                p.add_emc();
            } else {
                let link = p.add_link_bdc("P", &face.language, "", "");
                p.draw_string_using_fallback_font(
                    face.font,
                    face.font,
                    self.font_size,
                    text,
                    x,
                    y_text,
                    color_to_rgb(face.color),
                );
                p.add_emc();
                // The link's box, the spaces at its ends left out
                let lead = text.iter().take_while(|c| **c == 0x20).count();
                let trail = text.iter().rev().take_while(|c| **c == 0x20).count();
                if lead < text.len() {
                    let x1 = f(x + string_width_fb(
                        p.fonts,
                        face.font,
                        face.font,
                        self.font_size,
                        self.font_size,
                        &text[..lead],
                    ));
                    let x2 = f(f(x + w)
                        - string_width_fb(
                            p.fonts,
                            face.font,
                            face.font,
                            self.font_size,
                            self.font_size,
                            &text[text.len() - trail..],
                        ));
                    let ascent = p.fonts[face.font].get_ascent(self.font_size);
                    let descent = p.fonts[face.font].get_descent(self.font_size);
                    p.add_annotation(link_annotation(
                        x1,
                        f(y_text - ascent),
                        x2,
                        f(y_text + descent),
                        &face.uri,
                        "",
                        "",
                        "",
                        link,
                    ));
                }
            }
            x = f(x + w);
        }
        p.page.mcid_parent = previous;
    }

    fn draw_borders(&self, p: &mut PageRef, lines: &mut Option<TableLines>, x: f64, y: f64, w: f64, h: f64) {
        if self.properties & ALL == 0 {
            return;
        }
        let color = if self.border_color != TRANSPARENT { self.border_color } else { 0 };
        if let Some(l) = lines {
            l.add_borders(p, self.properties, color, self.border_width, x, y, w, h);
            return;
        }
        p.add_artifact_bmc();
        p.set_pen_color(color);
        p.set_pen_width(self.border_width);
        let half = f(self.border_width / 2.0);
        if self.properties & TOP != 0 {
            p.move_to(f(x - half), y);
            p.line_to(f(x + w), y);
        }
        if self.properties & BOTTOM != 0 {
            p.move_to(f(x - half), f(y + h));
            p.line_to(f(x + w), f(y + h));
        }
        if self.properties & LEFT != 0 {
            p.move_to(x, f(y - half));
            p.line_to(x, f(f(y + h) + half));
        }
        if self.properties & RIGHT != 0 {
            p.move_to(f(x + w), f(y - half));
            p.line_to(f(x + w), f(f(y + h) + half));
        }
        p.stroke_path();
        p.add_emc();
    }

    fn draw_text(&self, p: &mut PageRef, x: f64, y: f64, w: f64) {
        let ascent = p.fonts[self.font].get_ascent(self.font_size);
        let y_text = f(f(y + ascent) + self.padding(Side::Top));
        let x_text = match self.alignment {
            CellAlignment::Right => f(f(x + w) - f(self.text_width(p.fonts) + self.padding(Side::Right))),
            CellAlignment::Center => {
                let inner = f(w - f(self.padding(Side::Left) + self.padding(Side::Right)));
                f(f(x + self.padding(Side::Left)) + f(f(inner - self.text_width(p.fonts)) / 2.0))
            }
            CellAlignment::Left => f(x + self.padding(Side::Left)),
        };
        if self.styled() && self.rtl {
            self.draw_rtl(p, x_text, y_text);
            return;
        }
        if self.styled() && self.faces.iter().any(|c| !c.uri.is_empty() || !c.language.is_empty()) {
            self.draw_marked(p, x_text, y_text);
            return;
        }
        p.add_bdc("P", "", "", "");
        if self.styled() {
            let mut x = x_text;
            for (start, end) in stretches(&self.styles) {
                let face = &self.faces[self.styles[start] as usize];
                let text = &self.text[start..end];
                p.draw_string_using_fallback_font(
                    face.font,
                    face.font,
                    self.font_size,
                    text,
                    x,
                    y_text,
                    color_to_rgb(face.color),
                );
                x = f(x + string_width_fb(p.fonts, face.font, face.font, self.font_size, self.font_size, text));
            }
        } else {
            p.draw_string_using_fallback_font(
                self.font,
                self.fallback_font,
                self.font_size,
                &self.text,
                x_text,
                y_text,
                color_to_rgb(self.text_color),
            );
        }
        p.add_emc();
    }
}

pub struct Table {
    data: Vec<Vec<Cell>>,
    num_of_header_rows: usize,
    rendered: i64,
    header_drawn: bool,
    bottom_margin: f64,
    /// The top of the rows of the first page, where it is not the table's
    /// (SetFirstPageTopMargin), the page being drawn, counted from 1 by
    /// draw_on_pages_from, and where the last rows drawn end
    first_page_top_margin: f64,
    page_number: i64,
    last_y: f64,
    /// The height of the header rows, wrapped, as get_total_height finds it
    pub wrapped_header_height: f64,
    x1: f64,
    y1: f64,
    table_width: f64,
    column_percents: Option<Vec<f64>>,
    heights: Vec<f64>,
    close_at: i64,
    struct_element: Option<ElemId>,
    /// THead, TBody and TFoot, made as their first rows are drawn, when
    /// the table has footer rows
    groups: [Option<ElemId>; 3],
    /// The columns from right to left, the first on the right, for a right
    /// to left document; drawn and tagged in their order still, so read
    /// first to last. Off for a left to right document
    pub mirrored: bool,
    cell_elements: Vec<Option<ElemId>>,
    cell_paragraphs: Vec<Option<ElemId>>,
    cell_paragraph_pages: Vec<Option<usize>>,
    /// The rows wrapped by get_total_height, and the number of the header
    /// rows among them, for prepare to take rather than wrap them again;
    /// dropped by every change to the rows
    wrapped_cache: Option<(Vec<Vec<Cell>>, usize)>,
}

impl Table {
    pub fn new(data: Vec<Vec<Cell>>) -> Table {
        let data = if data.iter().any(|r| !r.is_empty()) { data } else { Vec::new() };
        Table {
            data,
            num_of_header_rows: 1,
            rendered: 1,
            header_drawn: false,
            bottom_margin: 0.0,
            first_page_top_margin: 0.0,
            page_number: 0,
            last_y: 0.0,
            wrapped_header_height: 0.0,
            x1: 0.0,
            y1: 0.0,
            table_width: 0.0,
            column_percents: None,
            heights: Vec::new(),
            close_at: -1,
            struct_element: None,
            groups: [None; 3],
            mirrored: false,
            cell_elements: Vec::new(),
            cell_paragraphs: Vec::new(),
            cell_paragraph_pages: Vec::new(),
            wrapped_cache: None,
        }
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x1 = f(x);
        self.y1 = f(y);
    }

    pub fn set_first_page_top_margin(&mut self, first_page_top_margin: f64) {
        self.first_page_top_margin = f(first_page_top_margin);
    }

    /// GetWidth: of the cells of the first row
    pub fn get_width(&self) -> f64 {
        let mut width = 0.0;
        if let Some(row) = self.data.first() {
            for cell in row {
                width = f(width + cell.width);
            }
        }
        width
    }

    pub fn get_column_width(&self, index: usize) -> f64 {
        self.data[0][index].width
    }

    /// SetHeaderRowStyle: the font, at its size, the text color and the
    /// background of the header rows
    pub fn set_header_row_style(&mut self, fonts: &[Font], font: FontId, text_color: i64, background_color: i64) {
        self.wrapped_cache = None;
        let n = self.num_of_header_rows.min(self.data.len());
        for row in &mut self.data[..n] {
            for cell in row.iter_mut() {
                cell.set_font(font);
                cell.set_font_size(fonts[font].size);
            }
            for cell in row.iter_mut() {
                cell.set_text_color(text_color);
            }
            if background_color != TRANSPARENT {
                for cell in row.iter_mut() {
                    cell.set_background_color(background_color);
                }
            }
        }
    }

    pub fn set_cell_border_color(&mut self, c: i64) {
        self.wrapped_cache = None;
        if c == TRANSPARENT {
            return;
        }
        for row in &mut self.data {
            for cell in row {
                cell.border_color = c & 0xffffff;
            }
        }
    }

    /// AutoAdjustColumnWidths: each column as wide as its widest text, a
    /// cell's text with line breaks as wide as its widest line, and padding
    pub fn auto_adjust_column_widths(&mut self, fonts: &[Font]) {
        self.wrapped_cache = None;
        if self.data.is_empty() {
            return;
        }
        let columns = self.data.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut max_col_widths = vec![0.0; columns];
        for row in &self.data {
            for (i, cell) in row.iter().enumerate() {
                if !cell.has_text {
                    continue;
                }
                let mut text_width: f64 = 0.0;
                if cell.styled() {
                    for (start, end) in line_ranges(&cell.text, cell.line_breaks) {
                        text_width =
                            text_width.max(cell.styled_width(fonts, &cell.text[start..end], &cell.styles[start..end]));
                    }
                } else if cell.line_breaks {
                    for line in split_at(&cell.text, 0x0a) {
                        text_width = text_width.max(cell.width_of(fonts, &line));
                    }
                } else {
                    text_width = cell.text_width(fonts);
                }
                text_width = f(text_width + f(cell.padding(Side::Left) + cell.padding(Side::Right)));
                if text_width > max_col_widths[i] {
                    max_col_widths[i] = text_width;
                }
            }
        }
        for row in &mut self.data {
            for (i, cell) in row.iter_mut().enumerate() {
                cell.width = max_col_widths[i];
            }
        }
    }

    /// FitToWidth: the columns scaled to the width, each its share of it
    pub fn fit_to_width(&mut self, width: f64) {
        self.wrapped_cache = None;
        if self.data.is_empty() {
            return;
        }
        let columns = self.data[0].len();
        let mut total = 0.0;
        for i in 0..columns {
            total = f(total + self.get_column_width(i));
        }
        if total <= 0.0 {
            return;
        }
        let widths: Vec<f64> = (0..columns).map(|i| f(f(self.get_column_width(i) * f(width)) / total)).collect();
        for (i, w) in widths.into_iter().enumerate() {
            self.set_column_width(i, w);
        }
    }

    /// getTotalHeight: of the rows, wrapped, the table left as it was; and
    /// of the header rows, in wrapped_header_height
    pub fn get_total_height(&mut self, fonts: &[Font]) -> f64 {
        if self.wrapped_cache.is_none() {
            self.wrapped_cache = Some(wrap_rows(self.data.iter().cloned(), self.num_of_header_rows, fonts));
        }
        let (data, header) = self.wrapped_cache.as_ref().unwrap();
        let mut total = 0.0;
        let mut header_height = 0.0;
        for (r, row) in data.iter().enumerate() {
            let height = max_cell_height(row, fonts);
            total = f(total + height);
            if r < *header {
                header_height = f(header_height + height);
            }
        }
        self.wrapped_header_height = header_height;
        total
    }

    /// The height of a row as it is drawn, before its text is wrapped
    pub fn row_height(&self, row: usize, fonts: &[Font]) -> f64 {
        max_cell_height(&self.data[row], fonts)
    }

    /// The least height of the rows from `first`, `count` of them
    pub fn set_row_min_heights(&mut self, first: usize, count: usize, height: f64) {
        self.wrapped_cache = None;
        for row in self.data.iter_mut().skip(first).take(count) {
            for cell in row {
                cell.min_height = height;
            }
        }
    }

    /// SetBottomMargin: the room left under the rows of each page
    pub fn set_bottom_margin(&mut self, bottom_margin: f64) {
        self.bottom_margin = f(bottom_margin);
    }

    /// RightAlignNumbers: the cells whose text is a number aligned right
    pub fn right_align_numbers(&mut self) {
        self.wrapped_cache = None;
        for row in &mut self.data {
            for cell in row {
                if is_number(&cell.text) {
                    cell.alignment = CellAlignment::Right;
                }
            }
        }
    }

    /// The name BigTable gives set_text_alignment_in_column, so that either
    /// table takes the call
    pub fn set_text_alignment(&mut self, column: usize, a: CellAlignment) {
        self.set_text_alignment_in_column(column, a);
    }

    pub fn set_text_alignment_in_column(&mut self, index: usize, a: CellAlignment) {
        self.wrapped_cache = None;
        for row in &mut self.data {
            if index < row.len() {
                row[index].alignment = a;
            }
        }
    }

    pub fn set_column_widths_in_percent(&mut self, percents: &[f64]) {
        self.wrapped_cache = None;
        self.column_percents = Some(percents.iter().map(|&p| f(p)).collect());
        if self.table_width > 0.0 {
            self.apply_column_percents();
        }
    }

    pub fn set_width(&mut self, width: f64) -> Result<(), String> {
        self.wrapped_cache = None;
        self.table_width = f(width);
        if self.column_percents.is_none() {
            return Err("PDFjet does not fit a table without percentages yet.".into());
        }
        self.apply_column_percents();
        Ok(())
    }

    fn apply_column_percents(&mut self) {
        if self.data.is_empty() {
            return;
        }
        let percents = self.column_percents.clone().unwrap();
        let columns = self.data[0].len();
        let mut shares = vec![0.0; columns];
        let (mut given, mut rest) = (0.0, columns);
        for i in 0..columns.min(percents.len()) {
            shares[i] = percents[i].max(0.0);
            given = f(given + shares[i]);
            rest -= 1;
        }
        let each = if rest > 0 { f(f(100.0 - given).max(0.0) / rest as f64) } else { 0.0 };
        let total = f(given + f(each * rest as f64));
        if total <= 0.0 {
            for i in 0..columns {
                self.set_column_width(i, f(self.table_width / columns as f64));
            }
            return;
        }
        for i in 0..columns {
            let share = if i < percents.len() { shares.get(i).copied().unwrap_or(each) } else { each };
            self.set_column_width(i, f(f(self.table_width * share) / total));
        }
    }

    /// SetColumnWidth: the width of the column, in points
    pub fn set_column_width(&mut self, index: usize, width: f64) {
        self.wrapped_cache = None;
        for row in &mut self.data {
            if index < row.len() {
                row[index].width = f(width);
            }
        }
    }

    pub fn set_cell_borders(&mut self, borders: bool) {
        self.wrapped_cache = None;
        for row in &mut self.data {
            for cell in row {
                cell.set_border(ALL, borders);
            }
        }
    }

    fn prepare(&mut self, fonts: &[Font]) {
        self.wrap_around_cell_text(fonts);
        self.set_right_border_on_last_column();
        self.set_bottom_border_on_last_row();
        self.heights = self.data.iter().map(|r| max_cell_height(r, fonts)).collect();
    }

    /// DrawOn: the header row and the rows that fit on the page under it
    pub fn draw_on(&mut self, p: &mut PageRef) {
        if self.data.is_empty() {
            return;
        }
        self.prepare(p.fonts);
        self.page_number = 0;
        self.draw_page(p);
    }

    /// DrawOnPagesFrom: the table from the page it starts on, `pages[first]`,
    /// at the first page's top margin, on as many pages after it as it
    /// takes, detached and added to the pages, the next page's first if its
    /// rows would not start on this one; where its last rows end. The pages
    /// are detached (Page::new), for the caller to add to the PDF; the id
    /// each draws with is the one it gets when they are added in order.
    pub fn draw_on_pages_from(
        &mut self,
        pdf: &mut Pdf,
        pages: &mut Vec<Page>,
        first: usize,
        size: (f64, f64),
    ) -> Result<f64, String> {
        self.last_y = self.y1;
        if self.data.is_empty() {
            return Ok(self.last_y);
        }
        self.prepare(&pdf.fonts);
        self.page_number = if self.starts_on_next_page(pages[first].height) { 2 } else { 1 };
        while self.rendered != -1 {
            let mut index = first;
            if self.page_number > 1 {
                pages.push(Page::new(size.0, size.1)?);
                index = pages.len() - 1;
            }
            let mut p = detached(pdf, pages, index);
            self.draw_page(&mut p);
            self.page_number += 1;
        }
        Ok(self.last_y)
    }

    /// startsOnNextPage: the header rows do not fit under the first page's
    /// top margin, and fit at the top of a page
    fn starts_on_next_page(&self, first_height: f64) -> bool {
        if self.first_page_top_margin <= 0.0 {
            return false;
        }
        let rows = self.header_height();
        f(self.first_page_top_margin + rows) > first_height && f(self.y1 + rows) <= first_height
    }

    /// DrawOnPages: the table on as many pages as it takes, each of the
    /// size, detached, for the caller to add (Pdf::add_page) once it has
    /// drawn on them
    pub fn draw_on_pages(&mut self, pdf: &mut Pdf, size: (f64, f64)) -> Result<Vec<Page>, String> {
        let mut pages = Vec::new();
        if self.data.is_empty() {
            return Ok(pages);
        }
        self.prepare(&pdf.fonts);
        while self.rendered != -1 {
            pages.push(Page::new(size.0, size.1)?);
            let index = pages.len() - 1;
            let mut p = detached(pdf, &mut pages, index);
            self.draw_page(&mut p);
        }
        Ok(pages)
    }

    fn draw_page(&mut self, p: &mut PageRef) {
        if p.page.stroke_dash_pattern != "[] 0" {
            let mut none = None;
            self.draw_rows(p, &mut none);
            return;
        }
        let mut lines = Some(TableLines::default());
        self.draw_rows(p, &mut lines);
        lines.unwrap().flush(p);
    }

    fn draw_rows(&mut self, p: &mut PageRef, lines: &mut Option<TableLines>) {
        match self.draw_header_rows(p, lines) {
            Some(xy) => self.draw_table_rows(p, lines, xy),
            None => self.rendered = -1,
        }
    }

    fn header_height(&self) -> f64 {
        let mut h = 0.0;
        for r in 0..self.num_of_header_rows.min(self.heights.len()) {
            h = f(h + self.heights[r]);
        }
        h
    }

    fn repeats_header_on(&self, page_height: f64) -> bool {
        self.header_height() <= f(f(f(page_height - self.bottom_margin) - self.y1) / 2.0)
    }

    fn draw_header_rows(&mut self, p: &mut PageRef, lines: &mut Option<TableLines>) -> Option<(f64, f64)> {
        let x = self.x1;
        let mut y = if self.page_number == 1 && self.first_page_top_margin > 0.0 {
            self.first_page_top_margin
        } else {
            self.y1
        };
        self.last_y = y;
        let first = self.rendered == self.num_of_header_rows as i64 && !self.header_drawn;
        if first || self.struct_element.is_none() {
            let parent = p.page.struct_parent;
            self.struct_element = p.add_struct_element(parent, "Table", "", true);
        }
        if !first && !self.repeats_header_on(p.height()) {
            return Some((x, y));
        }
        let mut height = 0.0;
        for i in 0..self.num_of_header_rows.min(self.data.len()) {
            height = f(height + self.heights[i]);
        }
        if runs_off(p, "header", y, height) {
            return None;
        }
        if !first && self.num_of_header_rows > 0 {
            p.add_artifact_bmc();
        }
        let last = self.num_of_header_rows.min(self.data.len()) as i64 - 1;
        for i in 0..self.num_of_header_rows.min(self.data.len()) {
            if i as i64 == last {
                for cell in &mut self.data[i] {
                    if cell.properties & ALL != 0 {
                        cell.properties |= BOTTOM;
                    }
                }
            }
            self.draw_row(p, lines, i, x, y, if first { "TH" } else { "" });
            y = f(y + self.heights[i]);
        }
        if !first && self.num_of_header_rows > 0 {
            p.add_emc();
        }
        self.header_drawn = true;
        Some((x, y))
    }

    fn draw_row(
        &mut self,
        p: &mut PageRef,
        lines: &mut Option<TableLines>,
        row_index: usize,
        x_start: f64,
        y: f64,
        cell_structure: &str,
    ) {
        let parent = p.page.struct_parent;
        let tagged = self.struct_element.is_some() && !cell_structure.is_empty();
        let n = self.data[row_index].len();
        let continued = self.data[row_index][0].properties & CONTINUED != 0;
        let mut row_element = None;
        if tagged && !continued {
            let parent = self.row_parent(p, row_index, cell_structure);
            row_element = p.add_struct_element(parent, "TR", "", false);
            if self.cell_elements.len() != n {
                self.cell_elements = vec![None; n];
            }
        }
        let mut x = x_start;
        let row_width = if self.mirrored { self.data[row_index].iter().fold(0.0, |a, c| f(a + c.width)) } else { 0.0 };
        for i in 0..n {
            if tagged {
                if !continued {
                    let attrs = if cell_structure == "TH" { "<</O /Table /Scope /Column>>" } else { "" };
                    self.cell_elements[i] = p.add_struct_element(row_element, cell_structure, attrs, false);
                }
                p.page.struct_parent = if i < self.cell_elements.len() { self.cell_elements[i] } else { None };
            }
            let w = f(0.0 + self.data[row_index][i].width);
            let cell_height = f(0.0 + self.heights[row_index]);
            p.set_brush_color(self.data[row_index][i].text_color);
            let restore = if tagged && self.data[row_index][i].has_text {
                self.cell_paragraph(p, row_index, i, continued)
            } else {
                None
            };
            let props = self.data[row_index][i].properties;
            let closes =
                self.close_at != -1 && row_index as i64 + 1 == self.close_at && props & ALL != 0 && props & BOTTOM == 0;
            if closes {
                self.data[row_index][i].properties |= BOTTOM;
            }
            // Mirrored, the cell as far from the right as it is from the
            // left otherwise
            let cell_x = if self.mirrored { f(x_start + f(row_width - f(f(x - x_start) + w))) } else { x };
            self.data[row_index][i].draw_on(p, lines, cell_x, y, w, cell_height);
            if closes {
                self.data[row_index][i].properties &= !BOTTOM;
            }
            if let Some(m) = restore {
                p.page.mcid_parent = m;
            }
            x = f(x + w);
        }
        p.page.struct_parent = parent;
    }

    /// The parent of a row's TR: the Table, or its THead, TBody or TFoot
    /// when it has footer rows
    fn row_parent(&mut self, p: &mut PageRef, row_index: usize, cell_structure: &str) -> Option<ElemId> {
        if !self.data.iter().any(|r| r.first().is_some_and(|c| c.properties & FOOTER != 0)) {
            return self.struct_element;
        }
        let group = if cell_structure == "TH" {
            0
        } else if self.data[row_index].first().is_some_and(|c| c.properties & FOOTER != 0) {
            2
        } else {
            1
        };
        if self.groups[group].is_none() {
            self.groups[group] =
                p.add_struct_element(self.struct_element, ["THead", "TBody", "TFoot"][group], "", false);
        }
        self.groups[group]
    }

    /// The element of a cell's text, every line of it: the cell's own, its TD
    /// or TH, as a BigTable cell holds its text, so that a screen reader reads
    /// the cell as one and the PDF has no P of each cell, which was a third of
    /// a large tagged table (7 December 2026); the lines that go on to the
    /// next page are a P of the cell there, as an element is of one page.
    /// Returns the mcid parent to restore.
    fn cell_paragraph(&mut self, p: &mut PageRef, r: usize, i: usize, continued: bool) -> Option<Option<ElemId>> {
        let columns = self.data[r].len();
        if self.cell_paragraphs.len() != columns {
            self.cell_paragraphs = vec![None; columns];
            self.cell_paragraph_pages = vec![None; columns];
        }
        let mut element = self.cell_paragraphs[i];
        if !continued || element.is_none() || self.cell_paragraph_pages[i] != Some(p.id) {
            element = if !continued && i < self.cell_elements.len() {
                self.cell_elements[i]
            } else {
                let parent = p.page.struct_parent;
                p.add_struct_element(parent, "P", "", false)
            };
            self.cell_paragraphs[i] = element;
            self.cell_paragraph_pages[i] = Some(p.id);
        }
        let element = element?;
        let previous = p.page.mcid_parent;
        p.page.mcid_parent = Some(element);
        Some(previous)
    }

    fn is_continuation(&self, r: usize) -> bool {
        let row = &self.data[r];
        !row.is_empty() && row[0].properties & CONTINUED != 0
    }

    fn draw_table_rows(&mut self, p: &mut PageRef, lines: &mut Option<TableLines>, xy: (f64, f64)) {
        let (x, y_start) = xy;
        let mut y = y_start;
        let footer = self.data.len();
        let first = if self.rendered == -1 { footer } else { self.rendered as usize };
        let mut top = self.y1;
        if self.repeats_header_on(p.height()) {
            top = f(top + self.header_height());
        }
        let bottom = f(p.height() - self.bottom_margin);
        let mut end = self.rows_on_page(first, footer, y, top, bottom);
        let mut more = end < footer;
        self.close_at = if end < footer && self.ends_with_line() { end as i64 } else { -1 };
        let mut r = first;
        while r < end {
            if f(y + self.heights[r]) > p.height() {
                if r == first && y > top && f(top + self.heights[r]) <= p.height() {
                    end = r;
                    more = true;
                    break;
                }
                let message = format!(
                    "The row at index {r} of the table is {} points tall, and runs off the page, which has {} points for it: a cell with a TextBlock, an image or another drawable is drawn whole and cannot be split across pages. Put the text in a text cell, which is split across pages, or make the cell smaller.",
                    fixed0(self.heights[r]),
                    fixed0(f(p.height() - top))
                );
                p.core.fail(&message);
                self.rendered = -1;
                self.close_at = -1;
                self.last_y = y;
                return;
            }
            self.draw_row(p, lines, r, x, y, "TD");
            y = f(y + self.heights[r]);
            r += 1;
        }
        self.close_at = -1;
        self.last_y = y;
        self.rendered = if more { end as i64 } else { -1 };
    }

    fn rows_on_page(&self, start: usize, footer: usize, y_start: f64, top: f64, bottom: f64) -> usize {
        let (mut index, mut y) = (start, y_start);
        let (mut cut_lines_until, mut cut_rows_until) = (0usize, 0usize);
        let (mut cl, mut cr) = (false, false);
        while index < footer {
            let keep_lines = !cl || index >= cut_lines_until;
            let keep_rows = keep_lines && (!cr || index >= cut_rows_until);
            let end = self.row_group_end(index, keep_lines).min(footer);
            let mut group = 0.0;
            for r in index..end {
                group = f(group + self.heights[r]);
            }
            if f(y + group) > bottom {
                if keep_lines && group > f(bottom - top) {
                    if keep_rows {
                        cut_rows_until = end;
                        cr = true;
                    } else {
                        cut_lines_until = end;
                        cl = true;
                    }
                    continue;
                }
                if index > start || group <= f(bottom - top) {
                    return index;
                }
            }
            for r in index..end {
                y = f(y + self.heights[r]);
            }
            index = end;
        }
        index
    }

    fn row_group_end(&self, index: usize, keep_lines: bool) -> usize {
        let mut end = index + 1;
        let mut r = index;
        while r < end && r < self.data.len() {
            if r + 1 == end && end < self.data.len() && keep_lines && self.is_continuation(end) {
                end += 1;
            }
            r += 1;
        }
        end.min(self.data.len())
    }

    fn set_right_border_on_last_column(&mut self) {
        if self.data.iter().any(|row| !row.is_empty() && row[0].properties & LEFT == 0) {
            return;
        }
        let mirrored = self.mirrored;
        for row in &mut self.data {
            // The rightmost cell, the first of a mirrored row
            let right = if mirrored { row.first_mut() } else { row.last_mut() };
            if let Some(cell) = right {
                cell.properties |= RIGHT;
            }
        }
    }

    fn ends_with_line(&self) -> bool {
        !self.data.is_empty() && self.data[0].iter().all(|c| c.properties & TOP != 0)
    }

    fn set_bottom_border_on_last_row(&mut self) {
        if !self.ends_with_line() {
            return;
        }
        for cell in self.data.last_mut().unwrap() {
            cell.properties |= BOTTOM;
        }
    }

    /// wrapAroundCellText: the text of each cell wrapped to the width of its
    /// column, the lines after the first in rows added under the row
    fn wrap_around_cell_text(&mut self, fonts: &[Font]) {
        let (data2, header2) = match self.wrapped_cache.take() {
            Some(wrapped) => wrapped,
            None => wrap_rows(std::mem::take(&mut self.data).into_iter(), self.num_of_header_rows, fonts),
        };
        if self.rendered != -1 {
            self.rendered += header2 as i64 - self.num_of_header_rows as i64;
        }
        self.num_of_header_rows = header2;
        self.data = data2;
    }
}

/// The rows wrapped, and the number of the header rows among them: the
/// table's own rows, moved, as prepare wraps them, or copies of them, as
/// getTotalHeight wraps them and leaves the table as it was
fn wrap_rows(
    rows: impl Iterator<Item = Vec<Cell>>,
    num_of_header_rows: usize,
    fonts: &[Font],
) -> (Vec<Vec<Cell>>, usize) {
    let mut data2: Vec<Vec<Cell>> = Vec::new();
    let mut header2 = 0;
    for (r, mut row) in rows.enumerate() {
        let first = data2.len();
        let mut max_ver = 1;
        let lines: Vec<Vec<Line>> = (0..row.len())
            .map(|i| {
                if !row[i].has_text {
                    return Vec::new();
                }
                let l = wrap_cell_text(&row[i], fonts);
                max_ver = max_ver.max(l.len());
                l
            })
            .collect();
        let bottom_border: Vec<bool> = row
            .iter_mut()
            .map(|cell| {
                let has = max_ver > 1 && cell.properties & BOTTOM != 0;
                if has {
                    cell.set_border(BOTTOM, false);
                }
                has
            })
            .collect();
        let mut bottom_padding = vec![0.0; row.len()];
        if max_ver > 1 {
            for (j, cell) in row.iter_mut().enumerate() {
                cell.min_height = 0.0;
                bottom_padding[j] = cell.padding(Side::Bottom);
                cell.set_padding(Side::Bottom, 2.0);
            }
        }
        data2.push(row);
        for i in 1..max_ver {
            let row = &data2[first];
            let new_row: Vec<Cell> = row
                .iter()
                .enumerate()
                .map(|(j, cell)| {
                    let mut c2 = Cell::new(cell.font, cell.font_size, Vec::new());
                    c2.faces = cell.faces.clone();
                    c2.rtl = cell.rtl;
                    c2.has_text = false;
                    c2.fallback_font = cell.fallback_font;
                    c2.width = cell.width;
                    c2.set_padding(Side::Left, cell.padding(Side::Left));
                    c2.set_padding(Side::Right, cell.padding(Side::Right));
                    c2.background_color = cell.background_color;
                    c2.border_width = cell.border_width;
                    c2.border_color = cell.border_color;
                    c2.text_color = cell.text_color;
                    c2.properties = cell.properties;
                    c2.alignment = cell.alignment;
                    c2.set_padding(Side::Top, 0.0);
                    c2.set_padding(Side::Bottom, 2.0);
                    if i == max_ver - 1 {
                        c2.set_padding(Side::Bottom, bottom_padding[j]);
                    }
                    c2.properties &= !TOP;
                    c2.set_border(BOTTOM, bottom_border[j] && i == max_ver - 1);
                    c2.properties |= CONTINUED;
                    c2
                })
                .collect();
            data2.push(new_row);
        }
        for (j, l) in lines.into_iter().enumerate() {
            for (n, line) in l.into_iter().enumerate() {
                data2[first + n][j].set_line(line);
            }
        }
        // The rows of the wrap wrapped in their turn;
        // a line that wraps again into more lines than the rows left
        // below it (it never does: each is a line that fit) loses the
        // rest rather than writing past the last row
        let end = data2.len();
        for i in first + 1..end {
            for j in 0..data2[i].len() {
                if data2[i][j].has_text {
                    let wrapped = wrap_cell_text(&data2[i][j], fonts);
                    for (n, line) in wrapped.into_iter().enumerate().take(end - i) {
                        data2[i + n][j].set_line(line);
                    }
                }
            }
        }
        if r < num_of_header_rows {
            header2 = data2.len();
        }
    }
    (data2, header2)
}

/// A detached page of `pages` and what it draws with, by the id it gets
/// when the pages are added to the PDF in order after its own
fn detached<'a>(pdf: &'a mut Pdf, pages: &'a mut [Page], index: usize) -> PageRef<'a> {
    let id = pdf.pages.len() + index;
    PageRef { id, page: &mut pages[index], core: &mut pdf.core, fonts: &pdf.fonts }
}

fn runs_off(p: &mut PageRef, rows: &str, y: f64, height: f64) -> bool {
    if height <= 0.0 || f(y + height) <= p.height() {
        return false;
    }
    let message = format!(
        "The {rows} rows of the table are {} points tall, and run off the page, which has {} points for them. Make them smaller, or give the table more of the page.",
        fixed0(height),
        fixed0(f(p.height() - y).max(0.0))
    );
    p.core.fail(&message);
    true
}

/// A number, whole or not, perhaps in parentheses,
/// with its points, commas and apostrophes left out, and an exponent
pub(crate) fn is_number(text: &[u32]) -> bool {
    let mut s = text;
    if s.len() >= 2 && s[0] == '(' as u32 && s[s.len() - 1] == ')' as u32 {
        s = &s[1..s.len() - 1];
    }
    // Trimmed: what is a space or less at the ends
    // The text without its . , and ', on the stack when it is short: a
    // number is checked for every field of a table
    let kept = |c: &u32| *c != '.' as u32 && *c != ',' as u32 && *c != '\'' as u32;
    let mut small = [0u32; 64];
    let large: Vec<u32>;
    let number: &[u32] = if s.len() <= small.len() {
        let mut k = 0;
        for &c in s.iter().filter(|c| kept(c)) {
            small[k] = c;
            k += 1;
        }
        &small[..k]
    } else {
        large = s.iter().copied().filter(|c| kept(c)).collect();
        &large
    };
    let (mut start, mut end) = (0, number.len());
    while start < end && number[start] <= 0x20 {
        start += 1;
    }
    while end > start && number[end - 1] <= 0x20 {
        end -= 1;
    }
    // ^[+-]?[0-9]+([eE][+-]?[0-9]+)?$
    let n = &number[start..end];
    let digit = |c: u32| ('0' as u32..='9' as u32).contains(&c);
    let sign = |c: u32| c == '+' as u32 || c == '-' as u32;
    let mut i = 0;
    if i < n.len() && sign(n[i]) {
        i += 1;
    }
    let digits = i;
    while i < n.len() && digit(n[i]) {
        i += 1;
    }
    if i == digits {
        return false;
    }
    if i == n.len() {
        return true;
    }
    if n[i] != 'e' as u32 && n[i] != 'E' as u32 {
        return false;
    }
    i += 1;
    if i < n.len() && sign(n[i]) {
        i += 1;
    }
    let digits = i;
    while i < n.len() && digit(n[i]) {
        i += 1;
    }
    i > digits && i == n.len()
}

/// %.0f of printf: to the nearest whole number, half to even
fn fixed0(value: f64) -> String {
    let floor = value.floor();
    let fraction = value - floor;
    let whole = if fraction > 0.5 || (fraction == 0.5 && floor % 2.0 != 0.0) { floor + 1.0 } else { floor };
    format!("{whole}")
}

fn max_cell_height(row: &[Cell], fonts: &[Font]) -> f64 {
    let mut h = 0.0;
    for cell in row {
        let c = cell.get_height(fonts);
        if c > h {
            h = c;
        }
    }
    h
}

fn text_area_width(cell: &Cell) -> f64 {
    f(f(0.0 + cell.width) - f(cell.padding(Side::Left) + cell.padding(Side::Right)))
}

/// A line of a cell: its text, and the faces of its characters (none for a
/// cell of one face)
type Line = (Vec<u32>, Vec<u8>);

fn wrap_cell_text(cell: &Cell, fonts: &[Font]) -> Vec<Line> {
    let width = f(text_area_width(cell) + fit_tolerance());
    if cell.styled() {
        return wrap_styled(cell, fonts, width);
    }
    let plain = |lines: Vec<Vec<u32>>| lines.into_iter().map(|l| (l, Vec::new()));
    if cell.line_breaks && cell.text.contains(&0x0a) {
        return split_at(&cell.text, 0x0a).iter().flat_map(|line| plain(wrap_text(cell, fonts, line, width))).collect();
    }
    plain(wrap_text(cell, fonts, &cell.text, width)).collect()
}

/// The stretches of characters of one face, as ranges
fn stretches(styles: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=styles.len() {
        if i == styles.len() || styles[i] != styles[start] {
            out.push((start, i));
            start = i;
        }
    }
    out
}

/// The ranges of the text's lines: at its line feeds, when it breaks there
fn line_ranges(text: &[u32], line_breaks: bool) -> Vec<(usize, usize)> {
    if !line_breaks {
        return vec![(0, text.len())];
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &c) in text.iter().enumerate() {
        if c == 0x0a {
            out.push((start, i));
            start = i + 1;
        }
    }
    out.push((start, text.len()));
    out
}

fn is_space(c: u32) -> bool {
    c == 0x20 || c == 0x09
}

/// The lines of a cell of runs, wrapped at the width at its spaces, a word
/// wider than the width broken where it fills it; each line keeps the faces
/// of its characters. The line breaking of a cell of one face is left as it
/// is
fn wrap_styled(cell: &Cell, fonts: &[Font], width: f64) -> Vec<Line> {
    let (text, styles) = (&cell.text, &cell.styles);
    let measure = |s: usize, e: usize| cell.styled_width(fonts, &text[s..e], &styles[s..e]);
    let mut lines: Vec<Line> = Vec::new();
    let push = |lines: &mut Vec<Line>, s: usize, e: usize| {
        let (mut s, mut e) = (s, e);
        while s < e && is_space(text[s]) {
            s += 1;
        }
        while e > s && is_space(text[e - 1]) {
            e -= 1;
        }
        lines.push((text[s..e].to_vec(), styles[s..e].to_vec()));
    };
    for (from, to) in line_ranges(text, cell.line_breaks) {
        let before = lines.len();
        let mut start = from;
        let mut i = from;
        while i < to {
            while i < to && is_space(text[i]) {
                i += 1;
            }
            if text[start..i].iter().all(|&c| is_space(c)) {
                start = i;
            }
            let mut end = i;
            while end < to && !is_space(text[end]) {
                end += 1;
            }
            if end == i {
                break;
            }
            if measure(start, end) <= width {
                i = end;
                continue;
            }
            if start < i && measure(i, end) <= width {
                push(&mut lines, start, i);
                start = i;
                i = end;
                continue;
            }
            // A word wider than the line: as much of it as fits, a
            // character at least
            if start < i {
                push(&mut lines, start, i);
                start = i;
            }
            let mut cut = i + 1;
            while cut < end && measure(start, cut + 1) <= width {
                cut += 1;
            }
            push(&mut lines, start, cut);
            start = cut;
            i = cut;
        }
        if text[start..to].iter().any(|&c| !is_space(c)) || lines.len() == before {
            push(&mut lines, start, to);
        }
    }
    lines
}

/// The text cut at each of the character
fn split_at(text: &[u32], ch: u32) -> Vec<Vec<u32>> {
    text.split(|&c| c == ch).map(|part| part.to_vec()).collect()
}

/// wrapText: the lines of the text, wrapped at the width, as line_breaking
/// wraps a cell's
fn wrap_text(cell: &Cell, fonts: &[Font], text: &[u32], width: f64) -> Vec<Vec<u32>> {
    let measure = |t: &[u32]| cell.width_of(fonts, t);
    cell_lines(text, width, &measure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_text_alignment_is_big_tables_name_for_set_text_alignment_in_column() {
        let rows = (0..4)
            .map(|r| {
                (0..3).map(|c| Cell::new(0, 10.0, format!("r{r}c{c}").chars().map(|c| c as u32).collect())).collect()
            })
            .collect();
        let mut table = Table::new(rows);
        table.set_text_alignment(1, CellAlignment::Right);
        for row in &table.data {
            assert!(matches!(row[0].alignment, CellAlignment::Left));
            assert!(matches!(row[1].alignment, CellAlignment::Right));
        }
    }
}
