//! The rvrn feature applied to an instance (src/varrvrn.rs): the glyphs
//! Fraunces swaps at each value of its axes, as pdfjet's src/varrvrn_test.go
//! has them, and the same bytes as Go's instances.

use pdfjet::font::Font;
use pdfjet::varfont::instance_font;
use std::sync::Arc;

// Fraunces, Google Fonts' variable .ttf, opsz 9 to 144, wght 100 to 900,
// SOFT 0 to 100, WONK 0 to 1: its wonky h, m, n, s and & (glyphs 37, 43,
// 45, 51, 60) become upright ones (38, 44, 46, 52, 61) when WONK is under
// 0.5, and at its smallest optical sizes whatever WONK is
const FRAUNCES: &str = "testdata/fonts/FrauncesVariable/Fraunces-Variable.ttf";
const FRAUNCES_ITALIC: &str = "testdata/fonts/FrauncesVariable/Fraunces-Italic-Variable.ttf";

type Axes<'a> = &'a [(&'a str, f32)];

fn read(path: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn instance(path: &str, axes: &[(&str, f32)]) -> Vec<u8> {
    instance_font(&read(path), axes).unwrap()
}

fn glyph(font: &[u8], c: char) -> i64 {
    Font::new(&[], Arc::from(font), 1).unwrap().gid(c as u32)
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16::from_be_bytes([font[4], font[5]]) as usize;
    (0..count).map(|i| &font[12 + 16 * i..28 + 16 * i]).find(|r| &r[..4] == tag).map(|r| {
        let offset = u32::from_be_bytes(r[8..12].try_into().unwrap()) as usize;
        let length = u32::from_be_bytes(r[12..16].try_into().unwrap()) as usize;
        &font[offset..offset + length]
    })
}

#[test]
fn the_glyphs_of_the_axes() {
    let wonky = [37, 43, 45, 51, 60, 29];
    let upright = [38, 44, 46, 52, 61, 29];
    let cases: &[(Axes, [i64; 6])] = &[
        (&[("opsz", 72.0), ("wght", 400.0), ("WONK", 0.0)], upright),
        (&[("opsz", 72.0), ("wght", 400.0), ("WONK", 0.4)], upright),
        (&[("opsz", 72.0), ("wght", 400.0), ("WONK", 0.6)], wonky),
        (&[("opsz", 72.0), ("wght", 400.0), ("WONK", 1.0)], wonky),
        (&[("opsz", 72.0), ("wght", 400.0)], wonky),
        (&[("opsz", 9.0), ("wght", 400.0)], upright),
        (&[("opsz", 9.0), ("wght", 900.0)], upright),
        (&[("opsz", 144.0), ("wght", 100.0)], wonky),
        (&[("opsz", 144.0), ("WONK", 0.0)], upright),
    ];
    for (axes, want) in cases {
        let font = instance(FRAUNCES, axes);
        for (i, c) in "hmns&a".chars().enumerate() {
            assert_eq!(glyph(&font, c), want[i], "{axes:?} {c}");
        }
    }
    assert_eq!(glyph(&instance(FRAUNCES, &[("WONK", 0.0)]), 'ñ'), 583); // 577 when wonky
}

#[test]
fn the_bytes_of_go() {
    // FNV-1a of Go's instances, of the same fonts and values
    let cases: &[(&str, Axes, u64, usize)] = &[
        (FRAUNCES, &[("opsz", 72.0), ("wght", 400.0), ("WONK", 0.0)], 0x1ed1a6718b7a53c6, 89668),
        (FRAUNCES, &[("opsz", 72.0), ("wght", 400.0), ("WONK", 1.0)], 0x4d971d4beba6dec0, 80556),
        (FRAUNCES_ITALIC, &[("opsz", 9.0), ("wght", 300.0)], 0xee402c7bf3b3e49d, 113844),
    ];
    for &(path, axes, hash, size) in cases {
        let font = instance(path, axes);
        assert_eq!((fnv(&font), font.len()), (hash, size), "{path} {axes:?}");
    }
}

#[test]
fn the_cmap_stays_where_rvrn_swaps_nothing() {
    let font = read(FRAUNCES);
    let instance = instance(FRAUNCES, &[("opsz", 72.0), ("wght", 400.0), ("WONK", 1.0)]);
    assert!(table(&font, b"cmap").is_some());
    assert_eq!(table(&font, b"cmap"), table(&instance, b"cmap"));
}

/// A cmap of format 12 whose 20,000 groups each map U+0020 to U+10FFFF, a
/// font made to be read for hours, is read once: each group maps only the
/// characters past those of the groups before it, as pdfjet's Go test
#[test]
fn a_cmap_of_repeated_groups_is_read_once() {
    let groups: u32 = 20000;
    let mut cmap = Vec::new();
    for v in [0u16, 1, 3, 10] {
        cmap.extend_from_slice(&v.to_be_bytes());
    }
    cmap.extend_from_slice(&12u32.to_be_bytes());
    cmap.extend_from_slice(&12u16.to_be_bytes());
    cmap.extend_from_slice(&0u16.to_be_bytes());
    for v in [16 + 12 * groups, 0, groups] {
        cmap.extend_from_slice(&v.to_be_bytes());
    }
    for _ in 0..groups {
        for v in [0x20u32, 0x10FFFF, 0] {
            cmap.extend_from_slice(&v.to_be_bytes());
        }
    }
    let mut font = read(FRAUNCES);
    while !font.len().is_multiple_of(4) {
        font.push(0);
    }
    let at = font.len() as u32;
    font.extend_from_slice(&cmap);
    let n = u16::from_be_bytes([font[4], font[5]]) as usize;
    for i in 0..n {
        let r = 12 + 16 * i;
        if &font[r..r + 4] == b"cmap" {
            font[r + 8..r + 12].copy_from_slice(&at.to_be_bytes());
            font[r + 12..r + 16].copy_from_slice(&(cmap.len() as u32).to_be_bytes());
        }
    }
    let start = std::time::Instant::now();
    instance_font(&font, &[("WONK", 0.0)]).unwrap();
    assert!(start.elapsed().as_secs() < 10, "the instance took {:?}", start.elapsed());
}
