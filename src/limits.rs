//! This repository's limits of a document, checked before the engine draws
//! it.

use crate::base64::base64_bytes;
use crate::color_names::color_hex;
use crate::draw::El;
use crate::otf::is_mark;
use crate::qrcode::{LEVEL_M, qr_modules};
use crate::strings::{quote, trim_space};
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_LAYOUT_BYTES: usize = 1 << 20;
pub const MAX_PNG_PIXELS: u64 = 500_000;
pub const MAX_SVG_COST: i64 = 15_000;
pub const MAX_SVG_BYTES: usize = 256 << 10;

fn images_of(document: &Value) -> Vec<(&String, &Value)> {
    document.get("images").and_then(Value::as_object).map(|m| m.iter().collect()).unwrap_or_default()
}

fn data_of(image: &Value) -> &str {
    image.get("data").and_then(Value::as_str).unwrap_or("")
}

/// checkLayoutBytes: the request without its images' data, 1 MB at most
pub fn check_layout_bytes(request_bytes: usize, document: &Value) -> Option<String> {
    let mut size = request_bytes as i64;
    for (_, image) in images_of(document) {
        size -= data_of(image).encode_utf16().count() as i64;
    }
    (size > MAX_LAYOUT_BYTES as i64)
        .then(|| "the document is more than 1 MB without its images: make it shorter, or draw it as several".into())
}

/// The kind of an image's bytes: png, jpg, svg, or none
pub fn image_kind(data: &[u8]) -> &'static str {
    if data.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return "png";
    }
    if data.starts_with(&[0xff, 0xd8, 0xff]) {
        return "jpg";
    }
    let mut i = if data.starts_with(&[0xef, 0xbb, 0xbf]) { 3 } else { 0 };
    while i < data.len() && matches!(data[i], 0x20 | 0x09 | 0x0d | 0x0a) {
        i += 1;
    }
    for start in [&b"<svg"[..], b"<?", b"<!--", b"<!DOCTYPE"] {
        if data[i..].starts_with(start) {
            return "svg";
        }
    }
    ""
}

fn png_size_of(data: &[u8]) -> Option<(u64, u64)> {
    let u32_at = |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as u64;
    let mut size = None;
    let mut headers = 0;
    let mut at = 8usize;
    while at + 8 <= data.len() {
        let length = u32_at(at);
        let kind = &data[at + 4..at + 8];
        if length as i64 > data.len() as i64 - at as i64 - 12 {
            if headers == 0 {
                return None;
            }
            break;
        }
        if at == 8 && kind != b"IHDR" {
            return None;
        }
        if kind == b"IHDR" {
            headers += 1;
            if headers > 1 || length != 13 {
                return None;
            }
            let (w, h) = (u32_at(at + 8), u32_at(at + 12));
            if w < 1 || h < 1 || w > 0x7fffffff || h > 0x7fffffff {
                return None;
            }
            size = Some((w, h));
        }
        if kind == b"IEND" {
            break;
        }
        at += 12 + length as usize;
    }
    if headers == 0 { None } else { size }
}

/// checkImageLimits: the PNGs' pixels and the SVGs' size and cost, in all
pub fn check_image_limits(document: &Value) -> Option<String> {
    let mut images = images_of(document);
    images.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut counted = HashSet::new();
    let (mut pixels, mut cost, mut size) = (0u64, 0i64, 0usize);
    for (name, image) in images {
        let data = data_of(image);
        if !counted.insert(data) {
            continue;
        }
        let bytes = base64_bytes(data);
        match image_kind(&bytes) {
            "png" => {
                let Some((w, h)) = png_size_of(&bytes) else { continue };
                pixels += w * h;
                if pixels > MAX_PNG_PIXELS {
                    return Some(format!(
                        "image {}: the PNGs of a document may have 500,000 pixels in all, as a logo or a drawing has; a photo is a JPEG",
                        quote(name)
                    ));
                }
            }
            "svg" => {
                size += bytes.len();
                if size > MAX_SVG_BYTES {
                    return Some(format!("image {}: the SVGs of a document may be 256 KB in all", quote(name)));
                }
                cost += crate::svg_cost::svg_cost(&bytes, MAX_SVG_COST - cost + 1);
                if cost > MAX_SVG_COST {
                    return Some(format!(
                        "image {}: the SVGs of a document may draw about 750 elements, or paths of 7,500 points, in all; a photo is a JPEG",
                        quote(name)
                    ));
                }
            }
            _ => {}
        }
    }
    None
}

const MAX_PAGES: usize = 1000;
const MAX_ELEMENTS: usize = 10000;
const MAX_IMAGES: usize = 100;
const MAX_URI: usize = 2000;
const MAX_PATH_POINTS: usize = 10000;
const MAX_TABLE_COLUMNS: usize = 20;
const MAX_TABLE_ROWS: usize = 1000;
const MAX_LABEL: usize = 500;
const MAX_TEXT: usize = 100_000;
const MAX_WORD: usize = 1000;
const MIN_FONT_SIZE: i64 = 6;
const MAX_QR_CODES: usize = 100;
const MAX_QR_TEXT: usize = 300;
const MAX_MARKS: usize = 30;
const MAX_FONT_SIZE: i64 = 72;
const HEADINGS: i64 = 6;

fn f32v(e: El, key: &str) -> f64 {
    e.num(key) as f32 as f64
}

fn runes(text: &str) -> usize {
    text.chars().count()
}

fn is_alignment(a: &str) -> bool {
    matches!(a, "" | "left" | "center" | "right")
}

fn is_word_break(c: char) -> bool {
    use unicode_script::{Script, UnicodeScript};
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
            | '\u{202f}' | '\u{205f}' | '\u{3000}'
    ) || matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul)
}

/// checkDocument: the document's limits, and its elements' fields
pub fn check_document(has_font: &dyn Fn(&str) -> bool, document: &Value) -> Option<String> {
    let d = El(document);
    let pages = d.arr("pages");
    if pages.len() > MAX_PAGES {
        return Some(format!("there are more than {MAX_PAGES} pages"));
    }
    let elements: usize = pages.iter().map(|p| El(p).arr("elements").len()).sum();
    if elements > MAX_ELEMENTS {
        return Some(format!("there are more than {MAX_ELEMENTS} elements"));
    }
    let images = document.get("images").and_then(Value::as_object);
    if images.map_or(0, |m| m.len()) > MAX_IMAGES {
        return Some(format!("there are more than {MAX_IMAGES} images"));
    }
    let qr = pages.iter().flat_map(|p| El(p).arr("elements")).filter(|e| El(e).str("type") == "qrcode").count();
    if qr > MAX_QR_CODES {
        return Some(format!("there are more than {MAX_QR_CODES} QR codes"));
    }
    for p in pages {
        for e in El(p).arr("elements") {
            let e = El(e);
            let ty = e.str("type");
            let mut fault = check_element(has_font, images, e);
            if fault.is_none() && (ty == "text" || ty == "textblock") {
                fault = check_font_size(f32v(e, "size"));
            }
            if fault.is_none() {
                fault = check_marks(e);
            }
            if fault.is_none() && ty == "qrcode" && runes(e.str("text")) > MAX_QR_TEXT {
                fault = Some(format!("the text of a QR code is longer than {MAX_QR_TEXT} characters"));
            }
            if let Some(f) = fault {
                return Some(format!("element {}: {f}", quote(e.str("id"))));
            }
        }
    }
    None
}

fn check_marks(e: El) -> Option<String> {
    let texts: Vec<&str> = match e.str("type") {
        "text" | "textblock" => vec![e.str("text")],
        "table" => {
            e.arr("columns")
                .iter()
                .map(|c| El(c).str("header"))
                .chain(e.arr("rows").iter().flat_map(|r| {
                    r.as_array().map_or(&[][..], |v| v.as_slice()).iter().map(|c| c.as_str().unwrap_or(""))
                }))
                .collect()
        }
        _ => vec![],
    };
    for text in texts {
        let mut marks = 0;
        for c in text.chars() {
            marks = if is_mark(c as u32) { marks + 1 } else { 0 };
            if marks > MAX_MARKS {
                return Some(format!("a letter has more than {MAX_MARKS} marks, as no language puts on one"));
            }
        }
    }
    None
}

fn chosen_font(has_font: &dyn Fn(&str) -> bool, name: &str) -> bool {
    let ok = name.split_once('-').is_some_and(|(a, b)| {
        !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_alphanumeric())
    });
    ok && has_font(name) && !name.starts_with("IBMPlexSansKR-") && !name.starts_with("IBMPlexSansTC-")
}

fn check_font_size(size: f64) -> Option<String> {
    if size.is_nan() || size < MIN_FONT_SIZE as f64 {
        return Some(format!("the font size is below {MIN_FONT_SIZE} points, too small to read in print"));
    }
    if size > MAX_FONT_SIZE as f64 {
        return Some(format!("the font size is above {MAX_FONT_SIZE} points, the largest a document has"));
    }
    None
}

fn check_text(what: &str, text: &str) -> Option<String> {
    if runes(text) > MAX_TEXT {
        return Some(format!("the {what} is longer than {MAX_TEXT} characters"));
    }
    let mut word = 0;
    for c in text.chars() {
        if is_word_break(c) {
            word = 0;
            continue;
        }
        word += 1;
        if word > MAX_WORD {
            return Some(format!("the {what} has a word longer than {MAX_WORD} characters"));
        }
    }
    None
}

fn check_table(has_font: &dyn Fn(&str) -> bool, e: El) -> Option<String> {
    let columns = e.arr("columns");
    if columns.is_empty() || columns.len() > MAX_TABLE_COLUMNS {
        return Some(format!("a table has 1 to {MAX_TABLE_COLUMNS} columns"));
    }
    for (i, c) in columns.iter().enumerate() {
        let c = El(c);
        if f32v(c, "width") <= 0.0 {
            return Some(format!("column {} of the table is not wider than 0", i + 1));
        }
        if runes(c.str("header")) > MAX_LABEL {
            return Some(format!("the header of column {} of the table is longer than {MAX_LABEL} characters", i + 1));
        }
        if !is_alignment(c.str("align")) {
            return Some(format!("there is no alignment {}", quote(c.str("align"))));
        }
    }
    let rows = e.arr("rows");
    if rows.len() > MAX_TABLE_ROWS {
        return Some(format!("the table has more than {MAX_TABLE_ROWS} rows"));
    }
    for (i, row) in rows.iter().enumerate() {
        let row = row.as_array().map_or(&[][..], |v| v.as_slice());
        if row.len() > columns.len() {
            return Some(format!("row {} of the table has more cells than there are columns", i + 1));
        }
        for cell in row {
            if let Some(f) = check_text(&format!("text of row {} of the table", i + 1), cell.as_str().unwrap_or("")) {
                return Some(f);
            }
        }
    }
    for name in [e.str("font"), e.str("headerFont")] {
        if !chosen_font(has_font, name) {
            return Some(format!("there is no font {}", quote(name)));
        }
    }
    if f32v(e, "headerSize") != 0.0
        && let Some(f) = check_font_size(f32v(e, "headerSize"))
    {
        return Some(f);
    }
    check_font_size(f32v(e, "size"))
}

fn check_element(
    has_font: &dyn Fn(&str) -> bool,
    images: Option<&serde_json::Map<String, Value>>,
    e: El,
) -> Option<String> {
    if e.str("id").is_empty() {
        return Some("the element has no id".into());
    }
    for c in [e.str("fill"), e.str("stroke"), e.str("background"), e.str("headerBackground")] {
        if color_hex(c).is_none() {
            return Some(format!("{} is not a color", quote(c)));
        }
    }
    let lang = e.str("lang");
    if !lang.is_empty() && !crate::strings::is_language_tag(lang) {
        return Some(format!("{} is not a language tag, such as \"en-US\"", quote(lang)));
    }
    let ty = e.str("type");
    let uri = e.str("uri");
    if !uri.is_empty() && ((ty != "text" && ty != "rect") || !uri.starts_with("https://") || uri.len() > MAX_URI) {
        return Some(format!("a link is of a text or a box, to an https address of {MAX_URI} characters or fewer"));
    }
    match ty {
        "text" | "textblock" => {
            if !chosen_font(has_font, e.str("font")) {
                return Some(format!("there is no font {}", quote(e.str("font"))));
            }
            if f32v(e, "size") <= 0.0 {
                return Some("the font size is not above 0".into());
            }
            if !is_alignment(e.str("align")) {
                return Some(format!("there is no alignment {}", quote(e.str("align"))));
            }
            if f32v(e, "lineSpacing") < 0.0 {
                return Some("the line spacing is below 0".into());
            }
            let level = e.num("level");
            if level < 0.0 || level > HEADINGS as f64 {
                return Some(format!("a heading is of level 1 to {HEADINGS}"));
            }
            None
        }
        "image" => {
            if !images.is_some_and(|m| m.contains_key(e.str("image"))) {
                return Some(format!("there is no image {}", quote(e.str("image"))));
            }
            if f32v(e, "width") < 0.0 {
                return Some("the width of the image is below 0".into());
            }
            None
        }
        "path" => {
            let n = e.arr("points").len();
            if n < 2 {
                return Some("a path needs two points or more".into());
            }
            if n > MAX_PATH_POINTS {
                return Some(format!("the path has more than {MAX_PATH_POINTS} points"));
            }
            None
        }
        "qrcode" => {
            if trim_space(e.str("text")).is_empty() {
                return Some("the QR code has no text".into());
            }
            if f32v(e, "moduleLength") < 0.0 {
                return Some("the module length is below 0".into());
            }
            qr_modules(e.str("text"), LEVEL_M).err().map(|_| "the text is too long for a QR code".into())
        }
        "table" => {
            if let Some(f) = check_table(has_font, e) {
                return Some(f);
            }
            if f32v(e, "width") <= 0.0 {
                return Some("the table is not wider than 0".into());
            }
            None
        }
        "line" | "rect" | "ellipse" => None,
        _ => Some(format!("there is no type of element {}", quote(ty))),
    }
}
