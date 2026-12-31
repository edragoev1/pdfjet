//! A document of elements, read from its JSON, drawn on the PDF:
//! draw_document and the drawing of each element.

use crate::color_names::color_hex;
use crate::font::{FontId, f};
use crate::page::{
    BUTT, CLOSE_AND_STROKE, FILL, PageRef, ROUND_CAP, ROUND_JOIN, STROKE, TRANSPARENT, color_to_rgb, control_point_c,
    point,
};
use crate::pdf::{PageId, Pdf, PdfOptions, link_annotation};
use crate::qrcode::{LEVEL_M, draw_qr_code};
use crate::rect::draw_rect_on;
use crate::strings::{quote, trim_space};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// The bytes of the .otf of a font, by its name, IBMPlexSans-Regular
pub type FontLoader<'a> = &'a dyn Fn(&str) -> Result<Arc<[u8]>, String>;

/// An element of a document: a field left out, or null, reads as its zero
#[derive(Clone, Copy)]
pub struct El<'a>(pub &'a Value);

impl<'a> El<'a> {
    pub fn num(&self, key: &str) -> f64 {
        self.0.get(key).and_then(Value::as_f64).unwrap_or(0.0)
    }
    pub fn str(&self, key: &str) -> &'a str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }
    pub fn bool(&self, key: &str) -> bool {
        self.0.get(key).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn arr(&self, key: &str) -> &'a [Value] {
        self.0.get(key).and_then(Value::as_array).map_or(&[], |v| v.as_slice())
    }
}

pub fn page_size(name: &str) -> Option<(f64, f64)> {
    Some(match name {
        "" | "letter.portrait" => (612.0, 792.0),
        "letter.landscape" => (792.0, 612.0),
        "legal.portrait" => (612.0, 1008.0),
        "legal.landscape" => (1008.0, 612.0),
        "a3.portrait" => (842.0, 1191.0),
        "a3.landscape" => (1191.0, 842.0),
        "a4.portrait" => (595.0, 842.0),
        "a4.landscape" => (842.0, 595.0),
        "a5.portrait" => (420.0, 595.0),
        "a5.landscape" => (595.0, 420.0),
        _ => return None,
    })
}

/// The color of a value: none, a name or #rrggbb; black for neither
pub fn color_of(name: &str) -> i64 {
    match color_hex(name) {
        None => 0,
        Some(h) if h == "none" => TRANSPARENT,
        Some(h) => i64::from_str_radix(&h[1..], 16).unwrap_or(0),
    }
}

const MAX_CONTENT_BYTES: usize = 64 << 20;
const TOO_MUCH_CONTENT: &str =
    "its pages are more than the 4 MB a PDF of the site can be: make the document shorter, or its tables smaller";

/// What drawing needs besides the page: the fonts by name, added to the PDF
/// as an element first uses them
pub struct Drawing<'a> {
    pub files: HashMap<String, Arc<[u8]>>,
    pub fonts: HashMap<String, FontId>,
    pub document: &'a Value,
    /// The PNGs and the JPEGs read, by their Base64 data
    pub read: HashMap<String, crate::image::ImageData>,
    /// Each added to the PDF once, with the size it was read with
    pub images: HashMap<String, (crate::image::Image, f64, f64)>,
    /// Each SVG as read, unscaled, by its data; each element draws a copy of
    /// it scaled to its width (svg.rs)
    pub svgs: HashMap<String, crate::svg_image::SvgImage>,
}

/// The PDF of the document, as formPDF and Document.Draw make it
pub fn write_document(
    document: &Value,
    title: &str,
    language: &str,
    fonts: FontLoader,
    options: PdfOptions,
) -> Result<crate::pdf::Pieces, String> {
    draw_document(document, title, language, fonts, options, TOO_MUCH_CONTENT)?.complete()
}

/// The document drawn on a new PDF, not yet completed: for PDFjet Pro's
/// templates, which attach files to it (an e-invoice's XML) before it is.
/// too_much is the refusal of pages of more than 64 MB of content, in the
/// words of the caller
pub fn draw_document(
    document: &Value,
    title: &str,
    language: &str,
    fonts: FontLoader,
    options: PdfOptions,
    too_much: &str,
) -> Result<Pdf, String> {
    let files = font_files(document, fonts)?;
    let read = read_images(document, options.low_memory_images)?;
    let mut pdf = Pdf::new(options);
    pdf.set_title(title);
    pdf.set_language(if language.is_empty() { "en" } else { language });
    let mut drawing =
        Drawing { files, fonts: HashMap::new(), document, read, images: HashMap::new(), svgs: HashMap::new() };
    let mut content = 0usize;
    for p in El(document).arr("pages") {
        let p = El(p);
        let size = p.str("size");
        let (w, h) = page_size(size).ok_or_else(|| format!("there is no page size {}", quote(size)))?;
        let page = pdf.new_page(w, h)?;
        for e in p.arr("elements") {
            let e = El(e);
            let artifact = e.bool("artifact");
            if artifact {
                pdf.page(page).add_artifact_bmc();
            }
            let drawn = draw(&mut pdf, page, e, &mut drawing);
            let thrown = pdf.core.thrown.take();
            if let Some(message) = drawn.err().or(thrown) {
                return Err(format!("element {}: {message}", quote(e.str("id"))));
            }
            if artifact {
                pdf.page(page).add_emc();
            }
        }
        content += pdf.pages[page].content_length();
        if content > MAX_CONTENT_BYTES {
            return Err(too_much.into());
        }
    }
    Ok(pdf)
}

/// What a layout measures, with the fonts and the drawing of this
/// document's elements, so that a layout made ahead (PDFjet Pro's
/// templates) places them where they are drawn: the height of a text block
/// and of a table, and the width of a line of text
pub struct Measure<'a> {
    pdf: Pdf,
    loader: FontLoader<'a>,
    files: HashMap<String, Arc<[u8]>>,
    fonts: HashMap<String, FontId>,
    empty: Value,
    ligatures: bool,
}

impl<'a> Measure<'a> {
    pub fn new(loader: FontLoader<'a>) -> Measure<'a> {
        Measure {
            pdf: Pdf::new(PdfOptions::default()),
            loader,
            files: HashMap::new(),
            fonts: HashMap::new(),
            empty: Value::Null,
            ligatures: false,
        }
    }

    /// Measures with the standard ligatures of the fonts, as a document of
    /// "ligatures": true draws them: each font added from now on
    pub fn set_ligatures(&mut self, ligatures: bool) {
        self.ligatures = ligatures;
        for id in self.fonts.values() {
            self.pdf.fonts[*id].set_ligatures(ligatures);
        }
    }

    /// The font of the name, added once, kerned, as Drawing.font adds it
    pub fn font(&mut self, name: &str) -> Result<FontId, String> {
        if let Some(&id) = self.fonts.get(name) {
            return Ok(id);
        }
        let bytes = self.file(name)?;
        let id = self.pdf.add_font(bytes)?;
        // A design of PDFjet Forms is kerned, as Forms draws and measures
        // it, whatever the document's "kerning" (13 December 2026: placed
        // unkerned, a page number at the right stood 0.22 pt from Forms')
        self.pdf.fonts[id].set_kern_pairs(true);
        self.pdf.fonts[id].set_ligatures(self.ligatures);
        self.fonts.insert(name.to_string(), id);
        Ok(id)
    }

    /// The bytes of the font of the name, from the loader once, the name
    /// checked as font_files checks it before the loader is asked
    fn file(&mut self, name: &str) -> Result<Arc<[u8]>, String> {
        if let Some(b) = self.files.get(name) {
            return Ok(b.clone());
        }
        if !is_font_name(name) {
            return Err(format!("there is no font {}", quote(name)));
        }
        let b = (self.loader)(name)?;
        self.files.insert(name.to_string(), b.clone());
        Ok(b)
    }

    /// TextBlock.GetHeight: of the text in the font and size, broken into
    /// lines of the width, with the padding, as draw_text_block draws it
    pub fn text_height(
        &mut self,
        font: &str,
        size: f64,
        line_spacing: f64,
        text: &str,
        width: f64,
        padding: f64,
    ) -> Result<f64, String> {
        let id = self.font(font)?;
        let mut block = crate::text_block::TextBlock::new(id, self.pdf.fonts[id].size, text);
        block.set_font_size(size);
        block.set_size(width, 0.0);
        block.set_padding(padding);
        if line_spacing > 0.0 {
            block.set_line_spacing(line_spacing);
        }
        Ok(block.get_height(&self.pdf.fonts))
    }

    /// The height of the element table (new_table), all its
    /// rows under its header row, as Table.DrawOn ends it
    pub fn table_height(&mut self, element: &Value) -> Result<f64, String> {
        // The fonts first, so that a font refused leaves the cache whole
        for name in [El(element).str("font"), El(element).str("headerFont")] {
            self.file(name)?;
        }
        let mut drawing = Drawing {
            files: std::mem::take(&mut self.files),
            fonts: std::mem::take(&mut self.fonts),
            document: &self.empty,
            read: HashMap::new(),
            images: HashMap::new(),
            svgs: HashMap::new(),
        };
        let table = crate::draw_text::new_table(&mut self.pdf, &mut drawing, El(element));
        self.files = drawing.files;
        self.fonts = drawing.fonts;
        Ok(table?.get_total_height(&self.pdf.fonts))
    }

    /// Font.StringWidth of the text in the font and size
    pub fn string_width(&mut self, font: &str, size: f64, text: &str) -> Result<f64, String> {
        let id = self.font(font)?;
        let text: Vec<u32> = text.chars().map(|c| c as u32).collect();
        Ok(self.pdf.fonts[id].string_width(size, &text))
    }

    /// The ascent and the descent of the font at the size
    pub fn ascent_descent(&mut self, font: &str, size: f64) -> Result<(f64, f64), String> {
        let id = self.font(font)?;
        let font = &self.pdf.fonts[id];
        Ok((font.get_ascent(size), font.get_descent(size)))
    }
}

/// The bytes of the fonts of the document's text, by name
fn font_files(document: &Value, loader: FontLoader) -> Result<HashMap<String, Arc<[u8]>>, String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    for p in El(document).arr("pages") {
        for e in El(p).arr("elements") {
            let e = El(e);
            match e.str("type") {
                "text" | "textblock" => add(e.str("font")),
                "table" => {
                    add(e.str("font"));
                    add(e.str("headerFont"));
                }
                _ => {}
            }
        }
    }
    for name in &names {
        if !is_font_name(name) {
            return Err(format!("there is no font {}", quote(name)));
        }
    }
    let mut files = HashMap::new();
    for name in names {
        let bytes = loader(&name)?;
        files.insert(name, bytes);
    }
    Ok(files)
}

/// A name of a font as the loader is given it, Family-Style of letters and
/// digits: never a path
fn is_font_name(name: &str) -> bool {
    name.split_once('-').is_some_and(|(a, b)| {
        !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_alphanumeric())
    })
}

/// The Base64 data of the image of the element, which there must be
pub fn image_data_of<'a>(document: &'a Value, e: El) -> Result<&'a str, String> {
    let image = document.get("images").and_then(|m| m.get(e.str("image"))).filter(|v| !v.is_null());
    let Some(image) = image else {
        return Err(format!("there is no image {}", quote(e.str("image"))));
    };
    Ok(image.get("data").and_then(Value::as_str).unwrap_or(""))
}

/// The kind of the image of the Base64 data, as image_kind tells it of all
/// its bytes, told by the bytes of its first 4 KB of Base64 when they tell
/// it (Base64 decodes a piece of its start to a piece of the bytes' start)
fn kind_of_base64(data: &str) -> &'static str {
    let mut cut = data.len().min(4096);
    while !data.is_char_boundary(cut) {
        cut -= 1;
    }
    let kind = crate::limits::image_kind(&crate::base64::base64_bytes(&data[..cut]));
    if !kind.is_empty() || cut == data.len() {
        return kind;
    }
    crate::limits::image_kind(&crate::base64::base64_bytes(data))
}

/// The PNGs and the JPEGs the document draws, read before it is drawn: the
/// images named and their kinds checked first, then each read in turn, the
/// bytes of one image at a time, a JPEG's moved into what is read
fn read_images(document: &Value, low_memory: bool) -> Result<HashMap<String, crate::image::ImageData>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut to_read: Vec<&str> = Vec::new();
    for p in El(document).arr("pages") {
        for e in El(p).arr("elements") {
            let e = El(e);
            if e.str("type") != "image" {
                continue;
            }
            let data = image_data_of(document, e)?;
            if !seen.insert(data) {
                continue;
            }
            match kind_of_base64(data) {
                "png" | "jpg" => to_read.push(data),
                "" => return Err(format!("image {} is not a PNG, a JPEG or an SVG", quote(e.str("image")))),
                _ => {}
            }
        }
    }
    let mut read = HashMap::new();
    for data in to_read {
        let image = crate::image::read_image_owned(crate::base64::base64_bytes(data), low_memory)?;
        read.insert(data.to_string(), image);
    }
    Ok(read)
}

impl Drawing<'_> {
    /// drawing.font: each font added once, kerned, as Forms draws it
    pub fn font(&mut self, pdf: &mut Pdf, name: &str) -> Result<FontId, String> {
        if let Some(&id) = self.fonts.get(name) {
            return Ok(id);
        }
        let bytes = self.files.get(name).ok_or_else(|| format!("The font {name} was not read."))?.clone();
        let id = pdf.add_font(bytes)?;
        pdf.fonts[id].set_kern_pairs(true);
        self.fonts.insert(name.to_string(), id);
        Ok(id)
    }
}

fn draw(pdf: &mut Pdf, page: PageId, e: El, drawing: &mut Drawing) -> Result<(), String> {
    let fill = color_of(e.str("fill"));
    let stroke = color_of(e.str("stroke"));
    match e.str("type") {
        "text" => crate::draw_text::draw_text(pdf, page, e, fill, drawing),
        "textblock" => crate::draw_text::draw_text_block(pdf, page, e, fill, stroke, drawing),
        "line" => {
            draw_line(&mut pdf.page(page), e, stroke);
            Ok(())
        }
        "ellipse" => {
            draw_ellipse(&mut pdf.page(page), e, fill, stroke);
            Ok(())
        }
        "table" => crate::draw_text::draw_table(pdf, page, e, drawing),
        "rect" => {
            draw_rect(&mut pdf.page(page), e, fill, stroke);
            Ok(())
        }
        "path" => {
            draw_path(&mut pdf.page(page), e, fill, stroke);
            Ok(())
        }
        "image" => {
            let alt = if trim_space(e.str("alt")).is_empty() { "" } else { e.str("alt") };
            let decoration = alt.is_empty() && !e.bool("artifact");
            if decoration {
                pdf.page(page).add_artifact_bmc();
            }
            crate::draw_text::draw_image(pdf, page, e, alt, drawing)?;
            if decoration {
                pdf.page(page).add_emc();
            }
            Ok(())
        }
        "qrcode" => {
            let text = e.str("text");
            draw_qr_code(
                &mut pdf.page(page),
                text,
                e.num("x"),
                e.num("y"),
                e.num("moduleLength"),
                describe(e, text),
                LEVEL_M,
            )
        }
        _ => Ok(()),
    }
}

/// The description of an element, or what it carries
fn describe<'a>(e: El<'a>, carries: &'a str) -> &'a str {
    if !trim_space(e.str("alt")).is_empty() { e.str("alt") } else { carries }
}

fn draw_ellipse(page: &mut PageRef, e: El, fill: i64, stroke: i64) {
    let text = e.str("text");
    let mut marked = true;
    if !text.is_empty() {
        page.add_bdc("P", "", "", text);
    } else if !e.bool("artifact") {
        page.add_artifact_bmc();
    } else {
        marked = false;
    }
    if fill != TRANSPARENT {
        page.set_brush_color(fill);
        page.fill_ellipse(e.num("cx"), e.num("cy"), e.num("rx"), e.num("ry"));
    }
    if stroke != TRANSPARENT {
        page.set_pen_width(e.num("strokeWidth"));
        page.set_pen_color(stroke);
        page.stroke_ellipse(e.num("cx"), e.num("cy"), e.num("rx"), e.num("ry"));
    }
    if marked {
        page.add_emc();
    }
}

fn draw_line(page: &mut PageRef, e: El, stroke: i64) {
    let mut color = color_to_rgb(0);
    let mut width = 0.5;
    if stroke != TRANSPARENT {
        color = color_to_rgb(stroke);
    }
    if e.num("strokeWidth") > 0.0 {
        width = f(e.num("strokeWidth"));
    }
    let artifact = e.bool("artifact");
    if !artifact {
        page.add_artifact_bmc();
    }
    page.add_artifact_bmc();
    page.save_graphics_state();
    page.set_pen_color_rgb(color);
    page.set_pen_width(width);
    page.set_line_cap_style(BUTT);
    page.set_stroke_dash_pattern("[] 0");
    page.draw_line(f(e.num("x")), f(e.num("y")), f(e.num("x2")), f(e.num("y2")));
    page.restore_graphics_state();
    page.add_emc();
    if !artifact {
        page.add_emc();
    }
}

fn draw_rect(page: &mut PageRef, e: El, fill: i64, stroke: i64) {
    let (x, y, w, h) = (f(e.num("x")), f(e.num("y")), f(e.num("width")), f(e.num("height")));
    if !e.str("text").is_empty() {
        page.add_bdc("P", "", "", e.str("text"));
        if fill != TRANSPARENT {
            page.set_brush_color(fill);
            page.fill_rect(x, y, w, h);
        }
        if stroke != TRANSPARENT {
            page.set_pen_width(e.num("strokeWidth"));
            page.set_pen_color(stroke);
            page.draw_rect(x, y, w, h);
        }
        page.add_emc();
        return;
    }
    draw_rect_on(
        page,
        x,
        y,
        w,
        h,
        f(e.num("rx")),
        (fill != TRANSPARENT).then(|| color_to_rgb(fill)),
        (stroke != TRANSPARENT).then(|| color_to_rgb(stroke)),
        if stroke != TRANSPARENT { f(e.num("strokeWidth")) } else { 0.0 },
    );
    if !e.str("uri").is_empty() {
        page.add_annotation(link_annotation(
            x,
            y,
            f(x + w),
            f(y + h),
            e.str("uri"),
            e.str("lang"),
            e.str("alt"),
            e.str("alt"),
            None,
        ));
    }
}

fn draw_path(page: &mut PageRef, e: El, fill: i64, stroke: i64) {
    let artifact = e.bool("artifact");
    if !artifact {
        page.add_artifact_bmc();
    }
    let points: Vec<_> = e
        .arr("points")
        .iter()
        .map(|p| {
            let p = El(p);
            if p.bool("control") { control_point_c(p.num("x"), p.num("y")) } else { point(p.num("x"), p.num("y")) }
        })
        .collect();
    if fill != TRANSPARENT {
        page.set_brush_color(fill);
        page.draw_path(&points, FILL);
    }
    if stroke != TRANSPARENT {
        page.save_graphics_state();
        page.set_line_cap_style(ROUND_CAP);
        page.set_line_join_style(ROUND_JOIN);
        page.set_pen_width(e.num("strokeWidth"));
        page.set_pen_color(stroke);
        page.draw_path(&points, if e.bool("closed") { CLOSE_AND_STROKE } else { STROKE });
        page.restore_graphics_state();
    }
    if !artifact {
        page.add_emc();
    }
}
