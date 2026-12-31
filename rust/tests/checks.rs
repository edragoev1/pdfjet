//! What a document may not carry into a PDF/UA file, and what the engine
//! does instead: a heading tagged one level at most below the one before
//! it, the first H1; a language tag that is not well formed refused; and
//! Deflate data whose distance goes back past its start refused.

use pdfjet::flow::write_json;
use pdfjet::inflate::{FlateError, Outcome, inflate_raw, zlib_inflate};
use pdfjet::pdf::{PdfOptions, joined};
use std::collections::HashMap;
use std::sync::Arc;

fn fonts(name: &str) -> Result<Arc<[u8]>, String> {
    let family = name.split('-').next().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
}

fn pdf(doc: &str) -> Result<Vec<u8>, String> {
    let none = HashMap::new();
    let options = PdfOptions { compression: false, ..PdfOptions::default() };
    write_json(doc.as_bytes(), &none, &none, &fonts, &HashMap::new(), options).map(joined)
}

/// The structure types of the headings, in the order of the PDF's objects
fn headings(pdf: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(pdf);
    text.split("<</S /")
        .skip(1)
        .map(|s| s.split_whitespace().next().unwrap().to_string())
        .filter(|s| s.len() == 2 && s.starts_with('H'))
        .collect()
}

fn doc_of_levels(levels: &[u8]) -> String {
    let content: Vec<String> = levels
        .iter()
        .enumerate()
        .map(|(i, l)| format!(r#"{{"heading": "Heading {i}", "level": {l}}}, {{"paragraph": "Text {i}"}}"#))
        .collect();
    format!(r#"{{"title": "Headings", "language": "en-US", "content": [{}]}}"#, content.join(", "))
}

#[test]
fn headings_are_tagged_in_order() {
    for (asked, tagged) in [
        (&[1, 2, 3, 2, 3, 1][..], &["H1", "H2", "H3", "H2", "H3", "H1"][..]),
        (&[3, 4, 3, 5], &["H1", "H2", "H1", "H2"]),
        (&[1, 4, 6, 2], &["H1", "H2", "H3", "H2"]),
        (&[2, 2, 1], &["H1", "H1", "H1"]),
    ] {
        let pdf = pdf(&doc_of_levels(asked)).unwrap();
        assert_eq!(headings(&pdf), tagged, "asked {asked:?}");
        // The marked content says the same
        let text = String::from_utf8_lossy(&pdf);
        for h in ["H4", "H5", "H6"] {
            assert!(!text.contains(&format!("/{h} <</MCID")) || tagged.contains(&h), "{h} in the content of {asked:?}");
        }
    }
}

#[test]
fn markdown_headings_follow_the_ones_before() {
    let markdown = format!("{} C\\n\\nText\\n\\n{} D\\n\\nText", "#".repeat(3), "#".repeat(5));
    let doc = format!(
        r#"{{"title": "T", "language": "en", "content": [{{"heading": "A", "level": 1}}, {{"heading": "B", "level": 2}}, {{"markdown": "{markdown}"}}, {{"heading": "E", "level": 4}}]}}"#
    );
    let doc = doc.as_str();
    let tags = headings(&pdf(doc).unwrap());
    assert_eq!(tags[0], "H1");
    for w in tags.windows(2) {
        let (a, b) = (w[0][1..].parse::<u8>().unwrap(), w[1][1..].parse::<u8>().unwrap());
        assert!(b <= a + 1, "{tags:?}");
    }
}

#[test]
fn language_tags_are_well_formed() {
    for good in ["en", "en-US", "zh-Hant-TW", "sr-Latn", "de-CH-1996"] {
        let doc = format!(
            r#"{{"title": "T", "language": "{good}", "content": [{{"paragraph": [{{"text": "x", "language": "{good}"}}]}}]}}"#
        );
        pdf(&doc).unwrap_or_else(|e| panic!("{good}: {e}"));
    }
    for bad in ["e", "en-", "en_US", "en-US😀", "english-United", "en US", "-en", "en--US", "x-klingon"] {
        let doc = format!(r#"{{"title": "T", "language": "{bad}", "content": [{{"paragraph": "x"}}]}}"#);
        let e = pdf(&doc).expect_err(bad);
        assert!(e.contains("is not a language tag"), "{bad}: {e}");
        let doc = format!(
            r#"{{"title": "T", "language": "en", "content": [{{"paragraph": [{{"text": "x", "language": "{bad}"}}]}}]}}"#
        );
        pdf(&doc).expect_err(bad);
    }
}

#[test]
fn a_distance_before_the_start_is_corrupt() {
    // A block of fixed codes whose first code is a length and distance:
    // nothing is there yet to copy
    let raw = [0x23, 0x00, 0x00, 0x00, 0x00, 0x01];
    let mut out = Vec::new();
    assert!(matches!(inflate_raw(&raw, 1 << 20, &mut out), Outcome::Error(FlateError::Corrupt(_))));
    assert!(zlib_inflate(&[0x78, 0x9c, 0x23, 0x00, 0x00, 0x00, 0x00, 0x01], 1 << 20, &|| "too long".into()).is_err());
    // Data that is right still inflates, to its end and no further
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&b"abcabcabc".repeat(1000), 6);
    let mut tail = z.clone();
    tail.extend_from_slice(b"after");
    assert_eq!(zlib_inflate(&tail, 9000, &|| "too long".into()).unwrap(), b"abcabcabc".repeat(1000));
    assert_eq!(zlib_inflate(&z, 8999, &|| "too long".into()).unwrap_err().message, "too long");
    let mut out = Vec::new();
    assert_eq!(inflate_raw(&tail[2..], usize::MAX, &mut out), Outcome::End(z.len() - 6));
}

/// The samples of an image read: its stream inflated, and its PNG
/// predictors undone when it is embedded with them (decode_colors)
fn samples(d: &pdfjet::image::ImageData) -> Vec<u8> {
    let data = miniz_oxide::inflate::decompress_to_vec_zlib(&d.stream).unwrap();
    if d.decode_colors == 0 {
        return data;
    }
    let bits = d.decode_colors as usize * d.bits_per_component as usize;
    let bpr = (d.pixel_width as usize * bits).div_ceil(8);
    let bpp = (bits / 8).max(1);
    let mut out: Vec<u8> = Vec::new();
    let mut prior = vec![0u8; bpr];
    for row in data.chunks(bpr + 1) {
        let (filter, mut line) = (row[0], row[1..].to_vec());
        for i in 0..bpr {
            let a = if i >= bpp { line[i - bpp] as i32 } else { 0 };
            let (b, c) = (prior[i] as i32, if i >= bpp { prior[i - bpp] as i32 } else { 0 });
            let add = match filter {
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => 0,
            };
            line[i] = line[i].wrapping_add(add as u8);
        }
        out.extend_from_slice(&line);
        prior = line;
    }
    out
}

fn image(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testdata/images").join(name)).unwrap()
}

#[test]
fn interlaced_pngs_read_as_the_plain_ones() {
    for name in ["rgb8", "gray2", "paltrns", "rgba16", "oddg5x7", "odd13x1"] {
        let plain = pdfjet::image::read_image(&image(&format!("plain-{name}.png"))).unwrap();
        let inter =
            pdfjet::image::read_image(&image(&format!("inter-{name}.png"))).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            (inter.pixel_width, inter.pixel_height, inter.color_space),
            (plain.pixel_width, plain.pixel_height, plain.color_space),
            "{name}"
        );
        assert_eq!(inter.palette, plain.palette, "{name}: palette");
        assert!(samples(&inter) == samples(&plain), "{name}: the samples differ");
        let alpha = |d: &pdfjet::image::ImageData| {
            d.alpha.as_ref().map(|a| miniz_oxide::inflate::decompress_to_vec_zlib(a).unwrap())
        };
        assert!(alpha(&inter) == alpha(&plain), "{name}: the alpha differs");
    }
}

/// A PNG of the IHDR's numbers and the IDAT's data, its chunks' CRCs right
fn png_of(ihdr: [u32; 2], depth_color_interlace: [u8; 3], idat: &[u8]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        png.extend_from_slice(&pdfjet::bytes::crc32(&png[start..]).to_be_bytes());
    };
    let [d, c, i] = depth_color_interlace;
    let mut header = [ihdr[0].to_be_bytes(), ihdr[1].to_be_bytes()].concat();
    header.extend_from_slice(&[d, c, 0, 0, i]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", idat);
    chunk(b"IEND", b"");
    png
}

/// Found beside fuzz/image_png, past its inputs of 64 KB: an interlaced PNG
/// of 8000 by 8000 pixels, 190 KB of
/// zeros compressed, took more than 300 MB, its passes and the whole image
/// held at once; one of more than 64 MB of image data is refused
#[test]
fn a_large_interlaced_png_refused() {
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&[0; 64], 9);
    let large = png_of([8000, 8000], [8, 2, 1], &idat);
    let e = pdfjet::image::read_image(&large).err().expect("refused");
    assert_eq!(e, "The interlaced PNG image is larger than 67108864 bytes: save it without interlacing.");
    // Up to the limit, read: 4700 by 4700 RGB is 66,274,700 bytes
    let fits = png_of([4700, 4700], [8, 2, 1], &idat);
    assert_eq!(pdfjet::image::read_image(&fits).err().unwrap(), "The PNG image data is shorter than the image.");
}

#[test]
fn jpegs_cmyk_and_too_large_refused() {
    let doc = r#"{"title": "I", "language": "en", "content": [{"image": "i", "alt": "x"}]}"#;
    let with = |bytes: Vec<u8>| {
        let images = HashMap::from([("i".to_string(), bytes)]);
        write_json(doc.as_bytes(), &images, &HashMap::new(), &fonts, &HashMap::new(), PdfOptions::default()).map(joined)
    };
    let e = with(image("cmyk.jpg")).unwrap_err();
    assert!(e.starts_with("content[0]: a CMYK JPEG") && e.contains("Save the image as RGB"), "{e}");
    let mut one = image("onepx.jpg");
    with(one.clone()).unwrap();
    // The frame header's height and width: 65,535 each
    let sof = one.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    one[sof + 5..sof + 9].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    let e = with(one).unwrap_err();
    assert!(e.contains("65535 by 65535 pixels: more than the 250 million"), "{e}");
}

/// A cell's text is the marked content of the cell, its TD, an element of the
/// page it starts on: the lines on the pages after are a P of the cell there,
/// one a page, and the TD lists them after its text, or a screen reader
/// walking the tree would not find them (7 December 2026).
#[test]
fn a_cell_taller_than_a_page_lists_its_p_on_each_page_after() {
    let long: Vec<String> = (0..900).map(|i| format!("word{i}")).collect();
    let doc = format!(
        r#"{{"title": "A tall cell", "language": "en-US", "content": [{{"table": {{
            "columns": [{{"width": 3}}, {{"width": 1}}], "header": ["Text", "Beside"],
            "rows": [["First", "x"], ["{}", "beside"], ["Last", "y"]]}}}}]}}"#,
        long.join(" ")
    );
    let pdf = pdf(&doc).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    // Each P: its number, its parent's and its page's
    let mut ps: Vec<(String, String, String)> = Vec::new();
    for (at, _) in text.match_indices("<</S /P\n/P ") {
        let head = &text[..at];
        let number = head.trim_end_matches(" 0 obj\n").rsplit('\n').next().unwrap().to_string();
        let rest: Vec<&str> = text[at + 11..].split_whitespace().collect();
        ps.push((number, rest[0].to_string(), rest[4].to_string()));
    }
    assert!(ps.len() >= 2, "{} P elements: the cell is not over three pages or more", ps.len());
    assert!(ps.iter().all(|p| p.1 == ps[0].1), "the P elements of the cell have more than one parent");
    let pages: std::collections::HashSet<_> = ps.iter().map(|p| &p.2).collect();
    assert_eq!(pages.len(), ps.len(), "two P elements of the cell on one page");
    let cell = &text[text.find(&format!("\n{} 0 obj\n<</S /TD\n", ps[0].1)).expect("the parent is not a TD")..];
    let k = &cell[cell.find("/K [").unwrap()..cell.find("]\n").unwrap()];
    let listed: String = ps.iter().map(|p| format!(" {} 0 R", p.0)).collect();
    assert!(k.ends_with(&listed), "the TD does not list its P elements after its text: {k}");
}
