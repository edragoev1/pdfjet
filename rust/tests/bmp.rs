//! BMPs read (src/bmp.rs), as PDFjet for Go, Java and C# tests them: every
//! depth, the masks, the alpha, the rows from the bottom and from the top,
//! the size the header asks for, and what is refused, in the same words.

use pdfjet::image::{ImageData, read_image};
use std::io::Read;

/// Red and green on the top row, blue and white on the bottom one
const RGB: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
const PALETTE: [u32; 4] = [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF];

struct Bmp<'a> {
    header_size: usize,
    height: i32,
    depth: u16,
    compression: u32,
    masks: &'a [u32],
    palette: &'a [u32],
    /// The rows in the file's order, each padded to 4 bytes
    rows: [&'a [u8]; 2],
}

const PLAIN: Bmp =
    Bmp { header_size: 40, height: 2, depth: 24, compression: 0, masks: &[], palette: &[], rows: [&[], &[]] };

impl Bmp<'_> {
    /// A file of 2 by 2 pixels, at 72 to the inch
    fn bytes(&self) -> Vec<u8> {
        let after = if self.header_size == 40 { 4 * self.masks.len() } else { 0 };
        let offset = 14 + self.header_size + after + 4 * self.palette.len();
        let mut b = b"BM".to_vec();
        let mut put = |v: u32| b.extend_from_slice(&v.to_le_bytes());
        for v in [0, 0, offset as u32, self.header_size as u32, 2, self.height as u32] {
            put(v);
        }
        put(1 | (self.depth as u32) << 16);
        for v in [self.compression, 0, 2835, 2835, self.palette.len() as u32, 0] {
            put(v);
        }
        self.masks.iter().for_each(|&m| put(m));
        b.resize(offset - 4 * self.palette.len(), 0);
        for c in self.palette {
            b.extend_from_slice(&c.to_le_bytes());
        }
        for row in self.rows {
            b.extend_from_slice(row);
            b.resize(b.len() + row.len().next_multiple_of(4) - row.len(), 0);
        }
        b
    }
}

fn header(w: i32, h: i32, depth: u16, colors: i32) -> Vec<u8> {
    let mut b = Bmp { depth, ..PLAIN }.bytes();
    b[18..22].copy_from_slice(&w.to_le_bytes());
    b[22..26].copy_from_slice(&h.to_le_bytes());
    b[46..50].copy_from_slice(&colors.to_le_bytes());
    b
}

fn inflate(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(data).read_to_end(&mut out).unwrap();
    out
}

fn read(b: &Bmp) -> ImageData {
    read_image(&b.bytes()).unwrap()
}

fn error(data: &[u8]) -> String {
    read_image(data).err().expect("refused")
}

const BOTTOM_24: &[u8] = &[255, 0, 0, 255, 255, 255];
const TOP_24: &[u8] = &[0, 0, 255, 0, 255, 0];

#[test]
fn rows_from_the_bottom_or_the_top() {
    let up = read(&Bmp { rows: [BOTTOM_24, TOP_24], ..PLAIN });
    let down = read(&Bmp { height: -2, rows: [TOP_24, BOTTOM_24], ..PLAIN });
    for image in [up, down] {
        assert_eq!((image.pixel_width, image.pixel_height), (2, 2));
        assert_eq!(inflate(&image.stream), RGB);
        assert!((image.physical_width - 2.0).abs() < 0.001, "2835 pixels a metre is 72 an inch");
    }
}

#[test]
fn every_depth() {
    let five = [0x1F, 0x00, 0xFF, 0x7F];
    let six = [0x1F, 0x00, 0xFF, 0xFF];
    let of = |b: Bmp| assert_eq!(inflate(&read(&b).stream), RGB, "{} bits", b.depth);
    of(Bmp { depth: 4, palette: &PALETTE, rows: [&[0x23], &[0x01]], ..PLAIN });
    of(Bmp { depth: 8, palette: &PALETTE, rows: [&[2, 3], &[0, 1]], ..PLAIN });
    of(Bmp { depth: 8, header_size: 124, palette: &PALETTE, rows: [&[2, 3], &[0, 1]], ..PLAIN });
    of(Bmp { depth: 16, rows: [&five, &[0x00, 0x7C, 0xE0, 0x03]], ..PLAIN });
    of(Bmp {
        depth: 16,
        compression: 3,
        masks: &[0xF800, 0x07E0, 0x001F],
        rows: [&six, &[0x00, 0xF8, 0xE0, 0x07]],
        ..PLAIN
    });
    of(Bmp { depth: 32, rows: [&[255, 0, 0, 0, 255, 255, 255, 0], &[0, 0, 255, 0, 0, 255, 0, 0]], ..PLAIN });
    // Red in the low byte, in a header of 108 bytes
    of(Bmp {
        depth: 32,
        header_size: 108,
        compression: 3,
        masks: &[0xFF, 0xFF00, 0xFF0000],
        rows: [&[0, 0, 255, 0, 255, 255, 255, 0], &[255, 0, 0, 0, 0, 255, 0, 0]],
        ..PLAIN
    });
    // 1 bit: the first of two colors is black
    let one = read(&Bmp { depth: 1, palette: &[0, 0xFFFFFF], rows: [&[0x40], &[0x80]], ..PLAIN });
    assert_eq!(inflate(&one.stream), [255, 255, 255, 0, 0, 0, 0, 0, 0, 255, 255, 255]);
    // A color past the palette is black
    let past = read(&Bmp { depth: 8, palette: &[0x102030, 0x405060], rows: [&[0, 0], &[1, 5]], ..PLAIN });
    assert_eq!(inflate(&past.stream), [0x40, 0x50, 0x60, 0, 0, 0, 0x10, 0x20, 0x30, 0x10, 0x20, 0x30]);
}

#[test]
fn the_alpha_of_the_larger_headers() {
    let masks = [0xFF0000, 0xFF00, 0xFF, 0xFF000000];
    let with = |a: [u8; 4]| {
        let bottom = [255, 0, 0, a[2], 255, 255, 255, a[3]];
        let top = [0, 0, 255, a[0], 0, 255, 0, a[1]];
        read(&Bmp { depth: 32, header_size: 108, compression: 3, masks: &masks, rows: [&bottom, &top], ..PLAIN })
    };
    let image = with([255, 128, 0, 7]);
    assert_eq!(inflate(&image.stream), RGB);
    assert_eq!(inflate(image.alpha.as_deref().unwrap()), [255, 128, 0, 7]);
    // 0 in every pixel is of a writer that does not know of it
    assert!(with([0; 4]).alpha.is_none());
    assert!(with([255; 4]).alpha.is_none());
}

#[test]
fn what_is_refused() {
    for (w, h) in [(0, 2), (2, 0), (-2, 2), (2, i32::MIN)] {
        assert_eq!(error(&header(w, h, 24, 0)), "Invalid BMP image size.");
    }
    for (w, h, depth) in [(20000, 20000, 24), (i32::MAX, i32::MAX, 32), (i32::MAX, 1, 32)] {
        assert_eq!(error(&header(w, h, depth, 0)), "The BMP image is larger than 268435456 bytes.");
    }
    assert_eq!(error(&header(2, 2, 2, 0)), "Can only parse 1 bit, 4bit, 8bit, 16bit, 24bit and 32bit images");
    assert_eq!(error(&header(2, 2, 8, i32::MAX)), "Invalid BMP palette size 2147483647.");
    let rle = Bmp { depth: 8, compression: 1, palette: &PALETTE, rows: [&[1, 2, 1, 3], &[0, 1, 0, 0]], ..PLAIN };
    assert_eq!(error(&rle.bytes()), "Compressed BMP images are not supported.");
    // Without the padding of its last row, read; a byte shorter, not
    let whole = Bmp { rows: [BOTTOM_24, TOP_24], ..PLAIN }.bytes();
    let n = whole.len();
    assert_eq!(inflate(&read_image(&whole[..n - 2]).unwrap().stream), RGB);
    assert_eq!(error(&whole[..n - 3]), "Unexpected end of stream: expected 6 bytes");
    for cut in 2..n - 2 {
        error(&whole[..cut]);
    }
}

/// An image of a JSON document, as a PNG is
#[test]
fn drawn_in_a_document() {
    let fonts = |name: &str| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let family = name.split('-').next().unwrap();
        std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
    };
    let json = br#"{"title":"Image","language":"en-US","content":[{"image":"i","alt":"Four colors"}]}"#;
    let bmp = Bmp { rows: [BOTTOM_24, TOP_24], ..PLAIN }.bytes();
    let images = std::collections::HashMap::from([("i".to_string(), bmp)]);
    let none = std::collections::HashMap::new();
    let options = pdfjet::pdf::PdfOptions::default();
    let parts = pdfjet::flow::write_json(json, &images, &none, &fonts, &Default::default(), options).unwrap();
    let pdf = pdfjet::pdf::joined(parts);
    let objects = pdfjet::pdf_reader::read_pdf(&pdf).unwrap();
    let image = objects.iter().find(|o| o.get_value("/Subtype") == b"/Image").expect("the image");
    assert_eq!(image.get_data().unwrap(), RGB);
}
