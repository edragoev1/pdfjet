//! The pictures in an SVG file: a PNG, a JPEG or a BMP in a data URL in base64.
//! The files and the addresses an SVG names are never opened.

use crate::image::{ImageData, read_image};
use crate::strings::trim_space;
use crate::svg_image::Matrix;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The most pixels of the PNG and BMP pictures of an SVG file, each counted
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
/// PNG, a JPEG or a BMP that can be read, and a JPEG in CMYK, which this engine
/// refuses
pub(crate) fn picture_of(buf: &[u8]) -> Option<Rc<PictureData>> {
    let image = read_image(buf).ok().filter(|image| image.color_space != "DeviceCMYK")?;
    Some(PictureData::new(image))
}

#[cfg(test)]
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "a picture of {} by {}", self.data.image.pixel_width, self.data.image.pixel_height)
    }
}

impl PictureData {
    pub(crate) fn new(image: ImageData) -> Rc<PictureData> {
        PictureData::made(Rc::new(image), Colors::Own)
    }

    fn made(image: Rc<ImageData>, colors: Colors) -> Rc<PictureData> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Rc::new(PictureData { id: NEXT.fetch_add(1, Ordering::Relaxed), image, colors })
    }

    /// The picture in the colors
    pub(crate) fn in_colors(&self, colors: Colors) -> Rc<PictureData> {
        PictureData::made(self.image.clone(), colors)
    }
}

/// The pixels a PNG or a BMP says it has, one more than the most when they are
/// more, 0 for a JPEG, or None for another file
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

/// The length, or "" for auto, as for none
pub(crate) fn given_length(value: Option<&str>) -> &str {
    match trim_space(value.unwrap_or("")) {
        "auto" => "",
        length => length,
    }
}
