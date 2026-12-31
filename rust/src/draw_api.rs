//! The engine's objects drawn a call at a time, for @pdfjet/core/draw, the
//! classes of TypeScript that look like Java's and C#'s (PDF, Font, Page,
//! TextLine, TextBlock, Rect, Line, Image): each drawOn is one call of a
//! small JSON object to a Session, the PDF being made, which draws it with
//! the engine's TextLine, TextBlock, Rect and Image, as a Rust program would
//! (13 December 2026). A font's and an image's bytes come apart from the
//! JSON. The same calls natively make the same PDF, which tests the classes.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::barcode::{BAR_HEIGHT, Kind, digits_size, draw_linear, linear, linear_height};
use crate::big_table::BigTable;
use crate::builtin_faces::{NORMAL_WIDTH, face_name};
use crate::check_box::{CheckBox, Mark};
use crate::color_names::color_of;
use crate::editor::Edits;
use crate::font::{FontId, f};
use crate::image::Image;
use crate::page::{BUTT, MITER_JOIN, Point, TRANSPARENT, color_to_rgb};
use crate::paragraph::{Paragraph, ParagraphAlignment};
use crate::path::{Path, dash_pattern};
use crate::pdf::{Compliance, Pdf, PdfOptions, Pieces};
use crate::qrcode::{LEVEL_H, LEVEL_L, LEVEL_M, LEVEL_Q, draw_qr_code_in, qr_modules};
use crate::radio_button::RadioButton;
use crate::rect::draw_rect_on;
use crate::svg::draw_svg_on;
use crate::svg_image::{SvgImage, decode_svg};
use crate::table::{ALL, BOTTOM, Cell, CellAlignment, FOOTER, LEFT, RIGHT, Side, TOP, Table};
use crate::text_block::{Alignment, TextBlock};
use crate::text_frame::TextFrame;
use crate::text_line::TextLine;

/// A built-in face's bytes by its name (builtin_faces), or None
pub type FaceLoader = fn(&str) -> Option<Arc<[u8]>>;

/// A PDF being drawn: its fonts by the face asked for, its pages and images
pub struct Session {
    pdf: Pdf,
    /// The PDFs read and the pages written of a PDF that edits others
    /// (PDF.edit() of JavaScript): its pages are of those, and new ones
    edits: Option<Edits>,
    faces: FaceLoader,
    built_in: HashMap<String, FontId>,
    images: Vec<Image>,
    svgs: Vec<SvgImage>,
    /// The TextFrames, each drawn on as many pages as its text takes, a
    /// drawOn at a time, from where the one before stopped
    frames: Vec<TextFrame>,
}

/// The value of a key: a number, or the default without it
fn num(op: &Value, key: &str, default: f64) -> Result<f64, String> {
    match op.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{key}: a number")),
    }
}

fn text<'a>(op: &'a Value, key: &str) -> Result<&'a str, String> {
    match op.get(key) {
        None | Some(Value::Null) => Ok(""),
        Some(v) => v.as_str().ok_or_else(|| format!("{key}: a string")),
    }
}

fn flag(op: &Value, key: &str) -> Result<bool, String> {
    match op.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(v) => v.as_bool().ok_or_else(|| format!("{key}: true or false")),
    }
}

fn index(op: &Value, key: &str) -> Result<usize, String> {
    op.get(key).and_then(Value::as_u64).map(|n| n as usize).ok_or_else(|| format!("{key}: missing"))
}

/// A cell's or a column's alignment: "left" (unless given), "center" or
/// "right"
fn alignment(op: &Value) -> Result<CellAlignment, String> {
    match text(op, "alignment")? {
        "" | "left" => Ok(CellAlignment::Left),
        "center" => Ok(CellAlignment::Center),
        "right" => Ok(CellAlignment::Right),
        _ => Err("alignment: left, center or right".into()),
    }
}

/// The alt description of a figure, which it needs: every PDF of the
/// drawing API is PDF/UA, whose figures say what they show (13 December
/// 2026: an Image or an SVGImage without one was a Figure of no
/// description, which veraPDF fails, and Java draws)
fn needs_alt<'a>(op: &'a Value, what: &str) -> Result<&'a str, String> {
    let alt = text(op, "altDescription")?;
    if alt.trim().is_empty() {
        return Err(format!("altDescription: {what} needs one, what it shows, for a screen reader"));
    }
    Ok(alt)
}

/// A color: 0xRRGGBB as a number, "#rrggbb", a name such as "blue", or
/// -1 or "none" for none
fn color(op: &Value, key: &str, default: i64) -> Result<i64, String> {
    let bad = || format!("{key}: a color, 0xRRGGBB, \"#rrggbb\" or a name such as \"blue\"");
    match op.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Number(n)) => n.as_i64().filter(|c| (-1..=0xffffff).contains(c)).ok_or_else(bad),
        Some(Value::String(s)) => match s.strip_prefix('#') {
            Some(hex) if hex.len() == 6 => i64::from_str_radix(hex, 16).map_err(|_| bad()),
            Some(_) => Err(bad()),
            None => color_of(&s.to_ascii_lowercase()).ok_or_else(bad),
        },
        Some(_) => Err(bad()),
    }
}

/// The colors of keywords, {"Everyone": "darkred", "Pay": 0x006400}, or
/// None without them
fn highlight(op: &Value) -> Result<Option<HashMap<String, i64>>, String> {
    match op.get("highlightColors") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => {
            let mut colors = HashMap::new();
            for (word, value) in map {
                let one = json!({ "highlightColors": value });
                colors.insert(word.clone(), color(&one, "highlightColors", 0)?);
            }
            Ok(Some(colors))
        }
        Some(_) => Err("highlightColors: an object of words and their colors".into()),
    }
}

impl Session {
    /// A PDF of the options: "compliance" ("PDF_A_3A_UA_1", the default,
    /// or "PDF_UA_1"), "title", "author", "subject", "keywords", "creator",
    /// "language" (en-US unless given); or, with
    /// "edit" true, a PDF 1.7 of the pages of PDFs read (editor.rs)
    pub fn new(
        options: &Value,
        faces: FaceLoader,
        create_date: Option<String>,
        uuid: Option<String>,
    ) -> Result<Session, String> {
        let compliance = match text(options, "compliance")? {
            "" | "PDF_A_3A_UA_1" => Compliance::PdfA3aUa1,
            "PDF_UA_1" => Compliance::PdfUa1,
            other => return Err(format!("compliance: PDF_A_3A_UA_1 or PDF_UA_1, not {other:?}")),
        };
        let mut pdf = Pdf::new(PdfOptions { compliance, create_date, uuid, ..PdfOptions::default() });
        let edits = if flag(options, "edit")? { Some(Edits::default()) } else { None };
        pdf.set_title(text(options, "title")?);
        pdf.set_author(text(options, "author")?);
        pdf.set_subject(text(options, "subject")?);
        pdf.set_keywords(text(options, "keywords")?);
        pdf.set_creator(text(options, "creator")?);
        let language = text(options, "language")?;
        pdf.set_language(if language.is_empty() { "en-US" } else { language });
        Ok(Session {
            pdf,
            edits,
            faces,
            built_in: HashMap::new(),
            images: Vec::new(),
            svgs: Vec::new(),
            frames: Vec::new(),
        })
    }

    /// A font of the bytes given, an .otf or a .ttf: its number. Each is a
    /// font of its own, its size and kerning its own, as each of Java's
    /// Fonts is (13 December 2026: two Fonts of one face were one font,
    /// the kerning of one the other's, and the bytes' address its key)
    pub fn add_font(&mut self, bytes: Arc<[u8]>) -> Result<FontId, String> {
        self.pdf.add_font(bytes)
    }

    /// builtin_font for a Font of JavaScript: one of its own
    fn builtin_font_of_its_own(&mut self, op: &Value) -> Result<FontId, String> {
        let name = self.builtin_name(op)?;
        let bytes = (self.faces)(&name).ok_or_else(|| format!("the font {name} is not in this module"))?;
        self.add_font(bytes)
    }

    /// An image of the bytes given, a PNG, a JPEG, a BMP or a WebP: its number,
    /// width and height in points
    pub fn add_image(&mut self, bytes: &[u8]) -> Result<Value, String> {
        let read = crate::image::read_image_with(bytes, false)?;
        if read.color_space == "DeviceCMYK" {
            return Err(crate::image::CMYK_REFUSED.to_string());
        }
        let image = Image::from(&mut self.pdf.core, read);
        let (w, h) = (image.width(), image.height());
        self.images.push(image);
        Ok(json!({"image": self.images.len() - 1, "width": w, "height": h}))
    }

    /// An SVG read, with its text: its number, width and height
    pub fn add_svg(&mut self, bytes: &[u8]) -> Result<Value, String> {
        let svg = SvgImage::new_with_text(&decode_svg(bytes)?)?;
        let (w, h) = (svg.get_width(), svg.get_height());
        self.svgs.push(svg);
        Ok(json!({"svg": self.svgs.len() - 1, "width": w, "height": h}))
    }

    /// A built-in font: "family" ("Plex Sans", "Cascadia Mono"), "weight"
    /// (100 to 900), "width" (50 to 200 percent, Plex Sans) and "italic"
    fn builtin_font(&mut self, op: &Value) -> Result<FontId, String> {
        let name = self.builtin_name(op)?;
        if let Some(&id) = self.built_in.get(&name) {
            return Ok(id);
        }
        let bytes = (self.faces)(&name).ok_or_else(|| format!("the font {name} is not in this module"))?;
        let id = self.add_font(bytes)?;
        self.built_in.insert(name, id);
        Ok(id)
    }

    /// The name of the built-in face of a family, weight, width and slant
    fn builtin_name(&self, op: &Value) -> Result<String, String> {
        let family = text(op, "family")?;
        let weight = num(op, "weight", 400.0)?;
        let width = num(op, "width", NORMAL_WIDTH)?;
        let italic = flag(op, "italic")?;
        if !(100.0..=900.0).contains(&weight) {
            return Err("a weight is from 100 to 900".into());
        }
        if !(50.0..=200.0).contains(&width) {
            return Err("a width is from 50 to 200 percent".into());
        }
        let name = match family {
            "Plex Sans" => face_name("IBMPlexSans", weight, width, italic),
            "Cascadia Mono" if !italic => face_name("CascadiaMono", weight, NORMAL_WIDTH, false),
            _ => {
                return Err(format!(
                    "the font \"{family}\"{} is not built in: give its bytes, new Font(pdf, bytes)",
                    if italic { ", italic," } else { "" }
                ));
            }
        };
        Ok(name)
    }

    fn font_of(&self, op: &Value) -> Result<FontId, String> {
        let id = index(op, "font")?;
        if id >= self.pdf.fonts.len() {
            return Err("font: not a font of this PDF".into());
        }
        Ok(id)
    }

    fn page_of(&self, op: &Value) -> Result<usize, String> {
        let id = index(op, "page")?;
        if id >= self.pdf.pages.len() {
            return Err("page: not a page of this PDF".into());
        }
        Ok(id)
    }

    /// A PDF read, whose pages a PDF that edits others takes: {"doc": its
    /// number, "pages": how many it has}
    pub fn read(&mut self, bytes: Vec<u8>, password: &str) -> Result<Value, String> {
        let edits = self.edits.as_mut().ok_or("read: a PDF made with PDF.edit() reads PDFs")?;
        #[cfg(feature = "encryption")]
        let doc = if password.is_empty() { edits.read(bytes)? } else { edits.read_with_password(bytes, password)? };
        #[cfg(not(feature = "encryption"))]
        let doc = if password.is_empty() {
            edits.read(bytes)?
        } else {
            return Err("This module opens no PDF with a password.".into());
        };
        Ok(json!({"doc": doc, "pages": edits.page_count(doc)}))
    }

    /// The calls of a PDF that edits others: "pages" takes pages of a PDF
    /// read ("doc"; "numbers", or all of them, or all but those of
    /// "except"), "rotation" turns a page
    fn edit(&mut self, op: &Value) -> Result<Value, String> {
        let edits = self.edits.as_mut().ok_or("a PDF made with PDF.edit() edits PDFs")?;
        let numbers = |key: &str| -> Result<Option<Vec<usize>>, String> {
            match op.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|v| v.as_u64().map(|n| n as usize).ok_or_else(|| format!("{key}: page numbers")))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some),
                Some(_) => Err(format!("{key}: page numbers")),
            }
        };
        match text(op, "op")? {
            "pages" => {
                let doc = index(op, "doc")?;
                let pages = match (numbers("numbers")?, numbers("except")?) {
                    (Some(n), _) => edits.add_pages(&mut self.pdf, doc, &n)?,
                    (None, Some(e)) => edits.add_pages_except(&mut self.pdf, doc, &e)?,
                    (None, None) => edits.add_all_pages(&mut self.pdf, doc)?,
                };
                let pages: Vec<Value> = pages
                    .iter()
                    .map(|&p| {
                        let page = &self.pdf.pages[p];
                        json!({"page": p, "width": page.width, "height": page.height, "rotation": edits.rotation(p)})
                    })
                    .collect();
                Ok(json!({"pages": pages}))
            }
            "rotation" => {
                let page = self.page_of(op)?;
                let edits = self.edits.as_mut().expect("edits");
                // Without "degrees" it only says how far the page is turned
                if op.get("degrees").is_some_and(|v| !v.is_null()) {
                    let degrees = num(op, "degrees", 0.0)?;
                    if degrees.fract() == 0.0 {
                        edits.set_rotation(page, degrees as i64);
                    }
                }
                Ok(json!({"rotation": edits.rotation(page)}))
            }
            _ => unreachable!("an op of call"),
        }
    }

    /// What the PDF says of itself: "title", "author", "subject",
    /// "keywords" and "creator", those given. A PDF that edits others keeps
    /// what the first of them says of the rest
    fn info(&mut self, op: &Value) -> Result<Value, String> {
        for key in ["title", "author", "subject", "keywords", "creator"] {
            if op.get(key).is_none_or(Value::is_null) {
                continue;
            }
            let value = text(op, key)?;
            match (&mut self.edits, key) {
                (Some(edits), "title") => edits.set_title(value),
                (Some(edits), "author") => edits.set_author(value),
                (Some(edits), "subject") => edits.set_subject(value),
                (Some(edits), "keywords") => edits.set_keywords(value),
                (Some(edits), _) => edits.set_creator(value),
                (None, "title") => self.pdf.set_title(value),
                (None, "author") => self.pdf.set_author(value),
                (None, "subject") => self.pdf.set_subject(value),
                (None, "keywords") => self.pdf.set_keywords(value),
                (None, _) => self.pdf.set_creator(value),
            }
        }
        Ok(json!({}))
    }

    /// One call: "op" says which, the rest its values; the answer, JSON
    pub fn call(&mut self, op: &Value) -> Result<Value, String> {
        match text(op, "op")? {
            "font" => Ok(json!({"font": self.builtin_font_of_its_own(op)?})),
            "kerning" => {
                let font = self.font_of(op)?;
                self.pdf.fonts[font].set_kern_pairs(flag(op, "on")?);
                Ok(json!({}))
            }
            "metrics" => {
                let font = &self.pdf.fonts[self.font_of(op)?];
                let size = num(op, "size", 12.0)?;
                let runes: Vec<u32> = text(op, "text")?.chars().map(|c| c as u32).collect();
                Ok(json!({
                    "width": font.string_width(size, &runes),
                    "ascent": font.get_ascent(size),
                    "descent": font.get_descent(size),
                    "bodyHeight": font.get_body_height(size),
                }))
            }
            "page" => {
                let (width, height) = (num(op, "width", 612.0)?, num(op, "height", 792.0)?);
                let page = match &mut self.edits {
                    Some(edits) => edits.new_page(&mut self.pdf, width, height)?,
                    None => self.pdf.new_page(width, height)?,
                };
                Ok(json!({"page": page}))
            }
            "info" => self.info(op),
            "pages" | "rotation" => self.edit(op),
            "textLine" => self.text_line(op),
            "textBlock" => self.text_block(op),
            "textFrame" => self.text_frame(op),
            "bigTable" if self.edits.is_some() => {
                Err("A BigTable makes pages of its own, which a PDF that edits others cannot take yet.".into())
            }
            "bigTable" => self.big_table(op),
            "barcode" => self.barcode(op),
            "checkBox" => self.check_box(op),
            "radioButton" => self.radio_button(op),
            "path" => self.path(op),
            "svg" => self.svg(op),
            "table" => self.table(op),
            "rect" => {
                let page = self.page_of(op)?;
                let (x, y) = (num(op, "x", 0.0)?, num(op, "y", 0.0)?);
                let (w, h) = (num(op, "width", 0.0)?, num(op, "height", 0.0)?);
                let rgb = |c: i64| (c != TRANSPARENT).then(|| color_to_rgb(c));
                let fill = rgb(color(op, "fillColor", TRANSPARENT)?);
                let border = rgb(color(op, "borderColor", TRANSPARENT)?);
                let border_width = num(op, "borderWidth", 0.5)?;
                let radius = num(op, "cornerRadius", 0.0)?;
                draw_rect_on(&mut self.pdf.page(page), x, y, w, h, radius, fill, border, border_width);
                Ok(json!({"x": f(x + w), "y": f(y + h)}))
            }
            "line" => {
                let page = self.page_of(op)?;
                let (x1, y1) = (num(op, "x1", 0.0)?, num(op, "y1", 0.0)?);
                let (x2, y2) = (num(op, "x2", 0.0)?, num(op, "y2", 0.0)?);
                // Read before the page is written to: a refusal leaves it
                // as it was (13 December 2026: an open artifact and q)
                let (pen, width) = (color(op, "color", 0)?, num(op, "width", 0.5)?);
                let mut p = self.pdf.page(page);
                p.add_artifact_bmc();
                p.save_graphics_state();
                p.set_pen_color(pen);
                p.set_pen_width(width);
                p.move_to(f(x1), f(y1));
                p.line_to(f(x2), f(y2));
                p.stroke_path();
                p.restore_graphics_state();
                p.add_emc();
                Ok(json!({"x": f(x1.max(x2)), "y": f(y1.max(y2))}))
            }
            "image" => {
                let page = self.page_of(op)?;
                let alt = needs_alt(op, "an image")?;
                let id = index(op, "image")?;
                let image = self.images.get_mut(id).ok_or("image: not an image of this PDF")?;
                let (w, h) = (num(op, "width", 0.0)?, num(op, "height", 0.0)?);
                if w > 0.0 && h > 0.0 {
                    image.set_size(w, h);
                }
                let (x, y) = (num(op, "x", 0.0)?, num(op, "y", 0.0)?);
                image.set_location(x, y);
                image.set_alt_description(alt);
                let (iw, ih) = (image.width(), image.height());
                image.draw_on(&mut self.pdf.page(page));
                Ok(json!({"x": f(x + iw), "y": f(y + ih)}))
            }
            other => Err(format!("op: not one, {other:?}")),
        }
    }

    /// A barcode, as Java's Barcode and QRCode: type "ean13", "upca",
    /// "code128" or "qr"; its top left at x and y; moduleLength (0.75, a
    /// QR code's 2); a bar code's bars barHeightFactor modules tall (50),
    /// its digits under them in the font, if any, sized to the module (10
    /// points at 0.75); a QR code's errorCorrection L, M (unless given), Q
    /// or H; color; and its altDescription, which it needs: what it holds.
    /// Returns the bottom right of what it drew
    fn barcode(&mut self, op: &Value) -> Result<Value, String> {
        let page = self.page_of(op)?;
        let content = text(op, "text")?;
        if content.is_empty() {
            return Err("text: a barcode needs its text".into());
        }
        let alt = needs_alt(op, "a barcode")?;
        let kind = match text(op, "type")? {
            "qr" => None,
            "ean13" => Some(Kind::Ean13),
            "upca" => Some(Kind::UpcA),
            "code128" => Some(Kind::Code128),
            _ => return Err("type: ean13, upca, code128 or qr".into()),
        };
        let (x, y) = (num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        let module = num(op, "moduleLength", if kind.is_some() { 0.75 } else { 2.0 })?;
        if module <= 0.0 {
            return Err("moduleLength: points, more than 0".into());
        }
        let ink = color(op, "color", 0)?;
        let ink = if ink == TRANSPARENT { 0 } else { ink };
        let Some(kind) = kind else {
            let level = match text(op, "errorCorrection")? {
                "" | "M" => LEVEL_M,
                "L" => LEVEL_L,
                "Q" => LEVEL_Q,
                "H" => LEVEL_H,
                _ => return Err("errorCorrection: L, M, Q or H".into()),
            };
            let size = f(f(module) * qr_modules(content, level)?.len() as f64);
            draw_qr_code_in(&mut self.pdf.page(page), content, x, y, module, alt, level, ink)?;
            return Ok(json!({"x": f(f(x) + size), "y": f(f(y) + size)}));
        };
        if op.get("errorCorrection").is_some_and(|v| !v.is_null()) {
            return Err("errorCorrection: a QR code's, and this barcode is not one".into());
        }
        let code = linear(kind, content)?;
        let factor = num(op, "barHeightFactor", BAR_HEIGHT)?;
        if factor <= 0.0 {
            return Err("barHeightFactor: more than 0".into());
        }
        let (module, h) = (f(module), f(f(module) * f(factor)));
        let digits = match op.get("font") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let font = self.font_of(op)?;
                Some((font, digits_size(kind, &code, module, &self.pdf.fonts[font])))
            }
        };
        let height = linear_height(&code, module, h, digits.map(|(font, size)| (&self.pdf.fonts[font], size)));
        let (x, y) = (f(x), f(y));
        let (_, right) = draw_linear(&mut self.pdf.page(page), &code, x, y, module, h, digits, ink, alt);
        Ok(json!({"x": right, "y": f(y + height)}))
    }

    /// A check box, as Java's CheckBox: its label, in a font and size, x and
    /// y, the mark "check" or "x", the colors of the box and of the mark
    /// (black unless given), and what is said of it. With no page it is
    /// measured, not drawn. Returns where it ends
    fn check_box(&mut self, op: &Value) -> Result<Value, String> {
        let mut b = CheckBox::new(self.font_of(op)?, num(op, "size", 12.0)?, text(op, "label")?);
        b.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        b.check(match text(op, "mark")? {
            "" => Mark::Uncheck,
            "check" => Mark::Check,
            "x" => Mark::X,
            _ => return Err("mark: check or x".into()),
        });
        b.set_border_color(color(op, "borderColor", 0)?);
        b.set_checkmark_color(color(op, "checkmarkColor", 0)?);
        b.set_uri_action(text(op, "uri")?);
        b.set_alt_description(text(op, "altDescription")?);
        b.set_actual_text(text(op, "actualText")?);
        let (x, y) = match self.page_or_measure(op)? {
            Some(page) => b.draw_on(&mut self.pdf.page(page)),
            None => b.end(&self.pdf.fonts),
        };
        Ok(json!({"x": x, "y": y}))
    }

    /// A radio button, as Java's RadioButton: as a check box, "selected" or
    /// not, in black
    fn radio_button(&mut self, op: &Value) -> Result<Value, String> {
        let mut b = RadioButton::new(self.font_of(op)?, num(op, "size", 12.0)?, text(op, "label")?);
        b.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        b.select(flag(op, "selected")?);
        b.set_uri_action(text(op, "uri")?);
        b.set_alt_description(text(op, "altDescription")?);
        b.set_actual_text(text(op, "actualText")?);
        let (x, y) = match self.page_or_measure(op)? {
            Some(page) => b.draw_on(&mut self.pdf.page(page)),
            None => b.end(&self.pdf.fonts),
        };
        Ok(json!({"x": x, "y": y}))
    }

    /// The page to draw on, or None to measure
    fn page_or_measure(&self, op: &Value) -> Result<Option<usize>, String> {
        match op.get("page") {
            None | Some(Value::Null) => Ok(None),
            Some(_) => self.page_of(op).map(Some),
        }
    }

    /// A path, as Java's Path: points, each [x, y] or [x, y, "c" | "v" |
    /// "y"], a control point of a curve; drawn offset by x and y; stroked
    /// in color, strokeWidth (0.5) wide, in a dashPattern, its lineCapStyle
    /// and lineJoinStyle "butt" | "round" | "square" and "miter" | "round" |
    /// "bevel", and closed; or filled with fillShape. Returns the largest x
    /// and y of its points
    fn path(&mut self, op: &Value) -> Result<Value, String> {
        let page = self.page_of(op)?;
        let bad = || "points: [x, y] or [x, y, \"c\" | \"v\" | \"y\"], each".to_string();
        let mut points = Vec::new();
        for point in op.get("points").and_then(Value::as_array).ok_or_else(bad)? {
            let a = point.as_array().filter(|a| a.len() == 2 || a.len() == 3).ok_or_else(bad)?;
            let n = |v: &Value| v.as_f64().filter(|n| n.is_finite()).ok_or_else(bad);
            let control = match a.get(2).map(|c| c.as_str()) {
                None => None,
                Some(Some("c")) => Some(b'c'),
                Some(Some("v")) => Some(b'v'),
                Some(Some("y")) => Some(b'y'),
                Some(_) => return Err(bad()),
            };
            points.push(Point { x: f(n(&a[0])?), y: f(n(&a[1])?), control });
        }
        let cap = match text(op, "lineCapStyle")? {
            "" | "butt" => BUTT,
            "round" => 1,
            "square" => 2,
            _ => return Err("lineCapStyle: butt, round or square".into()),
        };
        let join = match text(op, "lineJoinStyle")? {
            "" | "miter" => MITER_JOIN,
            "round" => 1,
            "bevel" => 2,
            _ => return Err("lineJoinStyle: miter, round or bevel".into()),
        };
        let pattern = match text(op, "dashPattern")? {
            "" => "[] 0".to_string(),
            pattern => dash_pattern(pattern).map_err(|e| format!("dashPattern: {e}"))?,
        };
        let width = num(op, "strokeWidth", 0.5)?;
        if width < 0.0 {
            return Err("strokeWidth: 0 or more".into());
        }
        let ink = color(op, "color", 0)?;
        let path = Path {
            points,
            color: if ink == TRANSPARENT { 0 } else { ink },
            width,
            pattern,
            fill_shape: flag(op, "fillShape")?,
            closed: flag(op, "closed")?,
            line_cap_style: cap,
            line_join_style: join,
            x: num(op, "x", 0.0)?,
            y: num(op, "y", 0.0)?,
        };
        if let Some(problem) = path.problem() {
            return Err(problem.into());
        }
        let (x, y) = path.draw_on(&mut self.pdf.page(page));
        Ok(json!({"x": x, "y": y}))
    }

    /// An SVG read before, as Java's SVGImage: scaled by scale (1), its top
    /// left at x and y, one Figure of its altDescription; its paths of the
    /// language's choices (the PDF's unless given); its text in the font,
    /// a weight of 600 or more in boldFont, Plex Sans and its bold unless
    /// given. Returns its bottom right corner. The SVG read is kept as it
    /// was, to be drawn again
    fn svg(&mut self, op: &Value) -> Result<Value, String> {
        let page = self.page_of(op)?;
        let id = index(op, "svg")?;
        let scale = num(op, "scale", 1.0)?;
        if scale <= 0.0 {
            return Err("scale: more than 0".into());
        }
        let alt = needs_alt(op, "an SVG")?.to_string();
        let read = self.svgs.get(id).ok_or("svg: not an SVG of this PDF")?;
        let mut svg = if scale != 1.0 { read.scaled_copy(scale) } else { read.deep_clone() };
        svg.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        let has_text = svg.has_text();
        let (font, bold) = match (op.get("font").filter(|v| !v.is_null()), op.get("boldFont").filter(|v| !v.is_null()))
        {
            (None, None) if !has_text => (None, None),
            (font, bold) => {
                let font = match font {
                    Some(_) => self.font_of(op)?,
                    None => self.builtin_font(&json!({"family": "Plex Sans"}))?,
                };
                let bold = match bold {
                    Some(_) => self.font_of(&json!({"font": op["boldFont"]}))?,
                    None => self.builtin_font(&json!({"family": "Plex Sans", "weight": 700}))?,
                };
                (Some(font), Some(bold))
            }
        };
        let language = match text(op, "language")? {
            "" => self.pdf.language.clone(),
            language => language.to_string(),
        };
        let (x, y, w, h) = (svg.x, svg.y, svg.get_width(), svg.get_height());
        draw_svg_on(&mut self.pdf.page(page), &svg, &alt, &language, font, bold)?;
        Ok(json!({"x": f(x + w), "y": f(y + h)}))
    }

    /// A table of cells, as Java's Table: rows of cells, each {text, font,
    /// size, color, backgroundColor, alignment, borders: [[side, visible],
    /// ...] in order, padding: {top, bottom, left, right}, fallbackFont};
    /// the first row the header, the last footerRows the footer; steps, the
    /// table's setters in the order they were called; x and y, the top of
    /// the rows on the pages after the first, firstPageTopMargin theirs on
    /// the first, and bottomMargin. Drawn from the page given, the last
    /// added, onto as many new pages of pageWidth by pageHeight (the page's
    /// size) as it takes, each with the header again. Returns the pages,
    /// the page given first, and the right and the bottom of the table
    fn table(&mut self, op: &Value) -> Result<Value, String> {
        let page = self.page_of(op)?;
        if page + 1 != self.pdf.pages.len() {
            return Err(crate::page::PAGE_WRITTEN.into());
        }
        let bad_rows = || "rows: an array of rows, each an array of cells".to_string();
        // The cells' styles, each once: a cell [style, text] is its style's
        // cell with its text (23 December 2026: each cell an object of its
        // style, 196 bytes of JSON a cell, took most of a table's time)
        let mut styles = Vec::new();
        for style in op.get("styles").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            styles.push(self.cell(style)?);
        }
        let mut rows = Vec::new();
        for row in op.get("rows").and_then(Value::as_array).ok_or_else(bad_rows)? {
            let mut cells = Vec::new();
            for c in row.as_array().ok_or_else(bad_rows)? {
                cells.push(match c {
                    Value::Array(pair) => {
                        let bad = || "rows: a cell [style, text], style a number of styles".to_string();
                        let style = pair.first().and_then(Value::as_u64).and_then(|i| styles.get(i as usize));
                        let mut cell = style.ok_or_else(bad)?.clone();
                        cell.text =
                            pair.get(1).and_then(Value::as_str).ok_or_else(bad)?.chars().map(|c| c as u32).collect();
                        cell
                    }
                    _ => self.cell(c)?,
                });
            }
            // Every row as many cells as the header (13 December 2026: an
            // empty row panicked)
            if rows.first().is_some_and(|h: &Vec<Cell>| h.len() != cells.len()) || cells.is_empty() {
                return Err("rows: each row as many cells as the header, one at least".into());
            }
            rows.push(cells);
        }
        let footer_rows = num(op, "footerRows", 0.0)?;
        if footer_rows < 0.0 || footer_rows.fract() != 0.0 || footer_rows as usize >= rows.len().max(1) {
            return Err("footerRows: a number of rows after the header".into());
        }
        let n = rows.len();
        for row in rows.iter_mut().skip(n - footer_rows as usize) {
            for cell in row {
                cell.properties |= FOOTER;
            }
        }
        let mut table = Table::new(rows);
        for step in op.get("steps").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            self.table_step(&mut table, step)?;
        }
        let (x, y) = (num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        table.set_location(x, y);
        table.set_first_page_top_margin(num(op, "firstPageTopMargin", 0.0)?);
        table.set_bottom_margin(num(op, "bottomMargin", 0.0)?);
        let (w, h) = (self.pdf.pages[page].width, self.pdf.pages[page].height);
        let size = (num(op, "pageWidth", w)?, num(op, "pageHeight", h)?);
        // The footer of each of its pages, as a BigTable's: drawn before the
        // pages are added, which writes them (22 December 2026: a footer
        // drawn on its pages after drawOn found them written)
        let footer = match op.get("footer").filter(|v| !v.is_null()) {
            None => None,
            Some(footer) => {
                let text = footer.get("text").and_then(Value::as_str).ok_or("footer.text: a string")?;
                let font = self.font_of(footer)?;
                let size = num(footer, "size", 12.0)?;
                let offset = num(footer, "offset", self.pdf.fonts[font].get_ascent(size))?;
                Some((text.to_string(), font, size, offset, color(footer, "color", 0)?))
            }
        };
        // The page given drawn on with the pages after it, and
        // added back: its number, the id the table draws it with, is the
        // one it had (table.rs)
        let first = self.pdf.pages.pop().expect("the page given");
        let mut pages = vec![first];
        let drawn = table.draw_on_pages_from(&mut self.pdf, &mut pages, 0, size);
        if let (Ok(_), Some((text, font, size, offset, color))) = (&drawn, footer) {
            let count = pages.len();
            for i in 0..count {
                let text = text.replace("{page}", &(i + 1).to_string()).replace("{pages}", &count.to_string());
                let mut line = TextLine::new(font, size, &text);
                line.set_text_color(color);
                line.set_decoration_color(color);
                line.draw_as_footer(&mut self.pdf.detached_page(&mut pages, i), offset);
            }
        }
        let mut pages = pages.into_iter();
        self.pdf.pages.extend(pages.next());
        let mut ids = vec![page];
        for p in pages {
            ids.push(self.pdf.add_page(p));
        }
        let end = drawn?;
        Ok(json!({"pages": ids, "x": f(f(x) + table.get_width()), "y": end}))
    }

    fn cell(&self, c: &Value) -> Result<Cell, String> {
        let font = self.font_of(c)?;
        let runes: Vec<u32> = text(c, "text")?.chars().map(|c| c as u32).collect();
        let mut cell = Cell::new(font, num(c, "size", 12.0)?, runes);
        cell.line_breaks = true;
        if c.get("fallbackFont").is_some_and(|v| !v.is_null()) {
            cell.fallback_font = self.font_of(&json!({"font": c["fallbackFont"]}))?;
        }
        cell.set_text_color(color(c, "color", 0)?);
        cell.set_background_color(color(c, "backgroundColor", TRANSPARENT)?);
        cell.alignment = alignment(c)?;
        if c.get("borderWidth").is_some_and(|v| !v.is_null()) {
            cell.border_width = num(c, "borderWidth", 0.0)?;
        }
        if c.get("borderColor").is_some_and(|v| !v.is_null()) {
            cell.border_color = color(c, "borderColor", 0)?;
        }
        for border in c.get("borders").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let bad = || "borders: [side, visible], side top, bottom, left, right or all".to_string();
            let side = match border.get(0).and_then(Value::as_str) {
                Some("top") => TOP,
                Some("bottom") => BOTTOM,
                Some("left") => LEFT,
                Some("right") => RIGHT,
                Some("all") => ALL,
                _ => return Err(bad()),
            };
            cell.set_border(side, border.get(1).and_then(Value::as_bool).ok_or_else(bad)?);
        }
        if let Some(padding) = c.get("padding").filter(|v| !v.is_null()) {
            for (key, side) in
                [("top", Side::Top), ("bottom", Side::Bottom), ("left", Side::Left), ("right", Side::Right)]
            {
                if padding.get(key).is_some() {
                    cell.set_padding(side, num(padding, key, 0.0)?);
                }
            }
        }
        Ok(cell)
    }

    /// A setter of Java's Table: [name, its arguments...]
    fn table_step(&mut self, table: &mut Table, step: &Value) -> Result<(), String> {
        let a = step.as_array().filter(|a| !a.is_empty()).ok_or("steps: [name, arguments...], each")?;
        let name = a[0].as_str().unwrap_or("");
        let number = |i: usize| -> Result<f64, String> {
            a.get(i).and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or_else(|| format!("{name}: a number"))
        };
        let column = |i: usize| -> Result<usize, String> {
            a.get(i).and_then(Value::as_u64).map(|n| n as usize).ok_or_else(|| format!("{name}: a column, from 0"))
        };
        match name {
            "autoAdjustColumnWidths" => table.auto_adjust_column_widths(&self.pdf.fonts),
            "fitToWidth" => table.fit_to_width(number(1)?),
            "setWidth" => table.set_width(number(1)?)?,
            "setColumnWidth" => table.set_column_width(column(1)?, number(2)?),
            "setColumnWidthsInPercent" => {
                let percents = a[1..].iter().map(|v| v.as_f64().filter(|n| n.is_finite() && *n >= 0.0));
                let percents: Option<Vec<f64>> = percents.collect();
                table.set_column_widths_in_percent(&percents.ok_or("setColumnWidthsInPercent: numbers")?);
            }
            "rightAlignNumbers" => table.right_align_numbers(),
            "setTextAlignmentInColumn" => {
                let a = alignment(&json!({"alignment": a.get(2)}))?;
                table.set_text_alignment_in_column(column(1)?, a);
            }
            "setCellBorders" => {
                table.set_cell_borders(a.get(1).and_then(Value::as_bool).ok_or("setCellBorders: true or false")?)
            }
            "setCellBorderColor" => table.set_cell_border_color(color(&json!({"color": a.get(1)}), "color", 0)?),
            "setHeaderRowStyle" => {
                let font = self.font_of(&json!({"font": a.get(1)}))?;
                let text_color = color(&json!({"c": a.get(2)}), "c", 0)?;
                let background = color(&json!({"c": a.get(3)}), "c", TRANSPARENT)?;
                // The header's size the font's in JavaScript, which the
                // engine's font takes for the call: its size is put back
                let size = number(4)?;
                if size <= 0.0 {
                    return Err("setHeaderRowStyle: a font of a size".into());
                }
                let before = std::mem::replace(&mut self.pdf.fonts[font].size, size);
                table.set_header_row_style(&self.pdf.fonts, font, text_color, background);
                self.pdf.fonts[font].size = before;
            }
            _ => return Err(format!("steps: no setter {name:?}")),
        }
        Ok(())
    }

    fn text_line(&mut self, op: &Value) -> Result<Value, String> {
        let page = self.page_of(op)?;
        let line = self.line_of(op)?;
        let width = line.get_width(&self.pdf.fonts);
        let (x, y) = (line.x, line.y);
        line.draw_on(&mut self.pdf.page(page));
        Ok(json!({"x": f(x + width), "y": y}))
    }

    /// A TextFrame drawn on a page from where its last drawOn stopped, or
    /// skipped past what fits with "skip": the paragraphs, each of text
    /// lines, the first time, then its number, "frame"; its location, width
    /// and height (0, as tall as its text) each time, and the ascent of its
    /// first row in the word processor's layout. Where it ended, the bottom
    /// of its text, whether it has more, and the ascent its first row needs
    fn text_frame(&mut self, op: &Value) -> Result<Value, String> {
        let id = match op.get("frame") {
            Some(v) if !v.is_null() => {
                let id = v.as_u64().map(|n| n as usize).filter(|&n| n < self.frames.len());
                id.ok_or("frame: not a TextFrame of this PDF")?
            }
            _ => {
                let bad = || "paragraphs: an array of paragraphs, each of text lines".to_string();
                let mut paragraphs = Vec::new();
                for p in op.get("paragraphs").and_then(Value::as_array).ok_or_else(bad)? {
                    let mut paragraph = Paragraph::new();
                    // A frame's text is content, each paragraph an element of
                    // the structure: an artifact, a footer, is a TextLine
                    // (23 December 2026: a paragraph of the type Artifact was
                    // an element of it, which PDF/UA has not)
                    let artifact = || {
                        "structureType: a TextFrame's text is content, not an Artifact; draw a page's footer \
                                       as a TextLine"
                            .to_string()
                    };
                    for op in p.get("lines").and_then(Value::as_array).ok_or_else(bad)? {
                        let line = self.line_of(op)?;
                        if line.structure_type == "Artifact" {
                            return Err(artifact());
                        }
                        if flag(op, "joined")? {
                            paragraph.add_joined(line);
                        } else {
                            paragraph.add(line);
                        }
                    }
                    if let Some(label) = p.get("listLabel").filter(|v| !v.is_null()) {
                        let label = self.line_of(label)?;
                        if label.structure_type == "Artifact" {
                            return Err(artifact());
                        }
                        paragraph.set_list_label(label, num(p, "listIndent", 0.0)?);
                    }
                    let structure = text(p, "structureType")?;
                    if structure == "Artifact" {
                        return Err(artifact());
                    }
                    if !structure.is_empty() {
                        paragraph.set_structure_type(structure);
                    }
                    match text(p, "alignment")? {
                        "" => {}
                        "left" => paragraph.set_text_alignment(ParagraphAlignment::Left),
                        "center" => paragraph.set_text_alignment(ParagraphAlignment::Center),
                        "right" => paragraph.set_text_alignment(ParagraphAlignment::Right),
                        "justify" => paragraph.set_text_alignment(ParagraphAlignment::Justify),
                        other => return Err(format!("alignment: left, center, right or justify, not {other:?}")),
                    }
                    paragraphs.push(paragraph);
                }
                let mut frame = TextFrame::new(paragraphs);
                if op.get("lineSpacing").is_some_and(|v| !v.is_null()) {
                    frame.set_line_spacing(num(op, "lineSpacing", 1.0)?);
                }
                if op.get("paragraphGap").is_some_and(|v| !v.is_null()) {
                    frame.set_paragraph_gap(num(op, "paragraphGap", 0.0)?);
                }
                frame.set_word_processor_layout(flag(op, "wordProcessorLayout")?);
                self.frames.push(frame);
                self.frames.len() - 1
            }
        };
        let skip = flag(op, "skip")?;
        let page = if skip { None } else { Some(self.page_of(op)?) };
        let (x, y) = (num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        let (w, h) = (num(op, "width", 500.0)?, num(op, "height", 0.0)?);
        let ascent = num(op, "firstRowAscent", 0.0)?;
        let frame = &mut self.frames[id];
        frame.set_first_row_ascent(ascent);
        frame.set_location(x, y);
        frame.set_width(w);
        frame.set_height(h);
        let (x, y) = match page {
            None => frame.skip(&self.pdf.fonts),
            Some(page) => {
                let mut p = self.pdf.page(page);
                let fonts = p.fonts;
                frame.draw_on(fonts, Some(&mut p))
            }
        };
        let (bottom, more) = (frame.get_text_bottom(), frame.has_more_text());
        let ascent = frame.get_first_row_ascent();
        Ok(json!({"frame": id, "x": x, "y": y, "bottom": bottom, "more": more, "firstRowAscent": ascent}))
    }

    /// A TextLine of the op's font, size, text and settings
    fn line_of(&self, op: &Value) -> Result<TextLine, String> {
        let font = self.font_of(op)?;
        let mut line = TextLine::new(font, num(op, "size", 12.0)?, text(op, "text")?);
        line.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        line.set_text_color(color(op, "color", 0)?);
        line.set_decoration_color(color(op, "decorationColor", color(op, "color", 0)?)?);
        let structure = text(op, "structureType")?;
        if !structure.is_empty() {
            line.structure_type = structure.into();
        }
        line.language = text(op, "language")?.into();
        let alt = text(op, "altDescription")?;
        if !alt.is_empty() {
            line.alt_description = Some(alt.into());
        }
        line.uri = text(op, "uri")?.into();
        line.underline = flag(op, "underline")?;
        line.strikeout = flag(op, "strikeout")?;
        if let Some(colors) = highlight(op)? {
            line.set_highlight_colors(colors);
        }
        Ok(line)
    }

    fn text_block(&mut self, op: &Value) -> Result<Value, String> {
        let font = self.font_of(op)?;
        let mut block = TextBlock::new(font, num(op, "size", 12.0)?, text(op, "text")?);
        block.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        block.set_size(num(op, "width", 500.0)?, num(op, "height", 0.0)?);
        block.set_padding(num(op, "padding", 0.0)?);
        block.set_line_spacing(num(op, "lineSpacing", 1.0)?);
        block.set_text_color(color(op, "color", 0)?);
        block.set_border_color(color(op, "borderColor", TRANSPARENT)?);
        block.set_border_width(num(op, "borderWidth", 0.5)?);
        block.set_corner_radius(num(op, "cornerRadius", 0.0)?);
        block.language = text(op, "language")?.into();
        block.alignment = match text(op, "alignment")? {
            "" | "left" => Alignment::Left,
            "center" => Alignment::Center,
            "right" => Alignment::Right,
            other => return Err(format!("alignment: left, center or right, not {other:?}")),
        };
        let structure = text(op, "structureType")?;
        if !structure.is_empty() {
            block.structure_type = structure.into();
        }
        block.underline = flag(op, "underline")?;
        block.strikeout = flag(op, "strikeout")?;
        if let Some(colors) = highlight(op)? {
            block.set_highlight_colors(colors);
        }
        if flag(op, "measure")? {
            let h = block.get_height(&self.pdf.fonts);
            return Ok(json!({"height": h}));
        }
        let page = self.page_of(op)?;
        let (x, y) = block.draw_on(&mut self.pdf.page(page));
        Ok(json!({"x": x, "y": y}))
    }

    /// A BigTable: its header and rows, the header's font and the rows'
    /// (each at its size), the size of the pages it adds, its setters'
    /// values; the pages it drew on and where its last row ends
    fn big_table(&mut self, op: &Value) -> Result<Value, String> {
        let count = self.pdf.fonts.len();
        let font = |key: &str| -> Result<Option<FontId>, String> {
            match op.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => {
                    let id = v.as_u64().map(|n| n as usize).filter(|&n| n < count);
                    id.map(Some).ok_or_else(|| format!("{key}: not a font of this PDF"))
                }
            }
        };
        let f1 = font("headerFont")?.ok_or("headerFont: missing")?;
        let f2 = font("rowsFont")?.ok_or("rowsFont: missing")?;
        let (s1, s2) = (num(op, "headerSize", 12.0)?, num(op, "rowsSize", 12.0)?);
        if f1 == f2 && s1 != s2 {
            return Err("the header's font and the rows' are one font: give them the same size, or two fonts".into());
        }
        self.pdf.fonts[f1].size = f(s1);
        self.pdf.fonts[f2].size = f(s2);
        let strings = |v: &Value, what: &str| -> Result<Vec<String>, String> {
            let bad = || format!("{what}: an array of strings");
            v.as_array().ok_or_else(bad)?.iter().map(|s| s.as_str().map(str::to_string).ok_or_else(bad)).collect()
        };
        let header = strings(op.get("header").unwrap_or(&Value::Null), "header")?;
        let rows = match op.get("rows") {
            Some(Value::Array(rows)) => rows.iter().map(|r| strings(r, "rows")).collect::<Result<Vec<_>, _>>()?,
            _ => return Err("rows: an array of rows, each an array of strings".into()),
        };
        let numbers = |key: &str| -> Result<Option<Vec<f64>>, String> {
            match op.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|n| n.as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{key}: numbers")))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some),
                Some(_) => Err(format!("{key}: an array of numbers")),
            }
        };
        let (width, height) = (num(op, "pageWidth", 612.0)?, num(op, "pageHeight", 792.0)?);
        let mut table = BigTable::new(f1, f2, (width, height));
        table.set_table_rows(header, rows);
        if flag(op, "fieldsFit")? {
            table.set_fields_fit();
        }
        if let Some(widths) = numbers("columnWidths")? {
            table.set_column_widths(&widths);
        }
        if let Some(percents) = numbers("columnWidthsInPercent")? {
            table.set_column_widths_in_percent(&percents);
        }
        if op.get("padding").is_some() {
            table.set_padding(num(op, "padding", 2.0)?);
        }
        if op.get("verticalPadding").is_some() {
            table.set_vertical_padding(num(op, "verticalPadding", 0.0)?);
        }
        let some_color = |key: &str| -> Result<Option<i64>, String> {
            match color(op, key, TRANSPARENT)? {
                TRANSPARENT => Ok(None),
                c => Ok(Some(c)),
            }
        };
        if let Some(c) = some_color("headerColor")? {
            table.set_header_color(c);
        }
        // Given as null or transparent, no lines; not given, the table's own
        if op.get("borderColor").is_some() {
            table.set_border_color(color(op, "borderColor", TRANSPARENT)?);
        }
        if let Some(v) = op.get("wrapText").filter(|v| !v.is_null()) {
            table.set_wrap_text(v.as_bool().ok_or("wrapText: true or false")?);
        }
        // Given as null or transparent, no shading; not given, the table's own
        if op.get("shadingColor").is_some() {
            table.set_shading_color(color(op, "shadingColor", TRANSPARENT)?);
        }
        if op.get("borderWidth").is_some() {
            table.set_border_width(num(op, "borderWidth", 0.0)?);
        }
        if let Some(v) = op.get("verticalLines").filter(|v| !v.is_null()) {
            table.set_vertical_lines(v.as_bool().ok_or("verticalLines: true or false")?);
        }
        if let Some(v) = op.get("topLine").filter(|v| !v.is_null()) {
            table.set_top_line(v.as_bool().ok_or("topLine: true or false")?);
        }
        if let Some(Value::Object(columns)) = op.get("alignments") {
            for (column, a) in columns {
                let column: usize = column.parse().map_err(|_| "alignments: by the number of the column")?;
                let a = match a.as_str() {
                    Some("left") => Alignment::Left,
                    Some("center") => Alignment::Center,
                    Some("right") => Alignment::Right,
                    _ => return Err("alignments: left, center or right".into()),
                };
                table.set_text_alignment(column, a);
            }
        }
        let (fb1, fb2) = (font("headerFallbackFont")?, font("rowsFallbackFont")?);
        if fb1.is_some() || fb2.is_some() {
            table.set_fallback_fonts(fb1, fb2);
        }
        table.set_location(num(op, "x", 0.0)?, num(op, "y", 0.0)?);
        if op.get("bottomMargin").is_some() {
            table.set_bottom_margin(num(op, "bottomMargin", 20.0)?);
        }
        if op.get("firstPage").is_some_and(|v| !v.is_null()) {
            let id = index(op, "firstPage")?;
            if id >= self.pdf.pages.len() {
                return Err("firstPage: not a page of this PDF".into());
            }
            table.set_first_page(id, num(op, "firstPageY", 0.0)?);
        }
        // The footer of each page, "{page}" and "{pages}" its number and
        // their count; none given, none drawn
        match op.get("footer").filter(|v| !v.is_null()) {
            None => {
                table.set_footer("", None);
            }
            Some(footer) => {
                let text = footer.get("text").and_then(Value::as_str).ok_or("footer.text: a string")?;
                let font = match footer.get("font") {
                    None | Some(Value::Null) => f1,
                    Some(v) => v
                        .as_u64()
                        .map(|n| n as usize)
                        .filter(|&n| n < count)
                        .ok_or("footer.font: not a font of this PDF")?,
                };
                table.set_footer(text, Some(font)).set_footer_font_size(num(footer, "size", s1)?);
                if footer.get("offset").is_some_and(|v| !v.is_null()) {
                    table.set_footer_offset(num(footer, "offset", 0.0)?);
                }
            }
        }
        table.complete(&mut self.pdf)?;
        let end = table.end_y(&self.pdf.fonts);
        Ok(json!({"pages": table.get_pages(), "endY": end}))
    }

    /// The PDF, in its pieces
    pub fn complete(self) -> Result<Pieces, String> {
        match self.edits {
            Some(edits) => edits.complete(self.pdf),
            None => self.pdf.complete(),
        }
    }
}
