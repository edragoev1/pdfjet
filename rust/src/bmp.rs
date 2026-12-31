//! A BMP read as an image: the port of BMPImage of PDFjet for Go, Java and
//! C#, which Jonas Krogsböll wrote and contributed. Of 1, 4, 8, 16, 24 or 32
//! bits a pixel, its rows from the bottom or from the top, with the masks and
//! the alpha of its larger headers; not compressed (RLE), nor of OS/2's
//! header of 12 bytes. Its rows are compressed one at a time, as a PNG's are.

use crate::font::f;
use crate::image::{Deflater, ImageData, MAX_DECODED_LENGTH, POINTS_PER_METER, image_level, is_writable};

const BI_RGB: i32 = 0;
const BI_BITFIELDS: i32 = 3;

/// Whether the bytes start as a BMP file's
pub fn is_bmp(data: &[u8]) -> bool {
    data.starts_with(b"BM")
}

/// The width and height the header of a BMP gives, in pixels, before
/// anything else of it is read; None when it has none that can be
pub fn size_of(data: &[u8]) -> Option<(u32, u32)> {
    if !is_bmp(data) || i32_at(data, 14)? < 40 {
        return None;
    }
    let (w, h) = (i32_at(data, 18)?, i32_at(data, 22)?);
    (w > 0 && h != 0).then_some((w as u32, h.unsigned_abs()))
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let bytes = self.at.checked_add(n).and_then(|end| self.data.get(self.at..end));
        self.at = self.at.saturating_add(n);
        bytes.ok_or_else(|| format!("Unexpected end of stream: expected {n} bytes"))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

pub(crate) fn read_bmp(data: &[u8]) -> Result<ImageData, String> {
    let mut bytes = Bytes { data, at: 0 };
    if bytes.take(2)? != b"BM" {
        return Err("BMP data could not be parsed!".into());
    }
    bytes.take(8)?;
    let offset = bytes.i32()?; // Where the pixels start
    let header_size = bytes.i32()?;
    // The older OS/2 header is 12 bytes, its width and height 2 bytes each;
    // the others start with the 40 bytes of the BITMAPINFOHEADER
    if header_size < 40 {
        return Err(format!("Unsupported BMP header of {header_size} bytes."));
    }
    let (w, h) = (bytes.i32()?, bytes.i32()?);
    let top_down = h < 0; // A negative height is that of a top-down bitmap
    bytes.take(2)?;
    let depth = bytes.take(2)?;
    let depth = u16::from_le_bytes([depth[0], depth[1]]) as usize;
    let compression = bytes.i32()?;
    // The size and the bit depth come from the file, so they are checked
    // before any buffer is made for the image
    if w <= 0 || h == 0 || h == i32::MIN {
        return Err("Invalid BMP image size.".into());
    }
    if ![1, 4, 8, 16, 24, 32].contains(&depth) {
        return Err("Can only parse 1 bit, 4bit, 8bit, 16bit, 24bit and 32bit images".into());
    }
    if compression != BI_RGB && !(compression == BI_BITFIELDS && (depth == 16 || depth == 32)) {
        return Err("Compressed BMP images are not supported.".into());
    }
    let (w, h) = (w as usize, h.unsigned_abs() as usize);
    let bits = depth as u64 * w as u64;
    let row_size = 4 * bits.div_ceil(32); // Of whole 4 bytes
    let limit = MAX_DECODED_LENGTH as u64;
    let fits = |row: u64| row.checked_mul(h as u64).is_some_and(|n| n <= limit);
    if !fits(3 * w as u64) || !fits(row_size) {
        return Err(format!("The BMP image is larger than {MAX_DECODED_LENGTH} bytes."));
    }
    let row_size = row_size as usize;
    bytes.take(4)?; // The size of the pixels
    let (per_meter_x, per_meter_y) = (bytes.i32()?, bytes.i32()?);
    let colors_used = bytes.i32()?;
    bytes.take(4)?;

    // The masks follow the first 40 bytes of the header, in the larger
    // headers or after it; without them, 5 bits a color of 16, 8 of 32
    let mut alpha_mask = 0;
    let masks = if compression == BI_BITFIELDS {
        let masks = [bytes.i32()? as u32, bytes.i32()? as u32, bytes.i32()? as u32];
        // The alpha's follows in a header of 56 bytes or more
        if header_size >= 56 {
            alpha_mask = bytes.i32()? as u32;
        }
        masks
    } else if depth == 16 {
        [0x7C00, 0x03E0, 0x001F]
    } else {
        [0x00FF_0000, 0x0000_FF00, 0x0000_00FF]
    };
    bytes.at = bytes.at.max(14 + header_size as usize); // The rest of a larger header

    // An index past the palette is drawn black, as browsers draw it
    let mut palette = [[0u8; 3]; 256];
    if depth <= 8 {
        let colors = if colors_used == 0 { 1 << depth } else { colors_used };
        if !(0..=256).contains(&colors) {
            return Err(format!("Invalid BMP palette size {colors}."));
        }
        for color in &mut palette[..colors as usize] {
            let b = bytes.take(4)?;
            *color = [b[2], b[1], b[0]];
        }
    }
    bytes.at = bytes.at.max(offset.max(0) as usize);

    // The rows as they are in the file; some files end without the padding
    // of the last one, which holds no pixels
    let start = bytes.at;
    bytes.take(row_size * (h - 1))?;
    let last_row = bits.div_ceil(8) as usize;
    bytes.take(last_row)?;

    let level = image_level(w, h);
    let mut samples = Deflater::new(level);
    let mut alpha = (alpha_mask != 0).then(|| Deflater::new(level));
    let mut rgb = vec![0u8; 3 * w];
    let mut alphas = vec![0u8; if alpha.is_some() { w } else { 0 }];
    for y in 0..h {
        let at = start + row_size * if top_down { y } else { h - 1 - y };
        let row = &data[at..at + last_row];
        for (x, out) in rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            *out = match depth {
                1 => palette[(row[x / 8] >> (7 - x % 8) & 1) as usize],
                4 => palette[(row[x / 2] >> (4 - x % 2 * 4) & 15) as usize],
                8 => palette[row[x] as usize],
                24 => [row[3 * x + 2], row[3 * x + 1], row[3 * x]],
                _ => masks.map(|mask| color_of(pixel_at(row, x, depth), mask)),
            };
        }
        samples.push(&rgb);
        if let Some(alpha) = &mut alpha {
            for (x, a) in alphas.iter_mut().enumerate() {
                *a = color_of(pixel_at(row, x, depth), alpha_mask);
            }
            alpha.push(&alphas);
        }
    }

    // The size the header asks to be drawn at, which most writers leave at 0
    let (mut physical_width, mut physical_height) = (0.0, 0.0);
    if per_meter_x > 0 && per_meter_y > 0 {
        let width = f(w as f64 * POINTS_PER_METER / per_meter_x as f64);
        let height = f(h as f64 * POINTS_PER_METER / per_meter_y as f64);
        if is_writable(width) && is_writable(height) {
            (physical_width, physical_height) = (width, height);
        }
    }
    Ok(ImageData {
        kind: "bmp",
        pixel_width: w as u32,
        pixel_height: h as u32,
        physical_width,
        physical_height,
        orientation: 0,
        stream: samples.finish(),
        // An alpha of 0 in every pixel is of a writer that does not know of
        // it: opaque, as browsers draw it; of 255 in every one, opaque too
        alpha: alpha.and_then(|a| a.finish_unless_all(&[0, 255])),
        color_space: "DeviceRGB",
        bits_per_component: 8,
        color_key_mask: None,
        decode_colors: 0,
        palette: None,
    })
}

/// The pixel of 16 or 32 bits, little endian
fn pixel_at(row: &[u8], x: usize, depth: usize) -> u32 {
    if depth == 16 {
        u16::from_le_bytes([row[2 * x], row[2 * x + 1]]) as u32
    } else {
        u32::from_le_bytes([row[4 * x], row[4 * x + 1], row[4 * x + 2], row[4 * x + 3]])
    }
}

/// The color of the pixel under the mask, from 0 to 255: 31 of 5 bits is 255
fn color_of(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    ((((pixel & mask) >> shift) as u64) * 255 / ((mask >> shift) as u64)) as u8
}
