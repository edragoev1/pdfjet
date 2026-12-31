//! A PNG read a row at a time (low memory) gives what it gives read whole:
//! the same objects, the same samples once inflated, the same alpha, or the
//! same words of refusal. PNGs of every color type and bit depth, every
//! filter, with and without transparency, their data in several IDATs, and
//! broken: too short, too long, a bad filter, cut off.

use pdfjet::bytes::crc32;
use pdfjet::image::{ImageData, read_image_with};
use std::io::{Read, Write};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut td = kind.to_vec();
    td.extend_from_slice(data);
    out.extend_from_slice(&td);
    out.extend_from_slice(&crc32(&td).to_be_bytes());
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn inflate(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(data).read_to_end(&mut out).unwrap();
    out
}

#[allow(clippy::too_many_arguments)]
fn png(
    r: &mut Rng,
    w: u32,
    h: u32,
    color_type: u8,
    depth: u8,
    trns: Option<Vec<u8>>,
    palette: usize,
    rows: u32,
    extra: usize,
    bad_filter: bool,
    cut: usize,
    idats: usize,
) -> Vec<u8> {
    let channels = match color_type {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        _ => 4,
    };
    let bpr = ((w * channels * depth as u32) as usize).div_ceil(8);
    let mut raw = Vec::new();
    for row in 0..rows {
        let filter = if bad_filter && row == rows / 2 { 7 } else { (r.next() % 5) as u8 };
        raw.push(filter);
        for _ in 0..bpr {
            // Opaque samples mostly, so that an alpha of all 255 happens too
            raw.push(if r.next().is_multiple_of(3) { 255 } else { r.byte() });
        }
    }
    for _ in 0..extra {
        raw.push(r.byte());
    }
    let mut z = zlib(&raw);
    z.truncate(z.len().saturating_sub(cut));
    let mut out = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[depth, color_type, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    if color_type == 3 {
        let p: Vec<u8> = (0..3 * palette).map(|_| r.byte()).collect();
        chunk(&mut out, b"PLTE", &p);
    }
    if let Some(t) = trns {
        chunk(&mut out, b"tRNS", &t);
    }
    let n = z.len().div_ceil(idats).max(1);
    for part in z.chunks(n) {
        chunk(&mut out, b"IDAT", part);
    }
    chunk(&mut out, b"IEND", &[]);
    out
}

fn same(a: &ImageData, b: &ImageData) -> Result<(), String> {
    let check = |what: &str, x: String, y: String| if x == y { Ok(()) } else { Err(format!("{what}: {x} / {y}")) };
    check("size", format!("{}x{}", a.pixel_width, a.pixel_height), format!("{}x{}", b.pixel_width, b.pixel_height))?;
    check("color space", a.color_space.into(), b.color_space.into())?;
    check("bits", a.bits_per_component.to_string(), b.bits_per_component.to_string())?;
    check("decode colors", a.decode_colors.to_string(), b.decode_colors.to_string())?;
    check("palette", format!("{:?}", a.palette), format!("{:?}", b.palette))?;
    check("mask", format!("{:?}", a.color_key_mask), format!("{:?}", b.color_key_mask))?;
    check(
        "physical",
        format!("{} {}", a.physical_width, a.physical_height),
        format!("{} {}", b.physical_width, b.physical_height),
    )?;
    // An IDAT embedded as it is, or samples compressed again: the same once inflated
    if a.decode_colors != 0 {
        check("idat", format!("{:?}", a.stream), format!("{:?}", b.stream))?;
    } else {
        if inflate(&a.stream) != inflate(&b.stream) {
            return Err("the samples differ".into());
        }
    }
    match (&a.alpha, &b.alpha) {
        (None, None) => Ok(()),
        (Some(x), Some(y)) if inflate(x) == inflate(y) => Ok(()),
        _ => Err(format!("the alpha differs: {} / {}", a.alpha.is_some(), b.alpha.is_some())),
    }
}

#[test]
fn low_memory_reads_as_whole() {
    let mut r = Rng(0x9e3779b97f4a7c15);
    let kinds: &[(u8, &[u8])] =
        &[(0, &[1, 2, 4, 8, 16]), (2, &[8, 16]), (3, &[1, 2, 4, 8]), (4, &[8, 16]), (6, &[8, 16])];
    let mut tried = 0;
    let mut refused = 0;
    for &(color_type, depths) in kinds {
        for &depth in depths {
            for &(w, h) in &[(1u32, 1u32), (7, 5), (33, 17), (300, 9)] {
                for variant in 0..9 {
                    let trns = match (color_type, variant % 3) {
                        (0, 1) => Some(vec![0, 7]),
                        (2, 1) => Some(vec![0, 1, 0, 2, 0, 3]),
                        (3, 1) => Some((0..5).map(|i| if i == 2 { 255 } else { (i * 40) as u8 }).collect()),
                        (3, 2) => Some(vec![255, 255, 255]),
                        _ => None,
                    };
                    let palette = if variant == 4 { 2 } else { 1usize << depth.min(8) };
                    let (rows, extra, bad, cut) = match variant {
                        5 => (h - 1, 0, false, 0),
                        6 => (h, 5, false, 0),
                        7 => (h, 0, true, 0),
                        8 => (h, 0, false, 4),
                        _ => (h, 0, false, 0),
                    };
                    let data = png(
                        &mut r,
                        w,
                        h,
                        color_type,
                        depth,
                        trns,
                        palette,
                        rows,
                        extra,
                        bad,
                        cut,
                        1 + variant as usize % 3,
                    );
                    let whole = read_image_with(&data, false);
                    let rows_at_a_time = read_image_with(&data, true);
                    tried += 1;
                    match (whole, rows_at_a_time) {
                        (Ok(a), Ok(b)) => {
                            if let Err(e) = same(&a, &b) {
                                panic!("type {color_type} depth {depth} {w}x{h} variant {variant}: {e}");
                            }
                        }
                        (Err(a), Err(b)) => {
                            assert_eq!(a, b, "type {color_type} depth {depth} {w}x{h} variant {variant}");
                            refused += 1;
                        }
                        (a, b) => panic!(
                            "type {color_type} depth {depth} {w}x{h} variant {variant}: whole {:?}, rows {:?}",
                            a.err(),
                            b.err()
                        ),
                    }
                }
            }
        }
    }
    println!("{tried} PNGs, {refused} refused by both");
    assert!(refused > 0 && refused < tried);
}
