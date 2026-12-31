//! A WebP read as an image: lossy, lossless, with alpha or without. Of an
//! animation it is the first frame, where it is on the canvas. A color profile
//! and the metadata are passed over.
//!
//! The reader is written from RFC 9649, the WebP image format with its lossless
//! bitstream (webp_lossless.rs), and from the text of RFC 6386, the VP8 data
//! format of the lossy one (webp_lossy.rs). It computes in integers alone, so
//! the ports of PDFjet give the same pixels.

use crate::image::{Deflater, ImageData, image_level};
use crate::{webp_lossless, webp_lossy};

/// The most pixels of an image, 8192 by 6144. The file of one can be of a few
/// bytes, and its pixels are in memory whole, 4 or 5 bytes each, as each is made
/// from others: these take less than 256 MB.
const MAX_PIXELS: u64 = 3 << 24;

pub(crate) const END: &str = "Unexpected end of the WebP stream.";

/// Whether the bytes start as a WebP file's
pub fn is_webp(data: &[u8]) -> bool {
    data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP"
}

/// The 24 bit little endian number at the offset
pub(crate) fn u24(data: &[u8], at: usize) -> usize {
    data[at] as usize | (data[at + 1] as usize) << 8 | (data[at + 2] as usize) << 16
}

/// The 32 bit little endian number at the offset
fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// The value, or 0 when it is less and 255 when it is more
pub(crate) fn clamp(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// The four characters of a chunk, its bytes, and those after it
type Chunk<'a> = (&'a [u8], &'a [u8], &'a [u8]);

/// A chunk of the RIFF file, its four characters and its bytes, and the bytes
/// after it. One of an odd length has a byte of padding after it, which some
/// files leave out at their end.
fn next_chunk(data: &[u8]) -> Result<Chunk<'_>, String> {
    if data.len() < 8 {
        return Err(END.into());
    }
    let length = u32_at(data, 4) as usize;
    if length > data.len() - 8 {
        return Err(END.into());
    }
    let end = 8 + length;
    let next = (end + (length & 1)).min(data.len());
    Ok((&data[..4], &data[8..end], &data[next..]))
}

/// The width and height of the image, in pixels, from the first 30 bytes of
/// the file: that of the canvas of an extended file, or that of the lossy or
/// the lossless image; or why it is not read
pub fn size_of(data: &[u8]) -> Result<(usize, usize), String> {
    if !is_webp(data) || data.len() < 20 {
        return Err(END.into());
    }
    let first = &data[20..];
    let first = &first[..first.len().min(u32_at(data, 16) as usize)];
    let (width, height) = match &data[12..16] {
        b"VP8X" if first.len() < 10 => return Err(END.into()),
        b"VP8X" => (u24(first, 4) + 1, u24(first, 7) + 1),
        b"VP8L" => webp_lossless::size_of(first)?,
        b"VP8 " => webp_lossy::size_of(first)?,
        _ => return Err("The WebP file does not start with its image.".into()),
    };
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err(format!("The WebP image is larger than {MAX_PIXELS} pixels."));
    }
    Ok((width, height))
}

/// The pixels of an image or a frame
enum Pixels {
    /// The alpha, red, green and blue of each
    Lossless(Vec<u32>),
    /// The planes, and the alpha of an ALPH chunk
    Lossy(Box<webp_lossy::Planes>, Option<Vec<u8>>),
}

struct Frame {
    width: usize,
    pixels: Pixels,
}

impl Frame {
    /// Whether some of the pixels can be other than opaque
    fn has_alpha(&self) -> bool {
        matches!(self.pixels, Pixels::Lossless(_) | Pixels::Lossy(_, Some(_)))
    }

    /// Writes the colors and the alpha of a row
    fn row(&self, y: usize, rgb: &mut [u8], alpha: &mut [u8]) {
        let from = y * self.width;
        match &self.pixels {
            Pixels::Lossless(pixels) => {
                let row = &pixels[from..from + self.width];
                for ((pixel, rgb), alpha) in row.iter().zip(rgb.as_chunks_mut::<3>().0).zip(alpha) {
                    let [a, r, g, b] = pixel.to_be_bytes();
                    *rgb = [r, g, b];
                    *alpha = a;
                }
            }
            Pixels::Lossy(planes, own) => {
                planes.colors(y, rgb);
                match own {
                    Some(own) => alpha.copy_from_slice(&own[from..from + self.width]),
                    None => alpha.fill(255),
                }
            }
        }
    }
}

pub(crate) fn read_webp(data: &[u8]) -> Result<ImageData, String> {
    let (w, h) = size_of(data)?;
    // The length of the RIFF header ends the file, and what is after it is not
    // of the image. A length past the end is that of a file cut short, whose
    // chunks tell whether the image is whole.
    let end = (u32_at(data, 4) as u64 + 8).clamp(12, data.len() as u64) as usize;
    let data = &data[12..end];
    let (kind, chunk, mut rest) = next_chunk(data)?;
    // The first frame of an animation, where it is on the canvas, which is
    // transparent around it
    let (mut left, mut top, mut frame_height) = (0, 0, h);
    let frame = if kind != b"VP8X" {
        read_frame(data, w, h)?
    } else if chunk[0] & 0x02 == 0 {
        read_frame(rest, w, h)?
    } else {
        loop {
            if rest.is_empty() {
                return Err("The WebP animation has no frame.".into());
            }
            let (kind, chunk, next) = next_chunk(rest)?;
            rest = next;
            if kind != b"ANMF" {
                continue;
            }
            if chunk.len() < 16 {
                return Err(END.into());
            }
            (left, top) = (2 * u24(chunk, 0), 2 * u24(chunk, 3));
            let width = u24(chunk, 6) + 1;
            frame_height = u24(chunk, 9) + 1;
            if left + width > w || top + frame_height > h {
                return Err("The frame of the WebP animation is not in its canvas.".into());
            }
            break read_frame(&chunk[16..], width, frame_height)?;
        }
    };

    let level = image_level(w, h);
    let mut samples = Deflater::new(level);
    let whole = frame.width == w && frame_height == h;
    let mut alpha = (frame.has_alpha() || !whole).then(|| Deflater::new(level));
    let (mut colors, mut alphas) = (vec![0u8; 3 * w], vec![0u8; w]);
    let right = left + frame.width;
    for y in 0..h {
        if (top..top + frame_height).contains(&y) {
            frame.row(y - top, &mut colors[3 * left..3 * right], &mut alphas[left..right]);
        } else if !whole {
            colors.fill(0);
            alphas.fill(0);
        }
        samples.push(&colors);
        if let Some(alpha) = &mut alpha {
            alpha.push(&alphas);
        }
    }
    Ok(ImageData {
        kind: "webp",
        pixel_width: w as u32,
        pixel_height: h as u32,
        physical_width: 0.0,
        physical_height: 0.0,
        orientation: 0,
        stream: samples.finish(),
        alpha: alpha.and_then(|a| a.finish_unless_all(&[255])),
        color_space: "DeviceRGB",
        bits_per_component: 8,
        color_key_mask: None,
        decode_colors: 0,
        palette: None,
    })
}

/// The pixels of the lossy or the lossless image of the chunks, of the size
/// given, with the alpha of the ALPH chunk before a lossy one
fn read_frame(mut data: &[u8], width: usize, height: usize) -> Result<Frame, String> {
    let sized = |size: (usize, usize)| {
        if size == (width, height) {
            return Ok(());
        }
        Err("The WebP image is not of the size of its header.".to_string())
    };
    let mut alpha = None;
    loop {
        if data.is_empty() {
            return Err("The WebP file has no image.".into());
        }
        let (kind, chunk, rest) = next_chunk(data)?;
        data = rest;
        match kind {
            b"ALPH" => alpha = alpha.or(Some(chunk)),
            b"VP8L" => {
                sized(webp_lossless::size_of(chunk)?)?;
                let pixels = Pixels::Lossless(webp_lossless::decode(&chunk[5..], width, height)?);
                return Ok(Frame { width, pixels });
            }
            b"VP8 " => {
                sized(webp_lossy::size_of(chunk)?)?;
                // The alpha first, which takes the more memory while it is decoded
                let alpha = alpha.map(|a| decode_alpha(a, width, height)).transpose()?;
                let planes = webp_lossy::decode(chunk, width, height)?;
                return Ok(Frame { width, pixels: Pixels::Lossy(Box::new(planes), alpha) });
            }
            _ => {}
        }
    }
}

/// The alpha of a lossy image from its ALPH chunk: as it is or as the green of
/// a lossless image, each less a prediction of it from the pixels before it
fn decode_alpha(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let (&header, data) = data.split_first().ok_or(END)?;
    let mut alpha: Vec<u8> = match header & 3 {
        0 => data.get(..width * height).ok_or(END)?.to_vec(),
        1 => webp_lossless::decode(data, width, height)?.iter().map(|pixel| (pixel >> 8) as u8).collect(),
        _ => return Err("Unknown compression of the alpha of the WebP image.".into()),
    };
    let filter = header >> 2 & 3;
    if filter == 0 {
        return Ok(alpha);
    }
    for x in 1..width {
        alpha[x] = alpha[x].wrapping_add(alpha[x - 1]); // The top row, from the left
    }
    for y in 1..height {
        let at = y * width;
        alpha[at] = alpha[at].wrapping_add(alpha[at - width]); // The left column, from above
        for i in at + 1..at + width {
            let prediction = match filter {
                1 => alpha[i - 1],
                2 => alpha[i - width],
                _ => clamp(alpha[i - 1] as i32 + alpha[i - width] as i32 - alpha[i - width - 1] as i32),
            };
            alpha[i] = alpha[i].wrapping_add(prediction);
        }
    }
    Ok(alpha)
}
