//! The embedded fonts, written at Complete: each a subset of the glyphs
//! drawn, the CFF table of a .otf as FontFile3, a TrueType font as FontFile2
//! with its CIDToGIDMap, with its descriptor, CID font, widths and ToUnicode
//! map, always in the same order, so that the same input gives the same
//! bytes.

use crate::cff_subset::subset_cff;
use crate::font::{Font, f, fold_checksum, letters_of};
use crate::pdf::{Pdf, deflate};

pub fn add_embedded_fonts(pdf: &mut Pdf) -> Result<(), String> {
    for i in 0..pdf.fonts.len() {
        // A font of a face before it is that font's object, written once
        if pdf.fonts[..i].iter().any(|o| o.obj_number == pdf.fonts[i].obj_number) {
            continue;
        }
        let (base_font, kept) = embed_font_program(pdf, i)?;
        add_font_descriptor_object(pdf, i, &base_font);
        add_cid_font_dictionary_object(pdf, i, &base_font, kept.as_deref());
        add_to_unicode_cmap_object(pdf, i, kept.as_deref());
        let font = &pdf.fonts[i];
        let c = &mut pdf.core;
        c.begin_reserved_obj(font.obj_number);
        c.s(&format!(
            "<<\n/Type /Font\n/Subtype /Type0\n/BaseFont /{base_font}\n/Encoding /Identity-H\n/DescendantFonts [{} 0 R]\n/ToUnicode {} 0 R\n>>\n",
            font.cid_font_dict_obj_number, font.to_unicode_cmap_obj_number
        ));
        c.end_obj();
    }
    Ok(())
}

fn same_font(a: &Font, b: &Font) -> bool {
    a.name == b.name && a.checksum == b.checksum
}

fn embed_font_program(pdf: &mut Pdf, i: usize) -> Result<(String, Option<Vec<bool>>), String> {
    for o in 0..i {
        if pdf.fonts[o].file_obj_number != 0 && same_font(&pdf.fonts[o], &pdf.fonts[i]) {
            let (n, b) = (pdf.fonts[o].file_obj_number, pdf.fonts[o].base_font.clone());
            pdf.fonts[i].file_obj_number = n;
            pdf.fonts[i].base_font = b.clone();
            return Ok((b, None));
        }
    }
    let font = &pdf.fonts[i];
    let program = font.program.borrow();
    let cff = program.cff;
    let mut kept = None;
    let mut name = font.name.clone();
    // A subset, unless the font forbids it, or else the program whole, a
    // CFF table written again for the identity charset of a CID-keyed font,
    // or as it is when it cannot be
    let subset = if program.forbidden {
        None
    } else if cff {
        subset_cff(program.cff(), Some(&program.used))?
    } else {
        subset_true_type(&program.font, &program.used)
    };
    // The program's bytes copied only when they are written again, not
    // the whole font each time (a font of megabytes, for its subset)
    let written = match subset {
        Some((d, k)) => {
            name = format!("{}+{}", subset_tag(font.checksum, &k), font.name);
            kept = Some(k);
            Some(d)
        }
        None if cff => subset_cff(program.cff(), None)?.map(|(d, _)| d),
        None => None,
    };
    let data: &[u8] = match &written {
        Some(d) => d,
        None if cff => program.cff(),
        None => &program.font,
    };
    let data_length = data.len();
    let compressed = deflate(data);
    drop(written);
    drop(program);
    let info = font.info.clone();
    pdf.fonts[i].base_font = name.clone();
    let metadata = pdf.add_metadata_object(&info, true);
    let c = &mut pdf.core;
    let compressed = c.crypt_owned(compressed);
    c.new_obj();
    let head = if cff {
        "/Subtype /CIDFontType0C\n/Filter /FlateDecode\n".to_string()
    } else {
        format!("/Filter /FlateDecode\n/Length1 {data_length}\n")
    };
    c.s(&format!("<<\n{head}/Metadata {metadata} 0 R\n/Length {}\n>>\nstream\n", compressed.len()));
    c.bytes_owned(compressed);
    c.s("\nendstream\n");
    c.end_obj();
    pdf.fonts[i].file_obj_number = pdf.core.obj_number();
    Ok((name, kept))
}

fn subset_tag(checksum: u64, kept: &[bool]) -> String {
    let mut hash = checksum;
    for (gid, &k) in kept.iter().enumerate() {
        if k {
            hash = fold_checksum(hash, gid as i64);
        }
    }
    let mut tag = String::new();
    for _ in 0..6 {
        tag.push((b'A' + (hash % 26) as u8) as char);
        hash /= 26;
    }
    tag
}

fn to_glyph_space(value: f64, units_per_em: f64) -> i64 {
    let rounded = ((2000.0 * value.abs() + units_per_em) / (2.0 * units_per_em)).trunc() as i64;
    if value < 0.0 { -rounded } else { rounded }
}

fn italic_angle_of(angle: i32) -> String {
    let magnitude = (angle as i64).abs();
    let rounded = (200 * magnitude + 65536) / (2 * 65536);
    let mut text = (rounded / 100).to_string();
    if rounded % 100 != 0 {
        let frac = format!("{:02}", rounded % 100);
        text += ".";
        text += frac.strip_suffix('0').unwrap_or(&frac);
    }
    if angle < 0 && rounded != 0 { format!("-{text}") } else { text }
}

fn add_font_descriptor_object(pdf: &mut Pdf, i: usize, font_name: &str) {
    for o in 0..pdf.fonts.len() {
        if pdf.fonts[o].font_descriptor_obj_number != 0 && same_font(&pdf.fonts[o], &pdf.fonts[i]) {
            pdf.fonts[i].font_descriptor_obj_number = pdf.fonts[o].font_descriptor_obj_number;
            return;
        }
    }
    let font = &pdf.fonts[i];
    let u = font.units_per_em;
    let g = |v: f64| to_glyph_space(v, u);
    let text = format!(
        "<<\n/Type /FontDescriptor\n/FontName /{font_name}\n/{} {} 0 R\n/Flags {}\n/FontBBox [{} {} {} {}]\n/Ascent {}\n/Descent {}\n/ItalicAngle {}\n/CapHeight {}\n/StemV 79\n>>\n",
        if font.cff { "FontFile3" } else { "FontFile2" },
        font.file_obj_number,
        if font.italic_angle != 0 { 32 | 64 } else { 32 },
        g(font.bbox[0] as f64),
        g(font.bbox[1] as f64),
        g(font.bbox[2] as f64),
        g(font.bbox[3] as f64),
        g(font.font_ascent),
        g(font.font_descent),
        italic_angle_of(font.italic_angle),
        g(font.cap_height as f64)
    );
    let c = &mut pdf.core;
    c.new_obj();
    c.s(&text);
    c.end_obj();
    pdf.fonts[i].font_descriptor_obj_number = pdf.core.obj_number();
}

/// Math.round of JavaScript: halves up
fn js_round(x: f64) -> i64 {
    let r = x.floor();
    (if x - r >= 0.5 { r + 1.0 } else { r }) as i64
}

fn width_of(font: &Font, width: f64) -> i64 {
    js_round(f(f(1000.0 / font.units_per_em) * width))
}

fn add_cid_font_dictionary_object(pdf: &mut Pdf, i: usize, base_font: &str, kept: Option<&[bool]>) {
    for o in 0..pdf.fonts.len() {
        if pdf.fonts[o].cid_font_dict_obj_number != 0 && same_font(&pdf.fonts[o], &pdf.fonts[i]) {
            pdf.fonts[i].cid_font_dict_obj_number = pdf.fonts[o].cid_font_dict_obj_number;
            return;
        }
    }
    // The map of a TrueType subset, whose glyphs are numbered again, from
    // the CIDs, their numbers in the whole font, to their numbers in the
    // subset; a whole font is mapped by /Identity
    let mut cid_to_gid_map = "/Identity".to_string();
    if !pdf.fonts[i].cff
        && let Some(kept) = kept
    {
        let c = &mut pdf.core;
        let compressed = c.crypt_owned(deflate(&cid_to_gid_map_of(kept)));
        c.new_obj();
        c.s(&format!("<<\n/Filter /FlateDecode\n/Length {}\n>>\nstream\n", compressed.len()));
        c.bytes_owned(compressed);
        c.s("\nendstream\n");
        c.end_obj();
        cid_to_gid_map = format!("{} 0 R", pdf.core.obj_number());
    }
    let font = &pdf.fonts[i];
    let text = format!(
        "<<\n/Type /Font\n/Subtype /{}\n/BaseFont /{base_font}\n/CIDSystemInfo <</Registry <41646f6265> /Ordering <4964656e74697479> /Supplement 0>>\n/FontDescriptor {} 0 R\n/DW {}\n/W {}\n/CIDToGIDMap {cid_to_gid_map}\n>>\n",
        if font.cff { "CIDFontType0" } else { "CIDFontType2" },
        font.font_descriptor_obj_number,
        width_of(font, *font.advance_width.last().unwrap() as f64),
        widths_array(font, kept)
    );
    let c = &mut pdf.core;
    c.new_obj();
    c.s(&text);
    c.end_obj();
    pdf.fonts[i].cid_font_dict_obj_number = pdf.core.obj_number();
}

fn widths_array(font: &Font, kept: Option<&[bool]>) -> String {
    let widths = &font.advance_width;
    let Some(kept) = kept else {
        let all: String = widths.iter().map(|&w| format!("{} ", width_of(font, w as f64))).collect();
        return format!("[0[\n{all}]]");
    };
    let mut out = String::from("[");
    let mut gid = 0;
    while gid < kept.len() && gid < widths.len() {
        if !kept[gid] {
            gid += 1;
            continue;
        }
        out += &format!("\n{gid}[");
        while gid < kept.len() && gid < widths.len() && kept[gid] {
            out += &format!("{} ", width_of(font, widths[gid] as f64));
            gid += 1;
        }
        out += "]";
        gid += 1;
    }
    out + "]"
}

fn add_to_unicode_cmap_object(pdf: &mut Pdf, i: usize, kept: Option<&[bool]>) {
    for o in 0..pdf.fonts.len() {
        if pdf.fonts[o].to_unicode_cmap_obj_number != 0 && same_font(&pdf.fonts[o], &pdf.fonts[i]) {
            pdf.fonts[i].to_unicode_cmap_obj_number = pdf.fonts[o].to_unicode_cmap_obj_number;
            return;
        }
    }
    let data = to_unicode_cmap(&pdf.fonts[i], kept);
    let c = &mut pdf.core;
    let compressed = c.crypt_owned(deflate(data.as_bytes()));
    c.new_obj();
    c.s(&format!("<<\n/Filter /FlateDecode\n/Length {}\n>>\nstream\n", compressed.len()));
    c.bytes_owned(compressed);
    c.s("\nendstream\n");
    c.end_obj();
    pdf.fonts[i].to_unicode_cmap_obj_number = pdf.core.obj_number();
}

fn unicode_hex(c: u32) -> String {
    let mut s = String::new();
    let mut buf = [0u16; 2];
    match char::from_u32(c) {
        Some(ch) => {
            for u in ch.encode_utf16(&mut buf) {
                s += &format!("{u:04x}");
            }
        }
        None => s += &format!("{:04x}", c & 0xffff),
    }
    s
}

fn to_unicode_cmap(font: &Font, kept: Option<&[bool]>) -> String {
    let mut sb = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo <</Registry (Adobe) /Ordering (Identity) /Supplement 0>> def\n/CMapName /Adobe-Identity def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let mut list: Vec<String> = vec!["<0000> <FFFD>\n".into()];
    let write = |sb: &mut String, list: &[String]| {
        *sb += &format!("{} beginbfchar\n{}endbfchar\n", list.len(), list.concat());
    };
    let program = font.program.borrow();
    // Of each glyph, its character, and the text of a ligature's glyph
    let mut entries: Vec<(i64, usize, Option<&str>)> = Vec::new();
    // The glyphs of characters, and those of ligatures, which a font often
    // puts after all of them
    let glyphs = program.ligature_texts.keys().fold(font.unicode_of.len(), |n, &gid| n.max(gid as usize + 1));
    for gid in 1..glyphs {
        if let Some(k) = kept
            && (gid >= k.len() || !k[gid])
        {
            continue;
        }
        let mut c = font.unicode_of.get(gid).copied().unwrap_or(-1);
        let drawn = program.first_char(gid as i64);
        if drawn >= 0 {
            c = drawn;
        } else if let Some(text) = program.ligature_texts.get(&(gid as i64)) {
            // The glyph of a ligature, drawn for its letters: with no
            // character of its own, or one not drawn, as U+FB01 of fi
            entries.push((text.chars().next().map_or(0, |c| c as i64), gid, Some(text)));
            continue;
        }
        if c >= 0 {
            entries.push((c, gid, None));
        }
    }
    // By character, then by glyph on ties: the glyph of f before its ligatures
    entries.sort_by_key(|e| (e.0, e.1));
    for (c, gid, text) in entries {
        let letters = match text {
            Some(text) => text.chars().map(|c| c as u32).collect(),
            None => letters_of(c as u32).unwrap_or_else(|| vec![c as u32]),
        };
        let hex: String = letters.iter().map(|&l| unicode_hex(l)).collect();
        list.push(format!("<{:04x}> <{hex}>\n", gid & 0xffff));
        if list.len() == 100 {
            write(&mut sb, &list);
            list.clear();
        }
    }
    if !list.is_empty() {
        write(&mut sb, &list);
    }
    sb + "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend"
}

/// cidToGIDMapOf: the CIDToGIDMap of a TrueType subset (ISO 32000-1,
/// 9.7.4.2): for each CID, its glyph's number in the subset, two bytes,
/// high byte first; 0 for a glyph not kept
fn cid_to_gid_map_of(kept: &[bool]) -> Vec<u8> {
    let mut map = vec![0u8; 2 * kept.len()];
    let mut gid = 0u32;
    for (cid, &keep) in kept.iter().enumerate() {
        if keep {
            map[2 * cid] = (gid >> 8) as u8;
            map[2 * cid + 1] = gid as u8;
            gid += 1;
        }
    }
    map
}

/// The tables a TrueType subset keeps
const SUBSET_TABLES: [&[u8; 4]; 12] =
    [b"head", b"hhea", b"hmtx", b"maxp", b"loca", b"glyf", b"cvt ", b"fpgm", b"prep", b"gasp", b"OS/2", b"post"];

/// The sum of the big-endian words of the data, the last padded with zeros
fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(word));
    }
    sum
}

/// renumberComponents: the parts of the composite glyph at start named by
/// their new numbers; false when a part cannot be read or was not kept
fn renumber_components(glyf: &mut [u8], start: usize, length: usize, new_gid: &[i64]) -> bool {
    let end = start + length;
    let mut at = start + 10;
    loop {
        if at + 4 > end {
            return false;
        }
        let flags = (glyf[at] as u32) << 8 | glyf[at + 1] as u32;
        let component = (glyf[at + 2] as usize) << 8 | glyf[at + 3] as usize;
        if component >= new_gid.len() || new_gid[component] < 0 {
            return false;
        }
        glyf[at + 2] = (new_gid[component] >> 8) as u8;
        glyf[at + 3] = new_gid[component] as u8;
        at += 4;
        at += if flags & 0x0001 != 0 { 4 } else { 2 }; // ARG_1_AND_2_ARE_WORDS
        if flags & 0x0008 != 0 {
            at += 2; // WE_HAVE_A_SCALE
        } else if flags & 0x0040 != 0 {
            at += 4; // WE_HAVE_AN_X_AND_Y_SCALE
        } else if flags & 0x0080 != 0 {
            at += 8; // WE_HAVE_A_TWO_BY_TWO
        }
        if flags & 0x0020 == 0 {
            return true; // MORE_COMPONENTS
        }
    }
}

/// subsetTrueType: the font of the glyphs used alone, and the glyphs kept,
/// or None for a font that cannot be subset, which is embedded whole: the
/// glyphs kept numbered again from 0 in
/// the order of their numbers in the font, a composite glyph's parts named
/// by their new numbers, and the maxp, hhea, loca and hmtx tables made for
/// them. The glyphs kept returned are of the numbers in the font, which the
/// CIDToGIDMap maps to the new ones.
fn subset_true_type(ttf: &[u8], used: &[u8]) -> Option<(Vec<u8>, Vec<bool>)> {
    let u16_at =
        |at: usize| -> Option<usize> { (at + 2 <= ttf.len()).then(|| (ttf[at] as usize) << 8 | ttf[at + 1] as usize) };
    let u32_at = |at: usize| -> Option<usize> {
        if at + 4 > ttf.len() {
            return None;
        }
        let v = u32::from_be_bytes([ttf[at], ttf[at + 1], ttf[at + 2], ttf[at + 3]]);
        (v <= 0x7fffffff).then_some(v as usize)
    };
    #[derive(Clone, Copy)]
    struct Table {
        tag: [u8; 4],
        offset: usize,
        length: usize,
    }
    let num_tables = u16_at(4)?;
    let mut tables: Vec<Table> = Vec::new();
    for i in 0..num_tables {
        let entry = 12 + 16 * i;
        let offset = u32_at(entry + 8)?;
        let length = u32_at(entry + 12)?;
        if offset + length > ttf.len() || entry + 4 > ttf.len() {
            return None;
        }
        let tag = [ttf[entry], ttf[entry + 1], ttf[entry + 2], ttf[entry + 3]];
        if tables.iter().any(|t| t.tag == tag) {
            return None;
        }
        tables.push(Table { tag, offset, length });
    }
    let find = |tag: &[u8; 4]| {
        tables.iter().find(|t| &t.tag == tag).copied().unwrap_or(Table { tag: *tag, offset: 0, length: 0 })
    };
    let (head, loca, glyf, maxp, os2, hhea, hmtx) =
        (find(b"head"), find(b"loca"), find(b"glyf"), find(b"maxp"), find(b"OS/2"), find(b"hhea"), find(b"hmtx"));
    if head.length < 54 || maxp.length < 6 || loca.length == 0 || glyf.length == 0 {
        return None;
    }
    if os2.length >= 10 && u16_at(os2.offset + 8).unwrap_or(0) & 0x0100 != 0 {
        return None; // No subsetting
    }
    let num_glyphs = u16_at(maxp.offset + 4).unwrap_or(0);
    let long_offsets = u16_at(head.offset + 50).unwrap_or(0);
    if num_glyphs == 0 || long_offsets > 1 || loca.length < (num_glyphs + 1) * (2 + 2 * long_offsets) {
        return None;
    }
    let glyph_at = |gid: usize| -> Option<(usize, usize)> {
        let (start, end) = if long_offsets == 1 {
            (u32_at(loca.offset + 4 * gid)?, u32_at(loca.offset + 4 * gid + 4)?)
        } else {
            (2 * u16_at(loca.offset + 2 * gid).unwrap_or(0), 2 * u16_at(loca.offset + 2 * gid + 2).unwrap_or(0))
        };
        if start > end || end > glyf.length {
            return None;
        }
        Some((glyf.offset + start, glyf.offset + end))
    };

    // The glyphs kept, with the parts of the composite glyphs
    let mut kept = vec![false; num_glyphs];
    let mut stack = Vec::new();
    for gid in 0..num_glyphs.min(used.len()) {
        if used[gid] != 0 || gid == 0 {
            kept[gid] = true;
            stack.push(gid);
        }
    }
    while let Some(gid) = stack.pop() {
        let (start, end) = glyph_at(gid)?;
        if end - start < 10 {
            continue; // No outline
        }
        if u16_at(start).unwrap_or(0) < 0x8000 {
            continue; // A simple glyph
        }
        let mut at = start + 10;
        loop {
            let (Some(flags), Some(component)) = (u16_at(at), u16_at(at + 2)) else { return None };
            if at + 4 > end || component >= num_glyphs {
                return None;
            }
            if !kept[component] {
                kept[component] = true;
                stack.push(component);
            }
            at += 4;
            at += if flags & 0x0001 != 0 { 4 } else { 2 };
            if flags & 0x0008 != 0 {
                at += 2;
            } else if flags & 0x0040 != 0 {
                at += 4;
            } else if flags & 0x0080 != 0 {
                at += 8;
            }
            if flags & 0x0020 == 0 {
                break;
            }
        }
    }

    // The glyphs of the subset, numbered again: the glyphs kept in the
    // order of their numbers in the font, glyph 0 first. A font whose
    // metrics cannot be read is not subset.
    let number_of_h_metrics =
        if hhea.length >= 36 && hmtx.length > 0 { u16_at(hhea.offset + 34).unwrap_or(0) } else { 0 };
    if number_of_h_metrics == 0
        || number_of_h_metrics > num_glyphs
        || hmtx.length < 4 * number_of_h_metrics + 2 * (num_glyphs - number_of_h_metrics)
    {
        return None;
    }
    let mut last = num_glyphs - 1;
    while last > 0 && !kept[last] {
        last -= 1;
    }
    let mut new_gid = vec![-1i64; last + 1];
    let mut glyphs = 0usize;
    for gid in 0..=last {
        if kept[gid] {
            new_gid[gid] = glyphs as i64;
            glyphs += 1;
        }
    }

    // The glyf, loca and hmtx tables of the glyphs kept, each glyph padded
    // to four bytes, a composite glyph's parts named by their new numbers,
    // and a long metric for each glyph
    let mut new_glyf: Vec<u8> = Vec::new();
    let mut new_loca: Vec<u8> = Vec::new();
    let mut new_hmtx: Vec<u8> = Vec::new();
    let append_offset = |loca: &mut Vec<u8>, offset: usize| {
        if long_offsets == 1 {
            loca.extend_from_slice(&(offset as u32).to_be_bytes());
        } else {
            loca.extend_from_slice(&[(offset >> 9) as u8, (offset >> 1) as u8]);
        }
    };
    for (gid, &keep) in kept.iter().enumerate().take(last + 1) {
        if !keep {
            continue;
        }
        append_offset(&mut new_loca, new_glyf.len());
        let (start, end) = glyph_at(gid)?;
        let at = new_glyf.len();
        new_glyf.extend_from_slice(&ttf[start..end]);
        if end - start >= 10
            && u16_at(start).unwrap_or(0) >= 0x8000
            && !renumber_components(&mut new_glyf, at, end - start, &new_gid)
        {
            return None;
        }
        while !new_glyf.len().is_multiple_of(4) {
            new_glyf.push(0);
        }
        if new_glyf.len() > glyf.length + 3 * glyphs {
            return None;
        }
        // The advance of a glyph past numberOfHMetrics is the last one's,
        // and its left side bearing follows the long metrics
        let advance = u16_at(hmtx.offset + 4 * gid.min(number_of_h_metrics - 1)).unwrap_or(0);
        let lsb = if gid < number_of_h_metrics {
            u16_at(hmtx.offset + 4 * gid + 2)
        } else {
            u16_at(hmtx.offset + 4 * number_of_h_metrics + 2 * (gid - number_of_h_metrics))
        }
        .unwrap_or(0);
        new_hmtx.extend_from_slice(&[(advance >> 8) as u8, advance as u8, (lsb >> 8) as u8, lsb as u8]);
    }
    append_offset(&mut new_loca, new_glyf.len());
    if long_offsets == 0 && new_glyf.len() > 0x1fffe {
        return None;
    }

    // The font again, its tables in the order of their tags
    let mut sorted = tables.clone();
    sorted.sort_by_key(|a| a.tag);
    let mut data: Vec<Vec<u8>> = Vec::new();
    let mut tags: Vec<[u8; 4]> = Vec::new();
    for t in &sorted {
        let bytes = &ttf[t.offset..t.offset + t.length];
        let d = match &t.tag {
            b"glyf" => std::mem::take(&mut new_glyf),
            b"loca" => std::mem::take(&mut new_loca),
            b"head" => {
                let mut h = bytes.to_vec();
                h[8..12].fill(0); // checkSumAdjustment, set below
                h
            }
            b"maxp" => {
                let mut m = bytes.to_vec();
                m[4] = (glyphs >> 8) as u8;
                m[5] = glyphs as u8;
                m
            }
            b"hhea" => {
                let mut h = bytes.to_vec();
                h[34] = (glyphs >> 8) as u8; // numberOfHMetrics: one for each glyph
                h[35] = glyphs as u8;
                h
            }
            b"hmtx" => std::mem::take(&mut new_hmtx),
            b"post" => {
                if t.length < 32 {
                    continue;
                }
                // Version 3, without the names of the glyphs
                let mut p = ttf[t.offset..t.offset + 32].to_vec();
                p[..4].copy_from_slice(&[0, 3, 0, 0]);
                p
            }
            tag => {
                if !SUBSET_TABLES.contains(&tag) {
                    continue;
                }
                bytes.to_vec()
            }
        };
        data.push(d);
        tags.push(t.tag);
    }
    let count = data.len();
    let (mut search_range, mut entry_selector) = (1usize, 0usize);
    while search_range * 2 <= count {
        search_range *= 2;
        entry_selector += 1;
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&ttf[..4]);
    for v in [count, 16 * search_range, entry_selector, 16 * count - 16 * search_range] {
        out.extend_from_slice(&(v as u16).to_be_bytes());
    }
    let mut offset = 12 + 16 * count;
    let mut head_at = 0;
    for (d, tag) in data.iter().zip(&tags) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&table_checksum(d).to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        if tag == b"head" {
            head_at = offset;
        }
        offset += (d.len() + 3) & !3;
    }
    for d in data {
        out.extend_from_slice(&d);
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    }
    let adjustment = 0xb1b0afbau32.wrapping_sub(table_checksum(&out));
    out[head_at + 8..head_at + 12].copy_from_slice(&adjustment.to_be_bytes());
    Some((out, kept[..=last].to_vec()))
}
