//! A TrueType or OpenType font read, with the map of its characters to its
//! glyphs: a .ttf has a glyf table, a .otf a CFF table, which is embedded as
//! its own subset (cff_subset.rs); a CFF2 font, a variable .otf, is refused
//! here and made an instance of by varfont.rs.

use std::collections::BTreeMap;
use unicode_general_category::{GeneralCategory, get_general_category};

#[derive(Clone, Copy, Default)]
pub struct FontTable {
    pub offset: i64,
    pub length: i64,
}

/// The glyph of each character: the BMP in blocks of 256, made only where
/// the font has a character, and those past U+FFFF in a map of their own
#[derive(Clone)]
pub struct GlyphMap {
    pub blocks: Vec<Option<Box<[i32; 256]>>>,
    pub astral: Option<BTreeMap<u32, i32>>,
}

impl Default for GlyphMap {
    fn default() -> Self {
        GlyphMap { blocks: vec![None; 256], astral: None }
    }
}

impl GlyphMap {
    #[inline]
    pub fn get(&self, c: i64) -> i32 {
        if !(0..=0x10ffff).contains(&c) {
            return 0;
        }
        if c > 0xffff {
            return self.astral.as_ref().and_then(|a| a.get(&(c as u32)).copied()).unwrap_or(0);
        }
        match &self.blocks[(c >> 8) as usize] {
            Some(b) => b[(c & 0xff) as usize],
            None => 0,
        }
    }

    fn block(&mut self, c: i64, gid: i32) -> Option<&mut [i32; 256]> {
        let slot = &mut self.blocks[(c >> 8) as usize];
        if slot.is_none() {
            if gid == 0 {
                return None;
            }
            *slot = Some(Box::new([0; 256]));
        }
        slot.as_deref_mut()
    }

    pub fn set(&mut self, c: i64, gid: i32) {
        if c > 0xffff {
            self.set_astral(c, gid, false);
            return;
        }
        if let Some(b) = self.block(c, gid) {
            b[(c & 0xff) as usize] = gid;
        }
    }

    pub fn set_if_absent(&mut self, c: i64, gid: i32) {
        if c > 0xffff {
            self.set_astral(c, gid, true);
            return;
        }
        if let Some(b) = self.block(c, gid)
            && b[(c & 0xff) as usize] == 0
        {
            b[(c & 0xff) as usize] = gid;
        }
    }

    fn set_astral(&mut self, c: i64, gid: i32, if_absent: bool) {
        if c > 0x10ffff {
            return;
        }
        if self.astral.is_none() {
            if gid == 0 {
                return;
            }
            self.astral = Some(BTreeMap::new());
        }
        let a = self.astral.as_mut().unwrap();
        if let Some(v) = a.get_mut(&(c as u32)) {
            if !if_absent {
                *v = gid;
            }
            return;
        }
        if gid != 0 && a.len() < 0x10000 {
            a.insert(c as u32, gid);
        }
    }

    /// Each character that has a glyph, in the order of the characters
    pub fn each(&self, mut f: impl FnMut(u32, i32)) {
        for (b, block) in self.blocks.iter().enumerate() {
            if let Some(block) = block {
                for (i, &gid) in block.iter().enumerate() {
                    if gid != 0 {
                        f(((b << 8) | i) as u32, gid);
                    }
                }
            }
        }
        if let Some(a) = &self.astral {
            for (&c, &gid) in a {
                if gid != 0 {
                    f(c, gid);
                }
            }
        }
    }
}

/// The marks, Mn and Me
pub fn is_mark(c: u32) -> bool {
    c >= 0x0300
        && char::from_u32(c).is_some_and(|ch| {
            matches!(get_general_category(ch), GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark)
        })
}

pub fn is_nonspacing_mark(c: u32) -> bool {
    c >= 0x0300 && char::from_u32(c).is_some_and(|ch| get_general_category(ch) == GeneralCategory::NonspacingMark)
}

fn is_seldom_text(ch: i64) -> bool {
    ch == 0x00ad
        || ch == 0x00b5
        || (0x02b0..=0x036f).contains(&ch)
        || (0x1ab0..=0x1aff).contains(&ch)
        || (0x1dc0..=0x1dff).contains(&ch)
        || ch == 0x2012
        || (0x20d0..=0x20ff).contains(&ch)
        || ch == 0x2126
        || ch == 0x212a
        || ch == 0x212b
        || (0x2329..=0x232a).contains(&ch)
        || (0x2e80..=0x2fdf).contains(&ch)
        || (0xe000..=0xf8ff).contains(&ch)
        || (0xfe20..=0xfe2f).contains(&ch)
}

/// The character of each glyph, -1 for none
pub fn unicode_of_glyphs(m: &GlyphMap) -> Vec<i64> {
    let mut chars: Vec<i64> = Vec::new();
    m.each(|c, gid| {
        let (c, gid) = (c as i64, gid as usize);
        while chars.len() <= gid {
            chars.push(-1);
        }
        let old = chars[gid];
        if old == -1
            || (is_seldom_text(old) && !is_seldom_text(c))
            || (old >= 0 && is_mark(old as u32) && !is_mark(c as u32))
        {
            chars[gid] = c;
        }
    });
    chars
}

fn font_error(what: &str) -> String {
    format!("The font file is not one PDFjet can read: {what}.")
}

#[derive(Default)]
pub struct OpenTypeFont {
    pub font_name: String,
    pub font_info: String,
    pub units_per_em: i32,
    pub bbox: [i32; 4],
    pub ascent: i32,
    pub descent: i32,
    pub line_gap: i32,
    pub first_char: i64,
    pub last_char: i64,
    pub cap_height: i32,
    has_cap_height: bool,
    pub italic_angle: i32,
    pub underline_position: i32,
    pub underline_thickness: i32,
    pub advance_width: Vec<u16>,
    pub unicode_to_gid: GlyphMap,
    pub gpos: Option<FontTable>,
    /// Read when the ligatures are turned on
    pub gsub: Option<FontTable>,
    pub cff: bool,
    pub cff_off: usize,
    pub cff_len: usize,
    /// Of a .ttf: its glyphs' offsets and outlines, for the cap height of
    /// a font without one in its OS/2 table
    index_to_loc_format: u32,
    loca: Option<FontTable>,
    glyf: Option<FontTable>,
    pub num_glyphs: i64,
    pub fs_type: u32,
}

impl OpenTypeFont {
    pub fn new(buf: &[u8]) -> Result<OpenTypeFont, String> {
        let mut o = OpenTypeFont { last_char: 0x10ffff, ..Default::default() };
        let r = &mut Reader { buf, index: 0 };
        let version = r.u32()?;
        if version != 0x00010000 && version != 0x74727565 && version != 0x4f54544f {
            return Err(font_error("not an OpenType or TrueType font: PDFjet reads .otf and .ttf fonts"));
        }
        let count = r.u16()?;
        r.u16()?;
        r.u16()?;
        r.u16()?;
        let mut cmap = None;
        let mut hmtx = None;
        for _ in 0..count {
            r.need(4)?;
            let name = [
                buf[r.index as usize],
                buf[r.index as usize + 1],
                buf[r.index as usize + 2],
                buf[r.index as usize + 3],
            ];
            r.index += 4;
            r.u32()?;
            let table = FontTable { offset: r.u32()? as i64, length: r.u32()? as i64 };
            let k = r.index;
            match &name {
                b"head" => {
                    r.index = table.offset + 16;
                    r.u16()?;
                    o.units_per_em = r.u16()? as i32;
                    r.index += 16;
                    o.bbox = [r.i16()?, r.i16()?, r.i16()?, r.i16()?];
                    o.index_to_loc_format = table_u16(buf, table, 50).0;
                }
                b"loca" => o.loca = Some(table),
                b"glyf" => o.glyf = Some(table),
                b"hhea" => {
                    r.index = table.offset + 4;
                    o.ascent = r.i16()?;
                    o.descent = r.i16()?;
                    o.line_gap = r.i16()?;
                    r.index += 24;
                    o.advance_width = vec![0; r.u16()? as usize];
                }
                b"OS/2" => {
                    o.fs_type = table_u16(buf, table, 8).0;
                    let (version, ok) = table_u16(buf, table, 0);
                    if ok && version >= 2 {
                        let (cap, ok2) = table_u16(buf, table, 88);
                        if ok2 {
                            o.cap_height = cap as u16 as i16 as i32;
                            o.has_cap_height = true;
                        }
                    }
                }
                b"name" => o.name_table(r, table)?,
                b"hmtx" => hmtx = Some(table),
                b"post" => {
                    r.index = table.offset;
                    r.u32()?;
                    o.italic_angle = r.u32()? as i32;
                    o.underline_position = r.i16()?;
                    o.underline_thickness = r.i16()?;
                }
                b"CFF " => {
                    if table.offset < 0 || table.length < 0 || table.length > buf.len() as i64 - table.offset {
                        return Err(font_error("its CFF table lies outside the file"));
                    }
                    o.cff = true;
                    o.cff_off = table.offset as usize;
                    o.cff_len = table.length as usize;
                }
                b"GPOS" => o.gpos = Some(table),
                b"GSUB" => o.gsub = Some(table),
                b"maxp" => o.num_glyphs = table_u16(buf, table, 4).0 as i64,
                b"cmap" => cmap = Some(table),
                _ => {}
            }
            r.index = k;
        }
        if let Some(t) = hmtx {
            r.index = t.offset;
            for i in 0..o.advance_width.len() {
                o.advance_width[i] = r.u16()? as u16;
                r.index += 2;
            }
        }
        let cmap = cmap.ok_or_else(|| font_error("it has no character map (cmap)"))?;
        o.cmap_table(r, cmap)?;
        if !o.has_cap_height {
            o.cap_height = o.ascent;
            if let Some(top) = o.glyph_top(buf, o.unicode_to_gid.get(0x48) as i64) {
                o.cap_height = top;
            }
        }
        if o.units_per_em < 16 || o.units_per_em > 16384 {
            return Err(font_error("its units per em are not from 16 to 16,384"));
        }
        if o.advance_width.is_empty() {
            return Err(font_error("it has no widths of its glyphs (hmtx)"));
        }
        if !o.cff && o.glyf.is_none() {
            return Err(font_error(
                "it has no outlines PDFjet can embed, a glyf or a CFF table: a variable .otf, of CFF2 outlines, is loaded with VariableFont, or in JavaScript as { variable, axes }",
            ));
        }
        if !is_font_name(&o.font_name) {
            return Err(font_error("it has no PostScript name (in its name table)"));
        }
        Ok(o)
    }

    /// The top of the glyph's bounding box, the yMax of its header
    fn glyph_top(&self, buf: &[u8], gid: i64) -> Option<i32> {
        let (Some(loca), Some(glyf)) = (self.loca, self.glyf) else { return None };
        if gid <= 0 {
            return None;
        }
        let (start, end, ok1, ok2);
        if self.index_to_loc_format == 0 {
            let (a, x) = table_u16(buf, loca, 2 * gid);
            let (b, y) = table_u16(buf, loca, 2 * gid + 2);
            (start, end, ok1, ok2) = (2 * a as i64, 2 * b as i64, x, y);
        } else {
            let (a, x) = table_u32(buf, loca, 4 * gid);
            let (b, y) = table_u32(buf, loca, 4 * gid + 4);
            (start, end, ok1, ok2) = (a as i64, b as i64, x, y);
        }
        if !ok1 || !ok2 || end - start < 10 {
            return None;
        }
        let (y_max, ok) = table_u16(buf, glyf, start + 8);
        ok.then_some(y_max as u16 as i16 as i32)
    }

    fn name_table(&mut self, r: &mut Reader, table: FontTable) -> Result<(), String> {
        const MAX_FONT_INFO_BYTES: usize = 65536;
        r.index = table.offset;
        r.u16()?;
        let count = r.u16()?;
        let string_offset = r.u16()? as i64;
        let (mut mac, mut win) = (String::new(), String::new());
        let (mut mac_bytes, mut win_bytes) = (0usize, 0usize);
        for _ in 0..count {
            let platform = r.u16()?;
            let encoding = r.u16()?;
            let language = r.u16()?;
            let name_id = r.u16()?;
            let length = r.u16()? as usize;
            let offset = r.u16()? as i64;
            let at = table.offset + string_offset + offset;
            if at < 0 || length as i64 > r.buf.len() as i64 - at {
                continue;
            }
            let b = &r.buf[at as usize..at as usize + length];
            if platform == 1 && encoding == 0 && language == 0 {
                if name_id == 6 {
                    self.font_name = String::from_utf8_lossy(b).into_owned();
                } else if mac_bytes + length <= MAX_FONT_INFO_BYTES {
                    mac_bytes += length;
                    mac.push_str(&String::from_utf8_lossy(b));
                    mac.push('\n');
                }
            } else if platform == 3 && encoding == 1 && language == 0x409 {
                let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|p| (p[0] as u16) << 8 | p[1] as u16).collect();
                let s = String::from_utf16_lossy(&w);
                if name_id == 6 {
                    self.font_name = s;
                } else if win_bytes + length <= MAX_FONT_INFO_BYTES {
                    win_bytes += length;
                    win.push_str(&s);
                    win.push('\n');
                }
            }
        }
        self.font_info = if win.is_empty() { mac } else { win };
        Ok(())
    }

    fn cmap_table(&mut self, r: &mut Reader, table: FontTable) -> Result<(), String> {
        r.index = table.offset;
        let table_offset = r.index;
        r.index += 2;
        let n = r.u16()?;
        let (mut format4, mut sub_offset, mut format12) = (false, 0i64, -1i64);
        for _ in 0..n {
            let platform = r.u16()?;
            let encoding = r.u16()?;
            let offset = r.u32()? as i64;
            if platform == 3 && encoding == 1 && !format4 {
                format4 = true;
                sub_offset = offset;
            } else if platform == 3 && encoding == 10 && format12 == -1 {
                format12 = offset;
            }
        }
        if !format4 && format12 == -1 {
            return Err(font_error("it has no Unicode character map (cmap of Windows Unicode, format 4 or 12)"));
        }
        if format4 {
            self.cmap_format4(r, table_offset + sub_offset)?;
        }
        if format12 != -1 {
            self.cmap_format12(r.buf, table, format12);
        }
        Ok(())
    }

    fn cmap_format12(&mut self, buf: &[u8], table: FontTable, offset: i64) {
        let (format, ok) = table_u16(buf, table, offset);
        if !ok || format != 12 {
            return;
        }
        let (groups, ok2) = table_u32(buf, table, offset + 12);
        if !ok2 || groups as i64 > (table.length - offset - 16) / 12 {
            return;
        }
        let mut next = self.first_char;
        for i in 0..groups as i64 {
            let g = offset + 16 + 12 * i;
            let (first, ok1) = table_u32(buf, table, g);
            let (end, ok_end) = table_u32(buf, table, g + 4);
            let (start_glyph, ok3) = table_u32(buf, table, g + 8);
            if !ok1 || !ok_end || !ok3 {
                continue;
            }
            let (first, mut end, start_glyph) = (first as i64, end as i64, start_glyph as i64);
            let start = first.max(next);
            if end > self.last_char {
                end = self.last_char;
            }
            let mut ch = start;
            while ch <= end {
                let gid = start_glyph + (ch - first);
                if gid < 0x10000 {
                    self.unicode_to_gid.set_if_absent(ch, gid as i32);
                }
                ch += 1;
            }
            if end + 1 > next {
                next = end + 1;
            }
        }
    }

    fn cmap_format4(&mut self, r: &mut Reader, subtable: i64) -> Result<(), String> {
        r.index = subtable;
        if r.u16()? != 4 {
            return Err(font_error("its Unicode character map is damaged"));
        }
        let table_len = r.u16()? as i64;
        r.u16()?;
        let seg_count = (r.u16()? >> 1) as usize;
        r.index += 6;
        let end_count = r.u16s(seg_count)?;
        r.index += 2;
        let start_count = r.u16s(seg_count)?;
        let id_delta = r.u16s(seg_count)?;
        let id_range_offset = r.u16s(seg_count)?;
        let glyph_id_len = ((table_len - (16 + 8 * seg_count as i64)) / 2).max(0) as usize;
        let glyph_ids = r.u16s(glyph_id_len)?;
        let mut next = self.first_char;
        let mut seg = 0;
        while seg < seg_count && next <= self.last_char {
            if (end_count[seg] as i64) < next {
                seg += 1;
                continue;
            }
            let end = (end_count[seg] as i64).min(self.last_char);
            let mut ch = next.max(start_count[seg] as i64);
            while ch <= end {
                let offset = id_range_offset[seg] as i64;

                let gid = if offset == 0 {
                    (id_delta[seg] as i64 + ch) & 0xffff
                } else {
                    let index = offset / 2 - (seg_count - seg) as i64 + (ch - start_count[seg] as i64);
                    if index < 0 || index >= glyph_ids.len() as i64 {
                        ch += 1;
                        continue;
                    }
                    let g = glyph_ids[index as usize] as i64;
                    if g != 0 { (g + id_delta[seg] as i64) & 0xffff } else { 0 }
                };
                self.unicode_to_gid.set(ch, gid as i32);
                ch += 1;
            }
            next = end_count[seg] as i64 + 1;
            seg += 1;
        }
        Ok(())
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    index: i64,
}

impl Reader<'_> {
    fn need(&self, n: i64) -> Result<(), String> {
        if self.index < 0 || n > self.buf.len() as i64 - self.index {
            return Err(font_error("it ends too soon, or a table points past its end"));
        }
        Ok(())
    }
    fn u16(&mut self) -> Result<u32, String> {
        self.need(2)?;
        let i = self.index as usize;
        self.index += 2;
        Ok((self.buf[i] as u32) << 8 | self.buf[i + 1] as u32)
    }
    fn i16(&mut self) -> Result<i32, String> {
        Ok(self.u16()? as u16 as i16 as i32)
    }
    fn u16s(&mut self, n: usize) -> Result<Vec<u32>, String> {
        (0..n).map(|_| self.u16()).collect()
    }
    fn u32(&mut self) -> Result<u32, String> {
        self.need(4)?;
        let i = self.index as usize;
        self.index += 4;
        Ok(u32::from_be_bytes([self.buf[i], self.buf[i + 1], self.buf[i + 2], self.buf[i + 3]]))
    }
}

fn u16_at(buf: &[u8], offset: i64) -> u32 {
    if offset < 0 || offset + 2 > buf.len() as i64 {
        return 0;
    }
    (buf[offset as usize] as u32) << 8 | buf[offset as usize + 1] as u32
}

/// The 16 bits at the offset in the table, and false outside it
pub fn table_u16(buf: &[u8], t: FontTable, at: i64) -> (u32, bool) {
    let n = buf.len() as i64;
    if at < 0 || t.offset < 0 || t.offset > n || t.length < 0 || at > t.length - 2 || at > n - t.offset - 2 {
        return (0, false);
    }
    (u16_at(buf, t.offset + at), true)
}

pub fn table_u32(buf: &[u8], t: FontTable, at: i64) -> (u32, bool) {
    let (h, a) = table_u16(buf, t, at);
    let (l, b) = table_u16(buf, t, at + 2);
    (h * 65536 + l, a && b)
}

fn is_font_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| (0x21..=0x7e).contains(&b) && !b"()<>[]{}/%#".contains(&b))
}
