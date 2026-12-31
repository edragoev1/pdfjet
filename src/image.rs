//! A PNG, a JPEG, a BMP (bmp.rs) or a WebP (webp.rs) drawn on a page: the file read, and written as an image
//! XObject. An opaque PNG's IDAT data as it is, with the
//! /DecodeParms of its filters; any other PNG decoded and compressed again,
//! its alpha in a soft mask; a JPEG byte for byte, turned by its Exif
//! orientation. A PNG is read a row at a time (stream_png).

use crate::bytes::{crc32, exif_orientation, paeth, uint32};
use crate::font::f;
use crate::page::PageRef;
use crate::pdf::{Compliance, Core};
use crate::svg_picture::Colors;

pub(crate) const MAX_DECODED_LENGTH: usize = 256 << 20;
/// The largest image data of an interlaced PNG: 64 MiB. The whole image is
/// held while its passes are put in their places (deinterlace), so that
/// one at the limit fits the 128 MB of a Worker; a 190 KB interlaced PNG of
/// 8000 by 8000 pixels took more than 300 MB before there was a limit
const MAX_INTERLACED_LENGTH: usize = 64 << 20;

pub struct ImageData {
    pub kind: &'static str,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub physical_width: f64,
    pub physical_height: f64,
    pub orientation: u32,
    pub stream: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
    pub color_space: &'static str,
    pub bits_per_component: u32,
    pub color_key_mask: Option<Vec<u32>>,
    pub decode_colors: u32,
    pub palette: Option<Vec<u8>>,
}

thread_local! {
    /// The images of the document being drawn that were read before it, by
    /// their ids (prepareImage of @pdfjet/core): drawn from what was read,
    /// not read again
    static PREPARED: std::cell::RefCell<std::collections::HashMap<String, std::sync::Arc<ImageData>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The images read before the next document, by id, for it alone: given
/// before it is drawn, and taken back (an empty map) after
pub fn set_prepared_images(images: std::collections::HashMap<String, std::sync::Arc<ImageData>>) {
    PREPARED.with(|p| *p.borrow_mut() = images);
}

/// The image of the id read before the document, if it was
pub fn prepared_image(id: &str) -> Option<std::sync::Arc<ImageData>> {
    PREPARED.with(|p| p.borrow().get(id).cloned())
}

pub fn read_image(data: &[u8]) -> Result<ImageData, String> {
    read_image_with(data, false)
}

/// The PNG, the JPEG, the BMP or the WebP read. Every PNG is read with little memory, its data
/// inflated, unfiltered and compressed again a row at a time, never whole
/// (stream_png): the same objects, the same bytes, as the whole
/// image read at once gave (tests/png_paths.rs), which held its data four
/// times over, about 12 bytes a pixel. low_memory is kept for its callers
/// (PdfOptions' low_memory_images, the wasm's set_low_memory) and changes
/// nothing (2 December 2026).
pub fn read_image_with(data: &[u8], _low_memory: bool) -> Result<ImageData, String> {
    match crate::limits::image_kind(data) {
        "png" => read_png(data),
        "jpg" => read_jpg(data),
        // Not one of image_kind's: a request's images are not BMPs or WebPs
        _ if crate::bmp::is_bmp(data) => crate::bmp::read_bmp(data),
        _ if crate::webp::is_webp(data) => crate::webp::read_webp(data),
        _ => Err("The image is not a PNG, a JPEG, a BMP or a WebP.".into()),
    }
}

/// The PNG or the JPEG read as read_image_with reads it, the bytes given:
/// a JPEG's are its stream, moved, not copied (a JPEG of a request was
/// held three times over: its bytes, its stream, the PDF's)
pub fn read_image_owned(data: Vec<u8>, low_memory: bool) -> Result<ImageData, String> {
    if crate::limits::image_kind(&data) == "jpg" {
        let mut jpg = jpg_of(&data)?;
        jpg.stream = data;
        return Ok(jpg);
    }
    read_image_with(&data, low_memory)
}

/// An image of the PDF, added when it is made
#[derive(Clone)]
pub struct Image {
    pub obj_number: i64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    orientation: u32,
    alt_description: String,
}

/// They turn or flip the unit square of an image as stored into the image as
/// seen, for the Exif orientations 2 to 8
pub(crate) const ORIENTATION_MATRICES: [&str; 9] = [
    "", "", "-1 0 0 1 1 0 cm\n", "-1 0 0 -1 1 1 cm\n", "1 0 0 -1 0 1 cm\n", "0 -1 -1 0 1 1 cm\n", "0 -1 1 0 0 1 cm\n",
    "0 1 1 0 0 0 cm\n", "0 1 -1 0 1 0 cm\n",
];

impl Image {
    pub fn new(core: &mut Core, data: &ImageData) -> Image {
        Image::in_colors(core, data, &Colors::Own, false)
    }

    /// The image of the data in the colors, whose pixels are mixed when it is
    /// drawn larger, or are squares
    pub(crate) fn in_colors(core: &mut Core, data: &ImageData, colors: &Colors, interpolated: bool) -> Image {
        Image::made(core, data, None, colors, interpolated)
    }

    /// The image of the data, given: its samples, or its JPEG, moved into
    /// the PDF, not copied again (the same bytes as new)
    pub fn from(core: &mut Core, mut data: ImageData) -> Image {
        let stream = std::mem::take(&mut data.stream);
        Image::made(core, &data, Some(stream), &Colors::Own, false)
    }

    fn made(core: &mut Core, data: &ImageData, stream: Option<Vec<u8>>, colors: &Colors, interpolated: bool) -> Image {
        let mut img = Image {
            obj_number: 0,
            x: 0.0,
            y: 0.0,
            w: f(data.pixel_width as f64),
            h: f(data.pixel_height as f64),
            orientation: 0,
            alt_description: String::new(),
        };
        img.add_image_to_pdf(core, data, stream, colors, interpolated);
        if data.physical_width > 0.0 && data.physical_height > 0.0 {
            img.w = data.physical_width;
            img.h = data.physical_height;
        }
        if (2..=8).contains(&data.orientation) {
            img.orientation = data.orientation;
            if data.orientation >= 5 {
                std::mem::swap(&mut img.w, &mut img.h);
            }
        }
        img
    }

    pub fn width(&self) -> f64 {
        self.w
    }
    pub fn height(&self) -> f64 {
        self.h
    }
    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }
    pub fn scale_by_width_and_height(&mut self, wf: f64, hf: f64) {
        self.w = f(self.w * f(wf));
        self.h = f(self.h * f(hf));
    }
    /// The size drawn, in points: @pdfjet/core/draw's Image.setSize
    pub fn set_size(&mut self, w: f64, h: f64) {
        self.w = f(w);
        self.h = f(h);
    }
    pub fn set_alt_description(&mut self, alt: &str) {
        self.alt_description = alt.into();
    }

    pub fn draw_on(&self, p: &mut PageRef) {
        if self.w == 0.0 || self.h == 0.0 {
            return;
        }
        p.add_bdc("Figure", "", "", &self.alt_description);
        p.save_graphics_state();
        p.float(self.w);
        p.s(" 0 0 ");
        p.float(self.h);
        p.s(" ");
        p.float(self.x);
        p.s(" ");
        let y = f(p.height() - f(self.y + self.h));
        p.float(y);
        p.s(" cm\n");
        if self.orientation != 0 {
            p.s(ORIENTATION_MATRICES[self.orientation as usize]);
        }
        p.s(&format!("/Im{} Do\n", self.obj_number));
        p.restore_graphics_state();
        p.set_figure_bounding_box(self.x, self.y, self.w, self.h);
        p.add_emc();
    }

    fn add_image_to_pdf(
        &mut self,
        c: &mut Core,
        d: &ImageData,
        stream: Option<Vec<u8>>,
        colors: &Colors,
        interpolated: bool,
    ) {
        if d.color_space == "DeviceCMYK" {
            c.fail(CMYK_REFUSED);
            return;
        }
        // Not in a PDF/A, which does not allow it
        let interpolate =
            if interpolated && c.compliance != Compliance::PdfA3aUa1 { "/Interpolate true\n" } else { "" };
        if let Some(alpha) = &d.alpha {
            c.new_obj();
            c.s("<<\n/Type /XObject\n/Subtype /Image\n/Filter /FlateDecode\n");
            c.s(&format!("/Width {}\n/Height {}\n", d.pixel_width, d.pixel_height));
            c.s(&format!("/ColorSpace /DeviceGray\n/BitsPerComponent 8\n{interpolate}/Length "));
            append_stream(c, alpha);
            self.obj_number = c.obj_number();
        }
        let (mut palette, mut function) = (d.palette.as_ref(), 0);
        match colors {
            Colors::Own => {}
            Colors::Palette(colors) => palette = Some(colors),
            Colors::Function(samples) => {
                c.new_obj();
                c.s("<<\n/FunctionType 0\n/Domain [0 1 0 1 0 1]\n/Range [0 1 0 1 0 1]\n");
                c.s("/Size [17 17 17]\n/BitsPerSample 8\n/Filter /FlateDecode\n/Length ");
                append_stream(c, samples);
                function = c.obj_number();
            }
        }
        c.new_obj();
        c.s("<<\n/Type /XObject\n/Subtype /Image\n");
        if d.kind == "jpg" {
            c.s("/Filter /DCTDecode\n");
        } else {
            c.s("/Filter /FlateDecode\n");
            if d.alpha.is_some() {
                c.s(&format!("/SMask {} 0 R\n", self.obj_number));
            } else if let Some(mask) = &d.color_key_mask {
                let m: Vec<String> = mask.iter().map(|v| v.to_string()).collect();
                c.s(&format!("/Mask [{}]\n", m.join(" ")));
            }
        }
        c.s(&format!("/Width {}\n/Height {}\n", d.pixel_width, d.pixel_height));
        if let Some(palette) = palette {
            // A string, encrypted when the PDF is
            let hex = c.hex_string(palette);
            c.s(&format!("/ColorSpace [/Indexed /DeviceRGB {} {hex}]\n", palette.len() / 3 - 1));
        } else if function != 0 {
            // Its three channels are colors of RGB and not inks, which PDF/A
            // asks to be told
            c.s(&format!("/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB {function} 0 R "));
            c.s("<</Subtype /NChannel /Process <</ColorSpace /DeviceRGB /Components [/R /G /B]>>>>]\n");
        } else {
            c.s(&format!("/ColorSpace /{}\n", d.color_space));
        }
        c.s(&format!("/BitsPerComponent {}\n{interpolate}", d.bits_per_component));
        if d.decode_colors != 0 {
            c.s(&format!(
                "/DecodeParms <</Predictor 15 /Colors {} /BitsPerComponent {} /Columns {}>>\n",
                d.decode_colors, d.bits_per_component, d.pixel_width
            ));
        }
        c.s("/Length ");
        match stream {
            Some(stream) => {
                let stream = c.crypt_owned(stream);
                c.integer(stream.len() as i64);
                c.s("\n>>\nstream\n");
                c.bytes_owned(stream);
                c.s("\nendstream\n");
                c.end_obj();
            }
            None => append_stream(c, &d.stream),
        }
        let n = c.obj_number();
        c.images.push(n);
        self.obj_number = n;
    }
}

fn append_stream(c: &mut Core, bytes: &[u8]) {
    let bytes = c.crypt(bytes);
    c.integer(bytes.len() as i64);
    c.s("\n>>\nstream\n");
    c.cow_bytes(bytes);
    c.s("\nendstream\n");
    c.end_obj();
}

pub(crate) const POINTS_PER_METER: f64 = 72.0 / 0.0254;

pub(crate) fn is_writable(v: f64) -> bool {
    v.abs() < 2147483648.0
}

fn read_png(data: &[u8]) -> Result<ImageData, String> {
    let mut at = 8usize;
    let take = |at: &mut usize, n: usize| -> Result<&[u8], String> {
        if *at + n > data.len() {
            return Err("Unexpected end of the PNG stream.".into());
        }
        let b = &data[*at..*at + n];
        *at += n;
        Ok(b)
    };
    let (mut w, mut h, mut bit_depth, mut color_type) = (0u32, 0u32, 8u32, 0u32);
    let mut interlaced = false;
    let mut idat: Vec<u8> = Vec::new();
    let mut idat_chunks = 0;
    let mut plte: Option<Vec<u8>> = None;
    let mut trns: Option<Vec<u8>> = None;
    let mut color_key_mask = None;
    let (mut physical_width, mut physical_height) = (0.0, 0.0);
    let mut i = 0;
    loop {
        let length = uint32(take(&mut at, 4)?, 0);
        if length > 0x7fffffff {
            return Err(format!("Invalid PNG chunk length {length}."));
        }
        let type_and_data_start = at;
        let ty = take(&mut at, 4)?.to_vec();
        let chunk = take(&mut at, length as usize)?.to_vec();
        let crc = crc32(&data[type_and_data_start..type_and_data_start + 4 + length as usize]);
        if crc != uint32(take(&mut at, 4)?, 0) {
            return Err("The PNG is damaged: the checksum (CRC) of a chunk is wrong.".into());
        }
        if ty == b"IEND" {
            break;
        }
        if (i == 0) != (ty == b"IHDR") {
            return Err("Invalid PNG: the IHDR chunk must be the first chunk, and only the first.".into());
        }
        i += 1;
        match &ty[..] {
            b"IHDR" => {
                if chunk.len() != 13 {
                    return Err("Invalid PNG IHDR chunk.".into());
                }
                w = uint32(&chunk, 0);
                h = uint32(&chunk, 4);
                bit_depth = chunk[8] as u32;
                color_type = chunk[9] as u32;
                if chunk[10] != 0 {
                    return Err("Unknown PNG compression method.".into());
                }
                if chunk[11] != 0 {
                    return Err("Unknown PNG filter method.".into());
                }
                interlaced = chunk[12] == 1;
                if chunk[12] > 1 {
                    return Err("Unknown PNG interlace method.".into());
                }
            }
            b"IDAT" => {
                idat.extend_from_slice(&chunk);
                idat_chunks += 1;
            }
            b"PLTE" => {
                if chunk.len() % 3 != 0 || chunk.is_empty() || chunk.len() > 3 * 256 {
                    return Err("Incorrect palette length.".into());
                }
                let mut p = vec![0u8; 3 * 256];
                p[..chunk.len()].copy_from_slice(&chunk);
                plte = Some(p);
            }
            b"tRNS" => {
                if color_type == 3 {
                    trns = Some(chunk);
                } else if color_type == 0 || color_type == 2 {
                    color_key_mask = color_key_mask_of(&chunk, color_type, bit_depth);
                }
            }
            b"pHYs" => {
                if chunk.len() == 9 && chunk[8] == 1 {
                    let (x, y) = (uint32(&chunk, 0), uint32(&chunk, 4));
                    if x != 0 && y != 0 && x <= 0x7fffffff && y <= 0x7fffffff {
                        let width = f((w as f64 * POINTS_PER_METER) / x as f64);
                        let height = f((h as f64 * POINTS_PER_METER) / y as f64);
                        if is_writable(width) && is_writable(height) {
                            physical_width = width;
                            physical_height = height;
                        }
                    }
                }
            }
            _ => {
                if ty[0] & 0x20 == 0 {
                    return Err(format!("Unknown critical PNG chunk {}.", String::from_utf8_lossy(&ty)));
                }
            }
        }
    }
    let channels = png_channels(w, h, color_type, bit_depth, plte.is_some())?;
    let (w64, h64) = (w as u64, h as u64);
    let bytes_per_row = (w64 * channels as u64 * bit_depth as u64).div_ceil(8) as usize;
    let image_data_length = h64 * (1 + bytes_per_row as u64);
    let decoded_length = if color_type == 3 { 4 * w64 * h64 } else { image_data_length };
    let max = MAX_DECODED_LENGTH as u64;
    if h64 > max || image_data_length > max || decoded_length > max {
        return Err(format!("The PNG image is larger than {MAX_DECODED_LENGTH} bytes."));
    }
    if idat_chunks == 0 {
        return Err("The PNG image has no image data.".into());
    }
    let image_data_length = image_data_length as usize;
    if interlaced && image_data_length > MAX_INTERLACED_LENGTH {
        return Err(format!(
            "The interlaced PNG image is larger than {MAX_INTERLACED_LENGTH} bytes: save it without interlacing."
        ));
    }
    let image = if interlaced {
        let image = deinterlace(&idat, w as usize, h as usize, (channels * bit_depth) as usize, bytes_per_row)?;
        idat = Vec::new();
        Some(image)
    } else {
        None
    };
    let mut png = stream_png(StreamParts {
        idat,
        image,
        w: w as usize,
        h: h as usize,
        bit_depth,
        color_type,
        bytes_per_row,
        image_data_length,
        plte: plte.as_deref(),
        trns: trns.as_deref(),
    })?;
    png.physical_width = physical_width;
    png.physical_height = physical_height;
    png.color_key_mask = color_key_mask;
    set_color_space(&mut png, color_type, bit_depth);
    Ok(png)
}

/// The image data of an interlaced PNG (Adam7) as that of one that is not:
/// its seven passes inflated as a stream, each row of a pass unfiltered as
/// it comes and its pixels put in their places in the rows of the image, so
/// that the image is the only large thing held (the passes were inflated
/// whole beside it until 8 December 2026, twice the memory). Its rows go on
/// as they are, each with its filter type 0, not compressed and inflated
/// again
fn deinterlace(
    idat: &[u8],
    w: usize,
    h: usize,
    bits_per_pixel: usize,
    bytes_per_row: usize,
) -> Result<Vec<u8>, String> {
    use miniz_oxide::inflate::stream::{InflateState, inflate};
    use miniz_oxide::{DataFormat, MZFlush, MZStatus};
    const PASSES: [(usize, usize, usize, usize); 7] =
        [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)];
    // The passes that have pixels: where they start, their steps, their
    // width and height in pixels, and their bytes a row
    let passes: Vec<[usize; 7]> = PASSES
        .iter()
        .map(|&(x0, y0, dx, dy)| {
            let (pw, ph) = ((w + dx - 1 - x0.min(w)) / dx, (h + dy - 1 - y0.min(h)) / dy);
            [x0, y0, dx, dy, pw, ph, (pw * bits_per_pixel).div_ceil(8)]
        })
        .filter(|p| p[4] > 0 && p[5] > 0)
        .collect();
    let length: usize = passes.iter().map(|p| p[5] * (1 + p[6])).sum();
    let bpp = (bits_per_pixel / 8).max(1);
    let mut image = vec![0u8; h * (1 + bytes_per_row)];
    let widest = passes.iter().map(|p| p[6]).max().unwrap_or(0);
    // The row of a pass as it comes, its filter byte first, and the row
    // before it, unfiltered
    let mut row: Vec<u8> = Vec::with_capacity(1 + widest);
    let mut prior: Vec<u8> = Vec::with_capacity(widest);
    let (mut pass, mut py, mut total, mut input) = (0usize, 0usize, 0usize, 0usize);
    let mut failure: Option<String> = None;
    let (mut ended, mut broken) = (false, false);
    let mut state = InflateState::new_boxed(DataFormat::Zlib);
    let mut chunk = vec![0u8; 64 << 10];
    loop {
        let r = inflate(&mut state, &idat[input..], &mut chunk, MZFlush::None);
        input += r.bytes_consumed;
        let produced = r.bytes_written;
        total += produced;
        if total > length {
            return Err("The PNG image data is longer than the image.".into());
        }
        let mut at = 0;
        while at < produced {
            let [x0, y0, dx, dy, pw, ph, bpr] = passes[pass];
            let take = (produced - at).min(1 + bpr - row.len());
            row.extend_from_slice(&chunk[at..at + take]);
            at += take;
            if row.len() < 1 + bpr {
                continue;
            }
            let filter = row[0];
            if filter > 4 {
                failure.get_or_insert_with(|| format!("Invalid PNG filter type {filter}."));
            } else if failure.is_none() {
                let line = &mut row[1..];
                unfilter_line(line, if py > 0 { Some(&prior) } else { None }, filter, bpp, bpp.min(bpr));
                let out = (y0 + py * dy) * (1 + bytes_per_row) + 1;
                for px in 0..pw {
                    let x = x0 + px * dx;
                    if bits_per_pixel >= 8 {
                        let n = bits_per_pixel / 8;
                        image[out + x * n..out + (x + 1) * n].copy_from_slice(&line[px * n..(px + 1) * n]);
                    } else {
                        let mask = ((1u16 << bits_per_pixel) - 1) as u8;
                        let (from, to) = (px * bits_per_pixel, x * bits_per_pixel);
                        let v = (line[from / 8] >> (8 - bits_per_pixel - from % 8)) & mask;
                        image[out + to / 8] |= v << (8 - bits_per_pixel - to % 8);
                    }
                }
            }
            prior.clear();
            prior.extend_from_slice(&row[1..]);
            row.clear();
            py += 1;
            if py == ph {
                (pass, py) = (pass + 1, 0);
                prior.clear();
            }
        }
        match r.status {
            Ok(MZStatus::StreamEnd) => {
                ended = true;
                break;
            }
            Ok(_) if produced == 0 && r.bytes_consumed == 0 => break, // The data ends before its stream does
            Ok(_) => {}
            Err(_) => {
                broken = true;
                break;
            }
        }
    }
    if broken {
        return Err("The PNG image data cannot be inflated.".into());
    }
    if total < length || !ended {
        return Err("The PNG image data is shorter than the image.".into());
    }
    if let Some(f) = failure {
        return Err(f);
    }
    Ok(image)
}

fn set_color_space(png: &mut ImageData, color_type: u32, bit_depth: u32) {
    match color_type {
        0 | 4 => {
            png.color_space = "DeviceGray";
            png.bits_per_component = bit_depth;
        }
        3 => {
            png.color_space = "DeviceRGB";
            png.bits_per_component = if png.palette.is_some() { bit_depth } else { 8 };
        }
        _ => {
            png.color_space = "DeviceRGB";
            png.bits_per_component = if bit_depth == 16 { 16 } else { 8 };
        }
    }
}

struct StreamParts<'a> {
    idat: Vec<u8>,
    /// An interlaced PNG's image, its rows unfiltered, in place of its IDAT
    image: Option<Vec<u8>>,
    w: usize,
    h: usize,
    bit_depth: u32,
    color_type: u32,
    bytes_per_row: usize,
    image_data_length: usize,
    plte: Option<&'a [u8]>,
    trns: Option<&'a [u8]>,
}

/// A deflate stream fed as it goes, at an image's level, and whether every
/// byte pushed was one value
/// The level a PNG's decoded samples are compressed at: 5, and 7 for an
/// image of a million pixels or more. zlib-rs's levels 4 to 6 are
/// zlib-ng's "medium" strategy, which packs some large screenshots much
/// less well: 1920x1080 of 16-bit gradients 75.8 KB at 5, 37.8 KB at 7, in
/// 28 ms where 5 took 10 (2 December 2026); a 6.6 megapixel screenshot
/// 118 KB at 5, 78 KB at 7. Smaller images, 36 PNGs of every depth and
/// color and smooth gradients of 320x200 and 800x600, were within 2% at 5
/// of their size at 7, and 20 to 40% faster: the fair test's invoice, its
/// logo with an alpha, 1.50 ms to 1.21 (13 December 2026). The compressed
/// bytes change with the level, the samples they decode to do not.
pub(crate) fn image_level(w: usize, h: usize) -> u32 {
    if w.saturating_mul(h) >= 1_000_000 { 7 } else { 5 }
}

pub(crate) struct Deflater {
    encoder: flate2::write::ZlibEncoder<Vec<u8>>,
    pushed: usize,
    same: i32,
}

impl Deflater {
    pub(crate) fn new(level: u32) -> Deflater {
        Deflater {
            encoder: flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level)),
            pushed: 0,
            same: -1,
        }
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) {
        use std::io::Write;
        self.pushed += bytes.len();
        if self.same != -2 {
            for &b in bytes {
                if self.same == -1 {
                    self.same = b as i32;
                } else if b as i32 != self.same {
                    self.same = -2;
                    break;
                }
            }
        }
        self.encoder.write_all(bytes).expect("a Vec takes all");
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.encoder.finish().expect("a Vec takes all")
    }

    /// The stream, unless nothing was pushed or every byte was the same one
    /// of the values
    pub(crate) fn finish_unless_all(self, values: &[u8]) -> Option<Vec<u8>> {
        if self.pushed == 0 || values.iter().any(|&v| self.same == v as i32) {
            return None;
        }
        Some(self.finish())
    }
}

/// streamPNG: readPNG's objects, the same, with two rows of the image in
/// memory and the data compressed again as it is decoded
fn stream_png(p: StreamParts) -> Result<ImageData, String> {
    let (w, h, bd) = (p.w, p.h, p.bit_depth as usize);
    let mut png = ImageData {
        kind: "png",
        pixel_width: w as u32,
        pixel_height: h as u32,
        physical_width: 0.0,
        physical_height: 0.0,
        orientation: 0,
        stream: Vec::new(),
        alpha: None,
        color_space: "",
        bits_per_component: 0,
        color_key_mask: None,
        decode_colors: 0,
        palette: None,
    };
    let mask = ((1u32 << bd) - 1) as u8;
    // The buffers of a row made at its first row, when the data has one
    let indexes_of = |line: &[u8], out: &mut Vec<u8>| {
        if out.len() != w {
            out.resize(w, 0);
        }
        for (col, o) in out.iter_mut().enumerate() {
            let bit = col * bd;
            *o = (line[bit >> 3] >> (8 - bd - bit % 8)) & mask;
        }
    };
    let mut indexes: Vec<u8> = Vec::new();
    if p.color_type == 0 || p.color_type == 2 || p.color_type == 3 {
        // Embedded as its IDAT when it inflates to its image exactly
        let exact = p.image.is_some() || stream_rows(&p.idat, h, p.bytes_per_row, 1, p.image_data_length, None)?;
        if exact {
            png.decode_colors = if p.color_type == 2 { 3 } else { 1 };
            if p.color_type == 3 {
                let plte = p.plte.unwrap();
                png.palette = Some(plte[..3 << p.bit_depth].to_vec());
                if let Some(t) = p.trns.filter(|t| !t.iter().all(|&b| b == 255)) {
                    let mut alpha = Deflater::new(image_level(w, h));
                    let mut line: Vec<u8> = Vec::new();
                    each_row(&p, 1, &mut |_row, l: &[u8]| {
                        indexes_of(l, &mut indexes);
                        line.resize(w, 0);
                        for col in 0..w {
                            let k = indexes[col] as usize;
                            line[col] = if k < t.len() { t[k] } else { 0xff };
                        }
                        alpha.push(&line);
                    })?;
                    png.alpha = alpha.finish_unless_all(&[255]);
                }
            }
            png.stream = match p.image {
                Some(image) => miniz_oxide::deflate::compress_to_vec_zlib(&image, 1),
                None => p.idat,
            };
            return Ok(png);
        }
    }
    // Decoded: the samples, and the alpha unless it is all opaque
    let mut color = Deflater::new(image_level(w, h));
    let mut alpha = Deflater::new(image_level(w, h));
    let size = if p.bit_depth == 16 { 2 } else { 1 };
    // How a row goes on: as it is, its color split from its alpha, or its
    // palette's colors
    let channels = match p.color_type {
        4 => 1,
        6 => 3,
        _ => 0,
    };
    let bpp = match p.color_type {
        0 => size,
        2 => 3 * size,
        4 | 6 => (channels + 1) * size,
        _ => 1,
    };
    let out_len = if p.color_type == 3 { 3 * w } else { channels * size * w };
    let mut out: Vec<u8> = Vec::new();
    let mut a: Vec<u8> = Vec::new();
    let (palette, trns) = (p.plte, p.trns);
    {
        let mut each = |_r: usize, line: &[u8]| {
            if a.len() != w {
                out.resize(out_len, 0);
                a.resize(w, 0);
            }
            match p.color_type {
                0 | 2 => color.push(line),
                4 | 6 => {
                    for x in 0..w {
                        let s = bpp * x;
                        out[channels * size * x..channels * size * (x + 1)]
                            .copy_from_slice(&line[s..s + channels * size]);
                        a[x] = line[s + channels * size];
                    }
                    color.push(&out);
                    alpha.push(&a);
                }
                _ => {
                    let palette = palette.unwrap();
                    indexes_of(line, &mut indexes);
                    for col in 0..w {
                        let k = indexes[col] as usize;
                        out[3 * col..3 * col + 3].copy_from_slice(&palette[3 * k..3 * k + 3]);
                        a[col] = trns.filter(|t| k < t.len()).map_or(0xff, |t| t[k]);
                    }
                    color.push(&out);
                    if trns.is_some() {
                        alpha.push(&a);
                    }
                }
            }
        };
        each_row(&p, bpp, &mut each)?;
    }
    png.stream = color.finish();
    png.alpha = alpha.finish_unless_all(&[255]);
    Ok(png)
}

/// Each row of the image, unfiltered: an interlaced PNG's from its image,
/// put together already, any other's from its IDAT as it is inflated
fn each_row(p: &StreamParts, bpp: usize, each: &mut dyn FnMut(usize, &[u8])) -> Result<(), String> {
    match &p.image {
        Some(image) => {
            for (row, line) in image.chunks_exact(1 + p.bytes_per_row).enumerate() {
                each(row, &line[1..]);
            }
            Ok(())
        }
        None => stream_rows(&p.idat, p.h, p.bytes_per_row, bpp, p.image_data_length, Some(each)).map(|_| ()),
    }
}

/// streamRows: the image data inflated as it comes, each row's filter
/// undone with the row before it and handed to each, or, with none, its
/// filter type checked alone. It fails as the image read whole failed: data
/// that cannot be inflated, then data shorter than the image, then the first
/// filter type that is not one; and tells whether the data is the image
/// exactly.
type EachRow<'a> = Option<&'a mut dyn FnMut(usize, &[u8])>;

fn stream_rows(
    data: &[u8],
    rows: usize,
    bpr: usize,
    bpp: usize,
    length: usize,
    mut each: EachRow,
) -> Result<bool, String> {
    use miniz_oxide::inflate::stream::{InflateState, inflate};
    use miniz_oxide::{DataFormat, MZFlush, MZStatus};
    let mut state = InflateState::new_boxed(DataFormat::Zlib);
    let mut chunk = vec![0u8; 64 << 10];
    // The row and the two lines made as the data comes, never from the
    // header alone: a PNG of a few bytes can say it is 60,000,000 pixels
    // wide (23 November 2026)
    let mut raw: Vec<u8> = Vec::new();
    let mut lines: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
    let (mut fill, mut row, mut total, mut input) = (0usize, 0usize, 0usize, 0usize);
    let mut failure: Option<String> = None;
    let mut whole = true;
    let first = bpp.min(bpr);
    loop {
        let r = inflate(&mut state, &data[input..], &mut chunk, MZFlush::None);
        input += r.bytes_consumed;
        let produced = r.bytes_written;
        let useful = produced.min(length.saturating_sub(total));
        total += produced;
        let mut at = 0;
        while at < useful && row < rows {
            let take = (useful - at).min(bpr + 1 - fill);
            raw.extend_from_slice(&chunk[at..at + take]);
            fill += take;
            at += take;
            if fill == bpr + 1 {
                let filter = raw[0];
                if failure.is_none() {
                    if filter > 4 {
                        failure = Some(format!("Invalid PNG filter type {filter}."));
                    } else if let Some(each) = each.as_deref_mut() {
                        if lines[0].len() != bpr {
                            lines = [vec![0u8; bpr], vec![0u8; bpr]];
                        }
                        let (a, b) = lines.split_at_mut(1);
                        let (line, prior) = if row & 1 == 0 { (&mut a[0], &b[0]) } else { (&mut b[0], &a[0]) };
                        line.copy_from_slice(&raw[1..]);
                        unfilter_line(line, if row > 0 { Some(prior) } else { None }, filter, bpp, first);
                        each(row, line);
                    }
                }
                row += 1;
                fill = 0;
                raw.clear();
            }
        }
        if total > length {
            break;
        }
        match r.status {
            Ok(MZStatus::StreamEnd) => break,
            Ok(_) if produced == 0 && r.bytes_consumed == 0 => {
                whole = false; // The data ends before its stream does
                break;
            }
            Ok(_) => {}
            Err(_) => {
                whole = false;
                break;
            }
        }
    }
    if !whole && total < length {
        return Err("The PNG image data cannot be inflated.".into());
    }
    if total.min(length) < length {
        return Err("The PNG image data is shorter than the image.".into());
    }
    if let Some(f) = failure {
        return Err(f);
    }
    // Exactly the image: a whole stream of its length, with no bytes after
    // its end, all of the input read
    Ok(whole && total == length && input == data.len())
}

fn unfilter_line(line: &mut [u8], prior: Option<&[u8]>, filter: u8, bpp: usize, first: usize) {
    let n = line.len();
    match (filter, prior) {
        (1, _) | (4, None) => {
            for i in bpp..n {
                line[i] = line[i].wrapping_add(line[i - bpp]);
            }
        }
        (2, Some(p)) => {
            for i in 0..n {
                line[i] = line[i].wrapping_add(p[i]);
            }
        }
        (3, None) => {
            for i in bpp..n {
                line[i] = line[i].wrapping_add(line[i - bpp] >> 1);
            }
        }
        (3, Some(p)) => {
            for i in 0..first {
                line[i] = line[i].wrapping_add(p[i] >> 1);
            }
            for i in bpp..n {
                line[i] = line[i].wrapping_add(((line[i - bpp] as u32 + p[i] as u32) >> 1) as u8);
            }
        }
        (4, Some(p)) => {
            for i in 0..first {
                line[i] = line[i].wrapping_add(p[i]);
            }
            for i in bpp..n {
                line[i] = line[i].wrapping_add(paeth(line[i - bpp] as i32, p[i] as i32, p[i - bpp] as i32) as u8);
            }
        }
        _ => {}
    }
}

fn png_channels(w: u32, h: u32, color_type: u32, depth: u32, has_palette: bool) -> Result<u32, String> {
    if w == 0 || h == 0 || w > 0x7fffffff || h > 0x7fffffff {
        return Err("Invalid PNG image size.".into());
    }
    let (channels, depths): (u32, &[u32]) = match color_type {
        0 => (1, &[1, 2, 4, 8, 16]),
        2 => (3, &[8, 16]),
        3 => (1, &[1, 2, 4, 8]),
        4 => (2, &[8, 16]),
        6 => (4, &[8, 16]),
        _ => return Err(format!("Invalid PNG color type {color_type}.")),
    };
    if !depths.contains(&depth) {
        return Err(format!("Invalid PNG bit depth {depth} for color type {color_type}."));
    }
    if color_type == 3 && !has_palette {
        return Err("The PNG palette image has no PLTE chunk.".into());
    }
    Ok(channels)
}

fn color_key_mask_of(chunk: &[u8], color_type: u32, bit_depth: u32) -> Option<Vec<u32>> {
    let components = if color_type == 0 { 1 } else { 3 };
    // A depth no PNG has is refused later, and is too far to shift by
    if chunk.len() != 2 * components || bit_depth > 16 {
        return None;
    }
    let max = ((1u64 << bit_depth) - 1) as u32;
    let mut mask = Vec::new();
    for i in 0..components {
        let s = ((chunk[2 * i] as u32) << 8 | chunk[2 * i + 1] as u32) & max;
        mask.push(s);
        mask.push(s);
    }
    Some(mask)
}

const SOF0: u8 = 0xc0;
const SOF1: u8 = 0xc1;
const SOF2: u8 = 0xc2;
const APP0: u8 = 0xe0;
const APP1: u8 = 0xe1;
const APP14: u8 = 0xee;
const TEM: u8 = 0x01;
const RST0: u8 = 0xd0;
const RST7: u8 = 0xd7;
const SOI: u8 = 0xd8;
const EOI: u8 = 0xd9;
const SOS: u8 = 0xda;
/// A CMYK JPEG in a PDF/A file, whose colors are sRGB (its output intent)
pub const CMYK_REFUSED: &str =
    "a CMYK JPEG: a PDF/A file of PDFjet takes gray or RGB images. Save the image as RGB (sRGB) and give it again.";

/// The most pixels of a JPEG: a 200-megapixel photo goes, a header that
/// says 65,535 by 65,535 does not, which a viewer would try to decode
pub const MAX_JPEG_PIXELS: u64 = 250_000_000;

const CUT_SHORT: &str = "The JPEG is cut short: its image data has no end.";

struct Jpg<'a> {
    b: &'a [u8],
    i: usize,
}

impl Jpg<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.i).ok_or("unexpected EOF")?;
        self.i += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<usize, String> {
        Ok((self.byte()? as usize) << 8 | self.byte()? as usize)
    }
    fn next_marker(&mut self) -> Result<u8, String> {
        loop {
            let mut ch = self.byte()?;
            while ch != 0xff {
                ch = self.byte()?;
            }
            while ch == 0xff {
                ch = self.byte()?;
            }
            if ch != 0 {
                return Ok(ch);
            }
        }
    }
    fn segment_end(&mut self) -> Result<usize, String> {
        let length = self.u16()?;
        if length < 2 {
            return Err("The JPEG is damaged: a segment is shorter than its own length.".into());
        }
        let end = self.i + length - 2;
        if end > self.b.len() {
            return Err(CUT_SHORT.into());
        }
        Ok(end)
    }
    fn skip_variable(&mut self) -> Result<(), String> {
        let length = self.u16()?;
        if length < 2 {
            return Err("The JPEG is damaged: a segment is shorter than its own length.".into());
        }
        for _ in 2..length {
            self.byte()?;
        }
        Ok(())
    }
}

fn read_jpg(buffer: &[u8]) -> Result<ImageData, String> {
    let mut jpg = jpg_of(buffer)?;
    jpg.stream = buffer.to_vec();
    Ok(jpg)
}

/// The JPEG read, its stream left empty for the caller's bytes
fn jpg_of(buffer: &[u8]) -> Result<ImageData, String> {
    if buffer.len() < 2 || buffer[0] != 0xff || buffer[1] != 0xd8 {
        return Err("The image is not a JPEG: it does not begin as one.".into());
    }
    let mut j = Jpg { b: buffer, i: 2 };
    let (mut density_unit, mut x_density, mut y_density, mut orientation) = (0u8, 0u32, 0u32, 0u32);
    loop {
        let ch = j.next_marker()?;
        if ch == TEM || ch == SOI || (RST0..=RST7).contains(&ch) {
            continue;
        }
        if ch == EOI {
            return Err("The JPEG ends before its frame header.".into());
        }
        if (0xc3..=0xcf).contains(&ch) && ![0xc4, 0xc8, 0xcc].contains(&ch) {
            return Err(format!(
                "The JPEG is lossless, hierarchical or arithmetic coded (SOF{}), which a PDF reader cannot decode.",
                ch - SOF0
            ));
        }
        if ch == SOF0 || ch == SOF1 || ch == SOF2 {
            let segment = j.i;
            let length = j.u16()?;
            let precision = j.byte()?;
            if precision != 8 {
                return Err(format!("The JPEG has {precision} bits per color component, not 8."));
            }
            let height = j.u16()?;
            let width = j.u16()?;
            let components = j.byte()? as usize;
            if width == 0 || height == 0 || !(components == 1 || components == 3 || components == 4) {
                return Err("Invalid JPEG dimensions or component count.".into());
            }
            if width as u64 * height as u64 > MAX_JPEG_PIXELS {
                return Err(format!(
                    "The JPEG is {width} by {height} pixels: more than the {} million a JPEG may have.",
                    MAX_JPEG_PIXELS / 1_000_000
                ));
            }
            if length != 3 * components + 8 {
                return Err(format!(
                    "The JPEG frame header is {length} bytes, not the {} of its {components} color components.",
                    3 * components + 8
                ));
            }
            let end = segment + length;
            if !(end > j.i && end <= buffer.len()) {
                return Err(CUT_SHORT.into());
            }
            j.i = end;
            let scan = (|| -> Result<(), String> {
                loop {
                    let m = j.next_marker()?;
                    if m == EOI {
                        return Err(CUT_SHORT.into());
                    }
                    if m == SOS {
                        return Ok(());
                    }
                    if m == TEM || m == SOI || (RST0..=RST7).contains(&m) {
                        continue;
                    }
                    if m == APP14 {
                        j.i = j.segment_end()?;
                        continue;
                    }
                    j.skip_variable()?;
                }
            })();
            if scan.is_err() {
                return Err(CUT_SHORT.into());
            }
            let scan_length = j.u16().map_err(|_| CUT_SHORT.to_string())?;
            let start = j.i + scan_length - 2.min(scan_length);
            if scan_length < 2 || start > buffer.len() {
                return Err(CUT_SHORT.into());
            }
            if !has_eoi(buffer, start) {
                // A JPEG without its end of image marker; its scans are not
                // yet checked one by one
                return Err(CUT_SHORT.into());
            }
            let points_per_unit = match density_unit {
                1 => 72.0,
                2 => 72.0 / 2.54,
                _ => 0.0,
            };
            let physical = |pixels: usize, density: u32| -> f64 {
                if points_per_unit == 0.0 || density == 0 || x_density == 0 || y_density == 0 {
                    return 0.0;
                }
                let size = f((pixels as f64 * points_per_unit) / density as f64);
                if is_writable(size) { size } else { 0.0 }
            };
            return Ok(ImageData {
                kind: "jpg",
                pixel_width: width as u32,
                pixel_height: height as u32,
                physical_width: physical(width, x_density),
                physical_height: physical(height, y_density),
                orientation,
                stream: Vec::new(),
                alpha: None,
                color_space: match components {
                    1 => "DeviceGray",
                    3 => "DeviceRGB",
                    _ => "DeviceCMYK",
                },
                bits_per_component: 8,
                color_key_mask: None,
                decode_colors: 0,
                palette: None,
            });
        }
        if ch == APP0 {
            let end = j.segment_end()?;
            if end - j.i >= 12 && &buffer[j.i..j.i + 5] == b"JFIF\0" {
                density_unit = buffer[j.i + 7];
                x_density = (buffer[j.i + 8] as u32) << 8 | buffer[j.i + 9] as u32;
                y_density = (buffer[j.i + 10] as u32) << 8 | buffer[j.i + 11] as u32;
            }
            j.i = end;
        } else if ch == APP1 {
            let end = j.segment_end()?;
            if orientation == 0 {
                orientation = exif_orientation(&buffer[j.i..end]);
            }
            j.i = end;
        } else if ch == APP14 {
            j.i = j.segment_end()?;
        } else {
            j.skip_variable()?;
        }
    }
}

fn has_eoi(buffer: &[u8], start: usize) -> bool {
    let n = buffer.len();
    if n >= start + 2 && buffer[n - 2] == 0xff && buffer[n - 1] == EOI {
        return true;
    }
    (start..n.saturating_sub(1)).any(|i| buffer[i] == 0xff && buffer[i + 1] == EOI)
}
