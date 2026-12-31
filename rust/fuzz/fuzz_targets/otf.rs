#![no_main]

//! The bytes as an OpenType or TrueType font read by OpenTypeFont::new, and
//! the ligatures of its GSUB table, ligature::Ligatures::read; and its CFF
//! table, found by the table directory, subset by cff_subset::subset_cff.

use libfuzzer_sys::fuzz_target;

/// The CFF table of the font, as its table directory places it
fn cff_of(font: &[u8]) -> Option<&[u8]> {
    let u16_at = |at: usize| font.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let u32_at = |at: usize| font.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    for i in 0..u16_at(4)? {
        let entry = 12 + 16 * i;
        if font.get(entry..entry + 4)? == b"CFF " {
            let (offset, length) = (u32_at(entry + 8)?, u32_at(entry + 12)?);
            return font.get(offset..offset.checked_add(length)?);
        }
    }
    None
}

fuzz_target!(|data: &[u8]| {
    if let Ok(otf) = pdfjet::otf::OpenTypeFont::new(data)
        && let Some(gsub) = otf.gsub
    {
        let ligatures = pdfjet::ligature::Ligatures::read(data, gsub.offset, gsub.length, otf.num_glyphs);
        let _ = ligatures.is_ligature(1);
    }
    let cff = cff_of(data).unwrap_or(data);
    let _ = pdfjet::cff_subset::subset_cff(cff, None);
    let used: Vec<u8> = (0..64u8).map(|i| u8::from(i % 3 != 1)).collect();
    let _ = pdfjet::cff_subset::subset_cff(cff, Some(&used));
});
