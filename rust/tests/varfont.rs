//! Instances of variable fonts (varfont.rs, varcff2.rs): the same bytes as
//! Go's InstanceFont, whose instances match fontTools'; the metrics, names
//! and tables of an instance; a PDF drawn with two; what is refused; and the
//! instances a VariableFont keeps. Of a variable .ttf, and of a variable
//! .otf of CFF2 outlines.

use pdfjet::flow::write_json;
use pdfjet::pdf::{PdfOptions, joined};
use pdfjet::varfont::{FontAxis, VariableFont, instance_font};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;

/// IBM Plex Sans, Google Fonts' variable .ttf, wght 100 to 700, wdth 75 to
/// 100, with avar, MVAR and GPOS variations (SIL Open Font License 1.1)
fn variable_font() -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join("testdata/fonts/IBMPlexSansVariable/IBMPlexSans-Variable.ttf")).unwrap()
}

fn instance(axes: &[(&str, f32)]) -> Vec<u8> {
    instance_font(&variable_font(), axes).unwrap()
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// The table of the tag in a font
fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16::from_be_bytes([font[4], font[5]]) as usize;
    (0..count).map(|i| &font[12 + 16 * i..28 + 16 * i]).find(|r| &r[..4] == tag).map(|r| {
        let offset = u32::from_be_bytes(r[8..12].try_into().unwrap()) as usize;
        let length = u32::from_be_bytes(r[12..16].try_into().unwrap()) as usize;
        &font[offset..offset + length]
    })
}

fn u16_at(t: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([t[at], t[at + 1]])
}

/// The font's PostScript name, of Windows in English
fn post_script_name(font: &[u8]) -> String {
    let name = table(font, b"name").unwrap();
    let storage = u16_at(name, 4) as usize;
    for i in 0..u16_at(name, 2) as usize {
        let r = 6 + 12 * i;
        if u16_at(name, r) == 3 && u16_at(name, r + 6) == 6 {
            let (length, offset) = (u16_at(name, r + 8) as usize, u16_at(name, r + 10) as usize);
            let text = &name[storage + offset..storage + offset + length];
            let units: Vec<u16> = text.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            return String::from_utf16(&units).unwrap();
        }
    }
    String::new()
}

#[test]
fn the_bytes_of_go() {
    // FNV-1a of Go's instances, of the same font and values; at wght 100 the font's rvrn
    // swaps the fraction slash and the naira and won signs
    for (axes, hash, size) in [
        (&[("wght", 350.0)][..], 0x2c0b8f855c019283u64, 320492),
        (&[("wght", 550.0), ("wdth", 87.5)][..], 0x2d1d3dec195f5b08, 320396),
        (&[("wght", 100.0)][..], 0x109469223de26d02, 331780),
        (&[][..], 0x6a6f289795f7ae43, 320484),
    ] {
        let font = instance(axes);
        assert_eq!((fnv(&font), font.len()), (hash, size), "{axes:?}");
    }
}

#[test]
fn a_value_outside_the_axis_is_its_nearest_end() {
    assert!(instance(&[("wght", 50.0)]) == instance(&[("wght", 100.0)]));
}

#[test]
fn the_metrics_of_mvar_and_the_classes() {
    let light = instance(&[("wght", 350.0)]);
    let os2 = table(&light, b"OS/2").unwrap();
    assert_eq!(u16_at(os2, 4), 350, "usWeightClass");
    assert_eq!(u16_at(os2, 86), 514, "sxHeight, 516 at the default");
    let narrow = instance(&[("wdth", 87.5)]);
    assert_eq!(u16_at(table(&narrow, b"OS/2").unwrap(), 6), 4, "usWidthClass");
}

#[test]
fn the_variations_and_the_hinting_left_out() {
    let font = instance(&[("wght", 350.0)]);
    for tag in [b"fvar", b"gvar", b"avar", b"HVAR", b"MVAR", b"STAT", b"cvar", b"fpgm", b"prep", b"cvt ", b"gasp"] {
        assert!(table(&font, tag).is_none(), "{}", String::from_utf8_lossy(tag));
    }
}

#[test]
fn the_post_script_name() {
    for (axes, name) in [
        (&[("wght", 350.0)][..], "IBMPlexSansRoman_350wght"),
        (&[("wght", 550.0), ("wdth", 87.5)][..], "IBMPlexSansRoman_550wght_87.5wdth"),
        (&[("wght", 700.0)][..], "IBMPlexSans-Bold"), // A named instance
        (&[][..], "IBMPlexSans-Regular"),
    ] {
        assert_eq!(post_script_name(&instance(axes)), name);
    }
}

#[test]
fn two_instances_draw_text_in_a_pdf() {
    let doc = r#"{"title": "Weights", "language": "en-US", "content": [
        {"paragraph": "Weight 350, a little lighter", "font": "light"},
        {"paragraph": "Weight 600, semibold", "font": "semibold"}]}"#;
    let mut user_fonts: HashMap<String, Arc<[u8]>> = HashMap::new();
    user_fonts.insert("light".into(), instance(&[("wght", 350.0)]).into());
    user_fonts.insert("semibold".into(), instance(&[("wght", 600.0)]).into());
    let fonts = |name: &str| -> Result<Arc<[u8]>, String> {
        let family = name.split('-').next().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
    };
    let none = HashMap::new();
    let options = PdfOptions { compression: false, ..PdfOptions::default() };
    let pdf = joined(write_json(doc.as_bytes(), &none, &none, &fonts, &user_fonts, options).unwrap());
    let text = String::from_utf8_lossy(&pdf);
    for name in ["+IBMPlexSansRoman_350wght", "+IBMPlexSans-SemiBold"] {
        assert!(text.contains(name), "no font {name} in the PDF");
    }
}

#[test]
fn refusals() {
    let font = variable_font();
    let err = instance_font(&font, &[("wdht", 90.0)]).unwrap_err();
    assert!(err.contains("no axis wdht: its axes are wght, wdth"), "{err}");
    let err = instance_font(&font, &[("wght", f32::NAN)]).unwrap_err();
    assert!(err.contains("not a number"), "{err}");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let static_font = std::fs::read(root.join("fonts/IBMPlexSans/IBMPlexSans-Regular.otf")).unwrap();
    let err = instance_font(&static_font, &[("wght", 350.0)]).unwrap_err();
    assert!(err.contains("not a variable font: it has no fvar table"), "{err}");
    assert!(instance_font(b"not a font", &[]).is_err());
    let err = instance_font(&font[..30000], &[]).unwrap_err();
    assert!(err.contains("Invalid variable font"), "{err}");
}

#[test]
fn a_composite_glyph_in_itself_refused() {
    let mut font = variable_font();
    let (loca, glyf) = {
        let at = |tag: &[u8; 4]| table(&font, tag).unwrap().as_ptr() as usize - font.as_ptr() as usize;
        (at(b"loca"), at(b"glyf"))
    };
    let mut gid = 0;
    loop {
        let start = glyf + 2 * u16_at(&font, loca + 2 * gid) as usize;
        let end = glyf + 2 * u16_at(&font, loca + 2 * gid + 2) as usize;
        if end > start && (u16_at(&font, start) as i16) < 0 {
            font[start + 12..start + 14].copy_from_slice(&(gid as u16).to_be_bytes()); // Its first component: itself
            break;
        }
        gid += 1;
    }
    let err = instance_font(&font, &[]).unwrap_err();
    assert!(err.contains("nested too deep, or in a loop"), "glyph {gid}: {err}");
}

#[test]
fn any_bytes_refused_or_made_never_a_panic() {
    // Bytes of the font changed here and there, as a fuzzer would: each an
    // instance or an error
    let font = variable_font();
    let mut seed = 0x9e3779b97f4a7c15u64;
    for _ in 0..200 {
        let mut bad = font.clone();
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let at = (seed % bad.len() as u64) as usize;
            bad[at] = (seed >> 32) as u8;
        }
        let _ = instance_font(&bad, &[("wght", 350.0)]);
    }
}

#[test]
fn a_variable_font_makes_the_same_instances() {
    let vf = VariableFont::new(&variable_font()).unwrap();
    for axes in [&[("wght", 350.0)][..], &[("wght", 550.0), ("wdth", 87.5)][..], &[][..]] {
        assert!(*vf.instance(axes).unwrap() == *instance(axes), "{axes:?}");
    }
}

#[test]
fn an_instance_kept_for_repeated_use() {
    let vf = VariableFont::new(&variable_font()).unwrap();
    let first = vf.instance(&[("wght", 350.0)]).unwrap();
    assert!(Arc::ptr_eq(&first, &vf.instance(&[("wght", 350.0)]).unwrap()));
    // By the value in the axis's range: 50 is 100
    let thin = vf.instance(&[("wght", 100.0)]).unwrap();
    assert!(Arc::ptr_eq(&thin, &vf.instance(&[("wght", 50.0)]).unwrap()));
    assert!(!Arc::ptr_eq(&first, &thin));
}

#[test]
fn four_megabytes_kept_the_ones_used_last() {
    let vf = VariableFont::new(&variable_font()).unwrap();
    let thin = vf.instance(&[("wght", 100.0)]).unwrap();
    for i in 0..20 {
        vf.instance(&[("wght", 130.0 + 30.0 * i as f32)]).unwrap();
        vf.instance(&[("wght", 100.0)]).unwrap(); // Used, so kept
    }
    assert!(vf.cached_bytes() <= 4 << 20 && vf.cached_bytes() >= 10 * 320_000, "{}", vf.cached_bytes());
    assert!(Arc::ptr_eq(&thin, &vf.instance(&[("wght", 100.0)]).unwrap()), "the one used last let go");
    let w130 = vf.instance(&[("wght", 130.0)]).unwrap(); // Let go long ago: made again, and kept
    assert!(vf.cached_bytes() <= 4 << 20, "{}", vf.cached_bytes());
    assert!(Arc::ptr_eq(&w130, &vf.instance(&[("wght", 130.0)]).unwrap()));
    assert!(*w130 == *instance(&[("wght", 130.0)]));
}

// set_cache_size: 0 keeps none, a smaller size lets go of the ones used
// least recently, and a size larger than 4 MB keeps more than 4 MB
#[test]
fn the_size_of_the_cache_set() {
    let vf = VariableFont::new(&variable_font()).unwrap();
    vf.instance(&[("wght", 120.0)]).unwrap();
    vf.instance(&[("wght", 140.0)]).unwrap();
    let last = vf.instance(&[("wght", 160.0)]).unwrap();
    vf.set_cache_size(last.len());
    assert_eq!(vf.cached_bytes(), last.len());
    assert!(Arc::ptr_eq(&last, &vf.instance(&[("wght", 160.0)]).unwrap()), "the one used last kept");
    vf.set_cache_size(0).instance(&[("wght", 200.0)]).unwrap();
    assert_eq!(vf.cached_bytes(), 0);
    vf.set_cache_size(64 << 20);
    for i in 0..25 {
        vf.instance(&[("wght", 100.0 + 25.0 * i as f32)]).unwrap();
    }
    assert!(vf.cached_bytes() > 4 << 20, "{}", vf.cached_bytes());
}

#[test]
fn many_threads_one_variable_font() {
    let vf = Arc::new(VariableFont::new(&variable_font()).unwrap());
    let threads: Vec<_> = (0..8)
        .map(|i| {
            let vf = vf.clone();
            std::thread::spawn(move || vf.instance(&[("wght", 300.0 + 50.0 * (i % 3) as f32)]).unwrap())
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        let got = t.join().unwrap();
        assert!(*got == *instance(&[("wght", 300.0 + 50.0 * (i % 3) as f32)]));
    }
}

#[test]
fn the_axes() {
    let vf = VariableFont::new(&variable_font()).unwrap();
    let axis = |tag: &str, min, default, max| FontAxis { tag: tag.into(), min, default, max };
    assert_eq!(vf.axes(), [axis("wght", 100.0, 400.0, 700.0), axis("wdth", 75.0, 100.0, 100.0)]);
    assert!(VariableFont::new(b"not a font").is_err());
    let err = vf.instance(&[("opsz", 12.0)]).err().unwrap();
    assert!(err.contains("no axis opsz"), "{err}");
}

/// Source Sans 3 Italic, Adobe's variable .otf, of CFF2 outlines, of the axis
/// wght 200 to 900, with avar, HVAR, MVAR and GPOS variations (SIL Open Font
/// License 1.1)
fn cff2_font() -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join("testdata/fonts/SourceSans3VF/SourceSans3VF-Italic.otf")).unwrap()
}

fn cff2_instance(weight: f32) -> Vec<u8> {
    instance_font(&cff2_font(), &[("wght", weight)]).unwrap()
}

#[test]
fn the_bytes_of_go_of_a_variable_otf() {
    // The SHA-256 of Go's instances, whose every outline has the operators
    // of fontTools 4.69's at the same coordinates and points no more than
    // 0.5 from its, and whose every advance width is its
    for (weight, sha256) in [
        (200.0, "2edbf06af5aeb46ae2ff465b8955be4d4c69175e4e0bea46599b1a16d7f29b40"),
        (250.0, "9624e0a2c1fd90a300292ed89cddce1a4b6f5ee5dd0838e8307f68c3440bfdbb"),
        (650.0, "a18aaef67f4fb45aaaebf136aaa9f06f1c38dcc7da46f1dacb0f53fcf1e185e7"),
        (900.0, "82662e09073b6ebb337eb48d6777cf04bfc2f8af85a1f2501a7f6d6316491d27"),
    ] {
        let sum: String = Sha256::digest(cff2_instance(weight)).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(sum, sha256, "wght {weight}");
    }
}

#[test]
fn the_tables_of_an_instance_of_a_variable_otf() {
    let font = cff2_instance(650.0);
    for tag in [b"CFF ", b"head", b"hhea", b"hmtx", b"maxp", b"cmap", b"name", b"OS/2", b"post", b"GPOS"] {
        assert!(table(&font, tag).is_some(), "no {}", String::from_utf8_lossy(tag));
    }
    for tag in [b"CFF2", b"fvar", b"avar", b"HVAR", b"MVAR", b"STAT", b"BASE"] {
        assert!(table(&font, tag).is_none(), "{}", String::from_utf8_lossy(tag));
    }
    assert_eq!(&font[..4], b"OTTO", "the sfnt version of CFF outlines");
    assert_eq!(post_script_name(&font), "SourceSans3Italic_650wght");
    // A CID-keyed CFF, the PostScript name in its Name INDEX
    let cff = table(&font, b"CFF ").unwrap();
    assert_eq!(&cff[..4], &[1, 0, 4, 4]);
    assert!(cff[..64].windows(25).any(|w| w == b"SourceSans3Italic_650wght"), "no name in the CFF table");
    assert_eq!(u16_at(table(&font, b"head").unwrap(), 50), 0, "indexToLocFormat, of no loca table");
    assert_eq!(u16_at(table(&font, b"OS/2").unwrap(), 4), 650, "usWeightClass");
}

#[test]
fn two_instances_of_a_variable_otf_draw_text_in_a_pdf() {
    let vf = VariableFont::new(&cff2_font()).unwrap();
    assert_eq!(vf.axes(), [FontAxis { tag: "wght".into(), min: 200.0, default: 200.0, max: 900.0 }]);
    let doc = r#"{"title": "Weights", "language": "en-US", "content": [
        {"paragraph": "Hamburgefonstiv", "font": "light"},
        {"paragraph": "Hamburgefonstiv", "font": "bold"}]}"#;
    let mut user_fonts: HashMap<String, Arc<[u8]>> = HashMap::new();
    let (light, bold) = (vf.instance(&[("wght", 300.0)]).unwrap(), vf.instance(&[("wght", 650.0)]).unwrap());
    assert!(*light == *cff2_instance(300.0) && *bold == *cff2_instance(650.0), "a VariableFont's instances");
    user_fonts.insert("light".into(), light.clone());
    user_fonts.insert("bold".into(), bold.clone());
    let fonts = |name: &str| -> Result<Arc<[u8]>, String> {
        let family = name.split('-').next().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
    };
    let none = HashMap::new();
    let options = PdfOptions { compression: false, ..PdfOptions::default() };
    let pdf = joined(write_json(doc.as_bytes(), &none, &none, &fonts, &user_fonts, options).unwrap());
    let text = String::from_utf8_lossy(&pdf);
    // 300 is the named instance Light, of the name the font gives it
    for name in ["+SourceSans3VF-LightItalic", "+SourceSans3Italic_650wght", "/FontFile3"] {
        assert!(text.contains(name), "no {name} in the PDF");
    }
    let widths = |font: &[u8]| table(font, b"hmtx").unwrap().chunks(4).map(|r| u16_at(r, 0) as u64).sum::<u64>();
    assert!(widths(&light) < widths(&bold), "the light instance is not narrower than the bold one");
}

#[test]
fn a_variable_otf_refused() {
    let font = cff2_font();
    let err = instance_font(&font, &[("wdth", 90.0)]).unwrap_err();
    assert!(err.contains("no axis wdth: its axes are wght"), "{err}");
    // The CFF2 table cut short: the tables are where they were, its length
    // in the directory the bytes it still has
    let cff2 = table(&font, b"CFF2").unwrap().len();
    let err = instance_font(&font[..font.len() - cff2 / 2], &[]).unwrap_err();
    assert!(err.contains("Invalid variable font"), "{err}");
    // Loaded as an ordinary font, a variable .otf names the way it is loaded
    let doc = r#"{"title": "A", "language": "en-US", "content": [{"paragraph": "A", "font": "vf"}]}"#;
    let mut user_fonts: HashMap<String, Arc<[u8]>> = HashMap::new();
    user_fonts.insert("vf".into(), font.into());
    let fonts = |_: &str| -> Result<Arc<[u8]>, String> { Err("no font".into()) };
    let none = HashMap::new();
    let err = write_json(doc.as_bytes(), &none, &none, &fonts, &user_fonts, PdfOptions::default()).err().unwrap();
    assert!(err.contains("a variable .otf, of CFF2 outlines, is loaded with VariableFont"), "{err}");
}

#[test]
fn any_bytes_of_a_variable_otf_refused_or_made_never_a_panic() {
    // Bytes of the CFF2 and HVAR tables changed here and there, as a fuzzer
    // would: each an instance or an error. Go's 1,000 copies so changed
    // make the same instances and the same errors
    let font = cff2_font();
    let tables = [table(&font, b"CFF2").unwrap(), table(&font, b"HVAR").unwrap()]
        .map(|t| (t.as_ptr() as usize - font.as_ptr() as usize, t.len()));
    let mut seed = 0x9e3779b97f4a7c15u64;
    for i in 0..200 {
        let mut bad = font.clone();
        for _ in 0..1 + i % 8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let (start, len) = tables[(seed >> 40) as usize % 2];
            bad[start + (seed % len as u64) as usize] = (seed >> 32) as u8;
        }
        let _ = instance_font(&bad, &[("wght", 450.5)]);
    }
}

/// A CFF2 table of the glyphs, each calling the one global subroutine,
/// which draws the lines: its Top DICT, its global subroutine, its
/// CharStrings and one Font DICT of an empty Private DICT
fn cff2_of_one_subroutine(glyphs: usize, lines: usize) -> Vec<u8> {
    let int = |v: usize| [29, (v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    let index = |objects: &[&[u8]]| {
        let mut b = (objects.len() as u32).to_be_bytes().to_vec();
        b.push(4);
        let mut offset = 1;
        b.extend((offset as u32).to_be_bytes());
        for o in objects {
            offset += o.len();
            b.extend((offset as u32).to_be_bytes());
        }
        b.extend(objects.concat());
        b
    };
    let subr: Vec<u8> = [140, 140, 5].repeat(lines); // 1 1 rlineto
    let global_subrs = index(&[&subr]);
    let char_strings = index(&vec![&[32u8, 29][..]; glyphs]); // -107 callgsubr
    let fd_array = index(&[&[139, 139, 18]]); // A Private DICT of 0 bytes at 0
    let char_strings_at = 5 + 13 + global_subrs.len();
    let fd_array_at = char_strings_at + char_strings.len();
    let mut top = int(char_strings_at).to_vec();
    top.push(17);
    top.extend(int(fd_array_at));
    top.extend([12, 36]);
    let mut t = vec![2, 0, 5, 0, top.len() as u8];
    t.extend([top, global_subrs, char_strings, fd_array].concat());
    t
}

/// The font with its CFF2 table replaced by the one given, put at its end
fn with_cff2(font: &[u8], cff2: &[u8]) -> Vec<u8> {
    let mut out = font.to_vec();
    out.resize(out.len().next_multiple_of(4), 0);
    let count = u16_at(font, 4) as usize;
    let r = 12 + 16 * (0..count).find(|&i| &font[12 + 16 * i..16 + 16 * i] == b"CFF2").unwrap();
    let record = [(out.len() as u32).to_be_bytes(), (cff2.len() as u32).to_be_bytes()].concat();
    out[r + 8..r + 16].copy_from_slice(&record);
    out.extend_from_slice(cff2);
    out
}

#[test]
fn the_work_of_a_whole_variable_otf_limited() {
    // Each glyph of Source Sans 3 Italic calling a subroutine of 2,000 lines:
    // 4,001 units of work each, well within the limits of a glyph, but some
    // 7.6 million in all, past the 16 for each byte of the table and the
    // 16 x 65,536 more. Go refuses it in the same words
    let font = cff2_font();
    let glyphs = u16_at(table(&font, b"maxp").unwrap(), 4) as usize;
    let err = instance_font(&with_cff2(&font, &cff2_of_one_subroutine(glyphs, 2000)), &[]).unwrap_err();
    assert!(err.contains("a CFF2 table of more work than its size can hold"), "{err}");
    // Of 20 lines, the font is made
    let made = instance_font(&with_cff2(&font, &cff2_of_one_subroutine(glyphs, 20)), &[("wght", 350.0)]).unwrap();
    assert!(table(&made, b"CFF ").is_some());
}
