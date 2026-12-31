//! The pictures in an SVG file: a PNG, a JPEG, a BMP, a WebP or an SVG in a data URL.
//! The files and the addresses an SVG names are never opened.

use crate::image::{ImageData, read_image};
use crate::strings::trim_space;
use crate::svg_filter_draw::Bounds;
use crate::svg_image::{
    Attributes, Builder, IDENTITY, Matrix, R, Reader, State, clip_operations, decode_svg, determinant, fit,
    is_none_aspect, multiply, new_path, new_state, parse_svg_numbers, svg_href_value, svg_without_text, transform_all,
};
use crate::xml_parser::{NodeId, parse_xml_skipping_doctype};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The most pixels of the PNG, BMP and WebP pictures of an SVG file, each counted
/// once: a few kilobytes of a PNG can hold millions of one color. A JPEG is not
/// decoded. A tenth of them in WebAssembly, as of the operations.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_SVG_PIXELS: i64 = 50000000;
#[cfg(target_arch = "wasm32")]
pub(crate) const MAX_SVG_PIXELS: i64 = 5000000;

/// The picture of an image element, and the matrix from the unit square, its
/// corner the upper left one, to where it is in the image
#[derive(Clone)]
pub struct Picture {
    pub(crate) data: Rc<PictureData>,
    pub(crate) matrix: Matrix,
}

/// A picture read, and a number of its own, by which a PDF knows that it has it
pub struct PictureData {
    pub(crate) id: u64,
    pub(crate) image: Rc<ImageData>,
    pub(crate) colors: Colors,
    /// It is smooth when it is drawn larger than its pixels
    pub(crate) interpolated: bool,
}

/// The colors a picture is drawn in: its own, or, of a filter that changes them,
/// others, for the same samples, which are not copied
pub(crate) enum Colors {
    Own,
    /// Of a picture of a palette or in gray: the color of each of its values
    Palette(Vec<u8>),
    /// Of a JPEG: the samples, compressed, of the function that gives it others,
    /// 17 of each of its three
    Function(Vec<u8>),
}

/// The picture of the bytes, or None for one that is not drawn: what is not a
/// PNG, a JPEG, a BMP or a WebP that can be read, and a JPEG in CMYK, which this engine
/// refuses. It is smooth when it is larger than its pixels, or they are squares.
pub(crate) fn picture_of(buf: &[u8], smooth: bool) -> Option<Rc<PictureData>> {
    let image = read_image(buf).ok().filter(|image| image.color_space != "DeviceCMYK")?;
    Some(PictureData::made(Rc::new(image), Colors::Own, smooth))
}

#[cfg(test)]
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "a picture of {} by {}", self.data.image.pixel_width, self.data.image.pixel_height)
    }
}

impl PictureData {
    pub(crate) fn new(image: ImageData) -> Rc<PictureData> {
        PictureData::made(Rc::new(image), Colors::Own, false)
    }

    fn made(image: Rc<ImageData>, colors: Colors, interpolated: bool) -> Rc<PictureData> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Rc::new(PictureData { id: NEXT.fetch_add(1, Ordering::Relaxed), image, colors, interpolated })
    }

    /// The picture in the colors
    pub(crate) fn in_colors(&self, colors: Colors) -> Rc<PictureData> {
        PictureData::made(self.image.clone(), colors, self.interpolated)
    }

    /// The picture with the pixels of the image
    pub(crate) fn in_pixels(&self, image: ImageData) -> Rc<PictureData> {
        PictureData::made(Rc::new(image), Colors::Own, self.interpolated)
    }
}

/// The pixels a PNG, a BMP or a WebP says it has, one more than the most when
/// they are more, 0 for a JPEG, or None for another file
pub(crate) fn pixels_of(buf: &[u8]) -> Option<i64> {
    let bytes = |at: usize| -> Option<[u8; 4]> { buf.get(at..at + 4)?.try_into().ok() };
    let pixels = |width: i64, height: i64| {
        if width > MAX_SVG_PIXELS || height > MAX_SVG_PIXELS {
            return MAX_SVG_PIXELS + 1;
        }
        (width * height).min(MAX_SVG_PIXELS + 1)
    };
    if buf.len() < 26 {
        return None;
    }
    if buf.starts_with(b"\x89PNG") {
        return Some(pixels(u32::from_be_bytes(bytes(16)?).into(), u32::from_be_bytes(bytes(20)?).into()));
    }
    if buf.starts_with(b"BM") {
        // The older header of 12 bytes has its size elsewhere, and is not read
        if u32::from_le_bytes(bytes(14)?) == 12 {
            return None;
        }
        let size = |at| Some(i64::from(i32::from_le_bytes(bytes(at)?)).abs()); // Below 0 from the top down
        return Some(pixels(size(18)?, size(22)?));
    }
    if crate::webp::is_webp(buf) {
        return crate::webp::size_of(buf).ok().map(|(w, h)| pixels(w as i64, h as i64));
    }
    buf.starts_with(&[0xFF, 0xD8]).then_some(0)
}

/// The bytes of a data URL in base64, or None for another URL. White space in
/// it is passed over, and so is what is missing at its end.
pub(crate) fn data_of(href: &str) -> Option<Vec<u8>> {
    let url = href.as_bytes();
    if !url.get(..5)?.eq_ignore_ascii_case(b"data:") {
        return None;
    }
    let comma = href.find(',')?;
    if !trim_space(href[..comma].rsplit(';').next()?).eq_ignore_ascii_case("base64") {
        return None;
    }
    let mut buf = Vec::with_capacity((url.len() - comma) / 4 * 3 + 3);
    let (mut bits, mut count) = (0u32, 0);
    let mut i = comma + 1;
    while i < url.len() {
        let mut ch = url[i];
        if ch == b'%' && i + 2 < url.len() {
            ch = hex_digit(url[i + 1])? << 4 | hex_digit(url[i + 2])?; // %2B is a +
            i += 2;
        }
        i += 1;
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b' ' | b'\t' | b'\n' | b'\r' | b'\x0c' => continue,
            b'=' => break,
            _ => return None,
        };
        bits = (bits << 6 | u32::from(value)) & 0xFFFF;
        count += 6;
        if count >= 8 {
            count -= 8;
            buf.push((bits >> count) as u8);
        }
    }
    Some(buf)
}

fn hex_digit(ch: u8) -> Option<u8> {
    (ch as char).to_digit(16).map(|digit| digit as u8)
}

/// Whether the href is an SVG file in a data URL
pub(crate) fn is_svg_url(href: &str) -> bool {
    const KIND: &[u8] = b"data:image/svg+xml";
    href.len() > KIND.len() && href.as_bytes()[..KIND.len()].eq_ignore_ascii_case(KIND)
}

/// The text with its %XX read
fn unescaped(text: &str) -> Vec<u8> {
    let text = text.as_bytes();
    let mut buf = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'%'
            && i + 2 < text.len()
            && let (Some(high), Some(low)) = (hex_digit(text[i + 1]), hex_digit(text[i + 2]))
        {
            buf.push(high << 4 | low);
            i += 3;
            continue;
        }
        buf.push(text[i]);
        i += 1;
    }
    buf
}

/// An SVG file in an image element
pub(crate) struct SvgFile {
    /// Or None for one that cannot be read
    pub(crate) reader: Option<Rc<RefCell<Reader>>>,
    /// Its size, or that of its viewBox
    pub(crate) natural: [f64; 2],
    /// It has a size of its own
    sized: bool,
}

impl SvgFile {
    fn new(reader: Option<Rc<RefCell<Reader>>>) -> SvgFile {
        let mut file = SvgFile { reader, natural: [0.0; 2], sized: false };
        let Some(reader) = &file.reader else { return file };
        let doc = reader.borrow().doc.clone();
        let mut given = Attributes::of(&doc.nodes[doc.root]);
        let Ok(state) = reader.borrow_mut().element_state(&new_state(), doc.root, &mut given) else {
            return file; // Drawing it says so
        };
        let (width, height) = (given.get("width"), given.get("height"));
        file.sized = !given_length(width).is_empty() || !given_length(height).is_empty();
        let mut natural = [width, height].map(|value| state.viewport_length(value.unwrap_or(""), 0.0, 0.0));
        if let Some([_, _, w, h]) = parse_svg_numbers(given.or_empty("viewBox")).as_deref()
            && *w > 0.0
            && *h > 0.0
        {
            match (natural[0] > 0.0, natural[1] > 0.0) {
                (false, false) => natural = [*w, *h],
                (false, true) => natural[0] = natural[1] * w / h,
                (true, false) => natural[1] = natural[0] * h / w,
                (true, true) => {}
            }
        }
        file.natural = natural;
        file
    }
}

impl Reader {
    /// The picture of the href of an image element, read once however many
    /// elements have it, or None for one that is not drawn: a file or an address
    /// outside the SVG, which PDFjet does not open, or data that is not a PNG,
    /// JPEG, BMP or WebP file it can read
    pub(crate) fn read_picture(&mut self, href: &str, smooth: bool) -> R<Option<Rc<PictureData>>> {
        let key = (href.to_string(), smooth);
        if let Some(picture) = self.pictures.get(&key) {
            return Ok(picture.clone());
        }
        let mut picture = None;
        if let Some(buf) = data_of(href)
            && let Some(pixels) = pixels_of(&buf)
        {
            self.pixels += pixels;
            if self.pixels > MAX_SVG_PIXELS {
                return Err(format!("The pictures of the SVG have more than {MAX_SVG_PIXELS} pixels."));
            }
            picture = picture_of(&buf, smooth);
        }
        self.pictures.insert(key, picture.clone());
        Ok(picture)
    }

    /// Adds the picture of an image element: in its x, y, width and height, one
    /// of which is in proportion to the other when it is not given, or its
    /// pixels when neither is, as its preserveAspectRatio fits it there. A JPEG
    /// is turned as its Exif orientation says.
    pub(crate) fn add_picture(&mut self, state: &State, attributes: &Attributes, node: NodeId) -> R<()> {
        let m = state.matrix;
        if state.hidden || state.invisible || determinant(&m) == 0.0 {
            return Ok(());
        }
        let doc = self.doc.clone();
        let href = svg_href_value(&doc.nodes[node].attributes);
        if is_svg_url(href) {
            let file = self.file_of(node, href); // By the element: an href can be megabytes
            return self.add_embedded(state, attributes, &file);
        }
        let data = match self.picture_of_node.get(&node) {
            Some(data) => data.clone(),
            None => {
                let data = self.read_picture(href, !state.pixelated)?;
                self.picture_of_node.insert(node, data.clone());
                data
            }
        };
        let Some(data) = data else { return Ok(()) };
        let (mut across, mut down) = (f64::from(data.image.pixel_width), f64::from(data.image.pixel_height));
        if data.image.orientation >= 5 {
            (across, down) = (down, across);
        }
        let x = state.viewport_length(attributes.or_empty("x"), state.viewport[0], 0.0);
        let y = state.viewport_length(attributes.or_empty("y"), state.viewport[1], 0.0);
        let Some([w, h]) = picture_size(state, attributes, &mut [across, down]) else { return Ok(()) };
        let (sx, sy, tx, ty) = fit(&[0.0, 0.0, across, down], w, h, attributes.or_empty("preserveAspectRatio"));
        across *= sx;
        down *= sy;
        let mut drawn = state.clone();
        // Sliced, by more than rounding, and cut off whatever its overflow, as in
        // a browser
        if across > w * 1.000001 || down > h * 1.000001 {
            self.clip_to_viewport(&mut drawn, x, y, w, h)?;
        }
        let mut b = Builder::default();
        b.move_to(x + tx, y + ty);
        b.line_to(x + tx + across, y + ty);
        b.line_to(x + tx + across, y + ty + down);
        b.line_to(x + tx, y + ty + down);
        b.close_path();
        self.count_operations(b.operations.len() as i64 + clip_operations(&drawn.clips))?;
        transform_all(&m, &mut b.operations);
        let mut path = new_path(b.operations); // Its bounding box
        path.fill_alpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = drawn.choices;
        let matrix = multiply(&m, &[across, 0.0, 0.0, down, x + tx, y + ty]);
        path.picture = Some(Picture { data, matrix });
        self.out.paths.push(path);
        Ok(())
    }

    /// The reader of the SVG file in the href, read once, or None for one that
    /// cannot be
    fn embedded_of(&mut self, href: &str) -> Option<Rc<RefCell<Reader>>> {
        if let Some(reader) = self.embedded.get(href) {
            return reader.clone();
        }
        let buf = data_of(href).or_else(|| Some(unescaped(&href[href.find(',')? + 1..])));
        let read = |buf: Vec<u8>| {
            let mut text = decode_svg(&buf).ok()?;
            if !self.with_text {
                text = svg_without_text(&text);
            }
            let doc = parse_xml_skipping_doctype(&text).ok()?;
            if doc.nodes[doc.root].local_name() != "svg" {
                return None;
            }
            let mut reader = Reader::of(Rc::new(doc), self.with_text).ok()?;
            reader.root = false;
            Some(Rc::new(RefCell::new(reader)))
        };
        let reader = buf.and_then(read);
        self.embedded.insert(href.to_string(), reader.clone());
        reader
    }

    /// The SVG file of an element, by its href, read once
    pub(crate) fn file_of(&mut self, node: NodeId, href: &str) -> Rc<SvgFile> {
        if let Some(file) = self.files.get(&node) {
            return file.clone();
        }
        let file = Rc::new(SvgFile::new(self.embedded_of(href)));
        self.files.insert(node, file.clone());
        file
    }

    /// Draws the SVG file of an image element, as large as it is, or its
    /// viewBox, fitted as a picture is. It inherits nothing, as a file of its
    /// own.
    pub(crate) fn add_embedded(&mut self, state: &State, attributes: &Attributes, file: &SvgFile) -> R<()> {
        let Some(inner) = &file.reader else { return Ok(()) };
        let mut inner = inner.borrow_mut();
        self.count_reused()?;
        let mut natural = file.natural;
        let x = state.viewport_length(attributes.or_empty("x"), state.viewport[0], 0.0);
        let y = state.viewport_length(attributes.or_empty("y"), state.viewport[1], 0.0);
        let Some([w, h]) = picture_size(state, attributes, &mut natural) else { return Ok(()) };
        let aspect = attributes.or_empty("preserveAspectRatio");
        if !file.sized && !is_none_aspect(aspect) {
            natural = [w, h]; // It fits its viewBox to that itself
        }
        let (sx, sy, tx, ty) = fit(&[0.0, 0.0, natural[0], natural[1]], w, h, aspect);
        let mut drawn = state.clone();
        self.clip_to_viewport(&mut drawn, x, y, w, h)?;
        self.add_unpainted(Bounds([x, y, x + w, y + h]).operations(&IDENTITY), &state.matrix)?;
        let mut first = (*inner.stack[0]).clone();
        first.matrix = multiply(&state.matrix, &[sx, 0.0, 0.0, sy, x + tx, y + ty]);
        first.viewport = natural;
        (first.clips, first.choices) = (drawn.clips, drawn.choices);
        let before = self.out.paths.len();
        // What it draws counts for the limits of the file it is in
        inner.stack = vec![Rc::new(first)];
        inner.tspans = self.stack.len() + self.tspans;
        inner.reusing.insert(EMBEDDED);
        inner.blended = false;
        inner.embedded_root = true;
        self.lend(&mut inner);
        let root = inner.doc.root;
        let read = inner.draw(root, false);
        inner.tspans = 0;
        self.lend(&mut inner);
        read?;
        if inner.blended {
            self.out.isolate(before);
        }
        for path in &mut self.out.paths[before..] {
            path.outside = true; // The bounding box of the element is that of its width and height
        }
        Ok(())
    }

    /// Lends the other reader the image and what is counted of it, or takes them
    /// back
    fn lend(&mut self, other: &mut Reader) {
        std::mem::swap(&mut self.out, &mut other.out);
        std::mem::swap(&mut self.counted, &mut other.counted);
        std::mem::swap(&mut self.attribute_text, &mut other.attribute_text);
        std::mem::swap(&mut self.reused, &mut other.reused);
        std::mem::swap(&mut self.pixels, &mut other.pixels);
    }
}

/// In place of an element drawn again, in the reader of a file in an image
/// element: all it draws counts
const EMBEDDED: NodeId = NodeId::MAX;

/// The width and the height of an image element: as given, one of them in
/// proportion to the other when it is not, or those of the picture, or None for
/// none. A picture of no size has that of the element.
fn picture_size(state: &State, attributes: &Attributes, natural: &mut [f64; 2]) -> Option<[f64; 2]> {
    let (width, height) = (given_length(attributes.get("width")), given_length(attributes.get("height")));
    let mut w = state.viewport_length(width, state.viewport[0], -1.0);
    let mut h = state.viewport_length(height, state.viewport[1], -1.0);
    if !(natural[0] > 0.0 && natural[1] > 0.0) {
        *natural = if w > 0.0 && h > 0.0 { [w, h] } else { [300.0, 150.0] };
    }
    if width.is_empty() {
        w = if height.is_empty() { natural[0] } else { h * natural[0] / natural[1] };
    }
    if height.is_empty() {
        h = w * natural[1] / natural[0];
    }
    (w > 0.0 && h > 0.0).then_some([w, h])
}

/// The length, or "" for auto, as for none
pub(crate) fn given_length(value: Option<&str>) -> &str {
    match trim_space(value.unwrap_or("")) {
        "auto" => "",
        length => length,
    }
}
