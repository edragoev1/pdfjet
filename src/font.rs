//! A font, read from the bytes of its .otf: its glyphs, widths, metrics
//! and kerning, and the glyphs drawn with it, recorded for its subset.

use crate::characters::{is_control, is_ignorable, is_joiner_or_rlm};
use crate::glyph_outline::GlyphOutline;
use crate::gpos::{GposTables, read_gpos};
use crate::kerning::Kerning;
use crate::ligature::{GsubCache, LigatedGlyph, Ligatures};
use crate::otf::{GlyphMap, OpenTypeFont, is_mark, is_nonspacing_mark, unicode_of_glyphs};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

#[inline]
pub fn f(x: f64) -> f64 {
    x as f32 as f64
}

pub type FontId = usize;

/// The program of a font, embedded at Complete as a subset of the glyphs drawn
pub struct FontProgram {
    pub font: Arc<[u8]>,
    /// A .otf's CFF table, or a .ttf, embedded whole as its subset
    pub cff: bool,
    pub cff_off: usize,
    pub cff_len: usize,
    pub forbidden: bool,
    pub used: Vec<u8>,
    /// The character first drawn with each glyph, by glyph number, NO_CHAR
    /// for none: looked up for each character drawn, by index, not hashed
    chars: Vec<u32>,
    /// Of each character of plain_gid, whether it was found to be the
    /// first character of its glyph, and so drawn as itself (1); and of
    /// ASCII, as ascii_gid: a font may give two characters one glyph
    pub plain_checked: Vec<u8>,
    pub ascii_plain: [bool; 95],
    /// The text first drawn with each ligature's glyph, for the ToUnicode
    /// map: "fi" of the glyph of the fi ligature
    pub ligature_texts: HashMap<i64, String>,
    /// The outlines of the glyphs, once they are asked for; None inside for a
    /// font whose outlines cannot be read
    outlines: OnceCell<Option<Rc<GlyphOutline>>>,
}

impl FontProgram {
    fn new(font: Arc<[u8]>, cff: bool, cff_off: usize, cff_len: usize, glyphs: i64, forbidden: bool) -> Self {
        let count = if glyphs <= 0 || glyphs > 0x10000 { 0x10000 } else { glyphs as usize };
        let mut p = FontProgram {
            font,
            cff,
            cff_off,
            cff_len,
            forbidden,
            plain_checked: vec![0; (PLAIN_END - 0x20) as usize],
            ascii_plain: [false; 95],
            used: vec![0; count.div_ceil(64) * 64],
            chars: Vec::new(),
            ligature_texts: HashMap::new(),
            outlines: OnceCell::new(),
        };
        p.add(0);
        p
    }

    pub fn cff(&self) -> &[u8] {
        &self.font[self.cff_off..self.cff_off + self.cff_len]
    }

    /// The outlines of the glyphs, read the first time, or None for a font
    /// whose outlines cannot be read
    pub(crate) fn outlines(&self) -> Option<Rc<GlyphOutline>> {
        self.outlines
            .get_or_init(|| {
                let (from, to) =
                    if self.cff { (self.cff_off, self.cff_off + self.cff_len) } else { (0, self.font.len()) };
                GlyphOutline::new(&self.font, from, to, self.cff).map(Rc::new)
            })
            .clone()
    }

    pub fn add(&mut self, gid: i64) {
        if !(0..0x10000).contains(&gid) {
            return;
        }
        let gid = gid as usize;
        if gid >= self.used.len() {
            self.used.resize(((gid >> 6) + 1) * 64, 0);
        }
        self.used[gid] = 1;
    }

    pub fn first_char(&self, gid: i64) -> i64 {
        match self.chars.get((gid & 0xffff) as usize) {
            Some(&c) if c != NO_CHAR => c as i64,
            _ => -1,
        }
    }

    fn record_first_char(&mut self, gid: i64, c: u32) -> i64 {
        let first = self.first_char(gid);
        if first < 0 {
            let g = (gid & 0xffff) as usize;
            if g >= self.chars.len() {
                // Grown to the glyphs of the font, or as far as a glyph past them
                let glyphs = self.used.len().min(0x10000);
                self.chars.resize((g + 1).max(glyphs), NO_CHAR);
            }
            self.chars[g] = c;
        }
        first
    }

    /// The text recorded as the one drawn with the ligature's glyph, unless
    /// one was; true if the glyph is copied as another text: one drawn with
    /// it first, or a character, as U+FB01 of the glyph of fi, which the
    /// glyph is then copied as
    pub fn use_ligature(&mut self, gid: i64, text: &str) -> bool {
        if let Some(first) = self.ligature_texts.get(&gid) {
            return first != text;
        }
        if self.first_char(gid) >= 0 {
            return true;
        }
        self.ligature_texts.insert(gid, text.to_string());
        false
    }
}

pub const PLAIN_END: u32 = 0x530;

/// No character, in FontProgram.chars: above the last code point
const NO_CHAR: u32 = u32::MAX;

/// The GPOS tables of the bytes of a font, made once for those bytes
pub struct GposCache {
    pub gpos: OnceLock<GposTables>,
    pub kerning: OnceLock<Kerning>,
    buf: Arc<[u8]>,
    offset: i64,
    length: i64,
    num_glyphs: i64,
}

impl GposCache {
    pub fn read(&self) -> &GposTables {
        self.gpos.get_or_init(|| read_gpos(&self.buf, self.offset, self.length, self.num_glyphs))
    }
}

// The GPOS tables by the font's bytes (their address and length: the
// entry holds the bytes, so that no other font gets their address while it
// is here)
type GposCaches = Mutex<HashMap<(usize, usize), Arc<GposCache>>>;
static GPOS_CACHE: OnceLock<GposCaches> = OnceLock::new();

fn gpos_cache_of(buf: &Arc<[u8]>, offset: i64, length: i64, num_glyphs: i64) -> Arc<GposCache> {
    let key = (buf.as_ptr() as usize, buf.len());
    let mut cache = GPOS_CACHE.get_or_init(Default::default).lock().unwrap();
    cache
        .entry(key)
        .or_insert_with(|| {
            Arc::new(GposCache {
                gpos: OnceLock::new(),
                kerning: OnceLock::new(),
                buf: buf.clone(),
                offset,
                length,
                num_glyphs,
            })
        })
        .clone()
}

/// What a font's file gives, the same for every document: read once for
/// the bytes of a font, and shared, as the GPOS tables are (reading the
/// three fonts of a form was a seventh of its time, 30 November 2026)
pub struct FontData {
    pub name: String,
    pub info: String,
    pub units_per_em: f64,
    pub bbox: [i32; 4],
    pub font_ascent: f64,
    pub font_descent: f64,
    pub font_line_gap: f64,
    pub italic_angle: i32,
    pub first_char: i64,
    pub last_char: i64,
    pub cap_height: i32,
    pub font_underline_position: f64,
    pub font_underline_thickness: f64,
    pub advance_width: Vec<u16>,
    pub unicode_to_gid: GlyphMap,
    pub unicode_of: Vec<i64>,
    pub ascii_gid: [u16; 95],
    pub ascii_advance: [u16; 95],
    pub plain_gid: Vec<u16>,
    pub has_gpos: bool,
    pub gpos: Option<Arc<GposCache>>,
    /// The GSUB table, its ligatures read when they are first turned on
    pub gsub: Option<GsubCache>,
    pub checksum: u64,
    pub cff: bool,
    cff_off: usize,
    cff_len: usize,
    num_glyphs: i64,
    forbidden: bool,
}

/// A font of a document: what its file gives, shared, and the document's own
pub struct Font {
    data: Arc<FontData>,
    pub obj_number: i64,
    pub file_obj_number: i64,
    pub font_descriptor_obj_number: i64,
    pub cid_font_dict_obj_number: i64,
    pub to_unicode_cmap_obj_number: i64,
    pub base_font: String,
    pub program: Rc<RefCell<FontProgram>>,
    pub size: f64,
    pub kern_pairs: bool,
    pub ligatures: bool,
}

impl std::ops::Deref for Font {
    type Target = FontData;
    fn deref(&self) -> &FontData {
        &self.data
    }
}

/// A text as stringWidth sums it: see Font::run
#[derive(Clone, Copy)]
pub struct TextRun {
    pub advance: i64,
    pub kerning: i64,
    pub first: i64,
    pub last: i64,
}

// What fonts' files give, by their bytes (their address and length); the
// entry holds the bytes, so that no other font gets their address while it
// is here (a font of a document freed, a later one of the same length at
// its address, was given its data)
type FontCache = HashMap<(usize, usize), (Arc<[u8]>, Arc<FontData>)>;
static FONT_CACHE: OnceLock<Mutex<FontCache>> = OnceLock::new();

/// The fonts read for documents that are done and that nothing else holds:
/// let go, so that the fonts of users' documents do not pile up in a
/// module that makes many (a Worker's 128 MB). The bundled faces, which the
/// module holds for good, stay read.
pub fn release_unused_fonts() {
    if let Some(cache) = FONT_CACHE.get() {
        // Held only by the cache: its entry, and the copies of the GPOS
        // cache and the GSUB table
        cache.lock().unwrap().retain(|_, (buf, data)| {
            Arc::strong_count(buf) > 1 + usize::from(data.gpos.is_some()) + usize::from(data.gsub.is_some())
        });
    }
    if let Some(cache) = GPOS_CACHE.get() {
        cache.lock().unwrap().retain(|_, gpos| Arc::strong_count(gpos) > 1);
    }
}

fn font_data_of(buf: &Arc<[u8]>) -> Result<Arc<FontData>, String> {
    let key = (buf.as_ptr() as usize, buf.len());
    if let Some((_, d)) = FONT_CACHE.get_or_init(Default::default).lock().unwrap().get(&key) {
        return Ok(d.clone());
    }
    let otf = OpenTypeFont::new(buf)?;
    check_embedding(&otf)?;
    let unicode_of = unicode_of_glyphs(&otf.unicode_to_gid);
    let gpos = otf.gpos.map(|t| gpos_cache_of(buf, t.offset, t.length, otf.num_glyphs));
    let gsub = otf.gsub.map(|t| GsubCache::new(buf.clone(), t.offset, t.length, otf.num_glyphs));
    let mut d = FontData {
        name: otf.font_name,
        info: otf.font_info,
        units_per_em: otf.units_per_em as f64,
        bbox: otf.bbox,
        font_ascent: otf.ascent as f64,
        font_descent: otf.descent as f64,
        font_line_gap: otf.line_gap as f64,
        italic_angle: otf.italic_angle,
        first_char: otf.first_char,
        last_char: otf.last_char,
        cap_height: otf.cap_height,
        font_underline_position: otf.underline_position as f64,
        font_underline_thickness: otf.underline_thickness as f64,
        advance_width: otf.advance_width,
        unicode_to_gid: otf.unicode_to_gid,
        unicode_of,
        ascii_gid: [0; 95],
        ascii_advance: [0; 95],
        plain_gid: vec![0; (PLAIN_END - 0x20) as usize],
        has_gpos: otf.gpos.is_some(),
        gpos,
        gsub,
        checksum: 0,
        cff: otf.cff,
        cff_off: otf.cff_off,
        cff_len: otf.cff_len,
        num_glyphs: otf.num_glyphs,
        forbidden: otf.fs_type & 0x0100 != 0,
    };
    d.set_ascii_glyphs();
    d.checksum = checksum_of(&d);
    let d = Arc::new(d);
    FONT_CACHE.get_or_init(Default::default).lock().unwrap().insert(key, (buf.clone(), d.clone()));
    Ok(d)
}

impl FontData {
    #[inline]
    pub fn gid(&self, c: u32) -> i64 {
        self.unicode_to_gid.get(c as i64) as i64
    }

    fn set_ascii_glyphs(&mut self) {
        if self.advance_width.is_empty() {
            return;
        }
        for c in 0x20..0x7f {
            if !self.lacks(c) {
                let gid = self.gid(c);
                self.ascii_gid[(c - 0x20) as usize] = gid as u16;
                self.ascii_advance[(c - 0x20) as usize] = self.glyph_advance(gid) as u16;
            }
        }
        for c in 0x20..PLAIN_END {
            if !is_control(c) && !is_ignorable(c) && !is_mark(c) && !self.lacks(c) {
                self.plain_gid[(c - 0x20) as usize] = self.gid(c) as u16;
            }
        }
    }

    #[inline]
    pub fn glyph_advance(&self, gid: i64) -> i64 {
        self.advance_width[(gid.max(0) as usize).min(self.advance_width.len() - 1)] as i64
    }

    pub fn has_glyph(&self, c: u32) -> bool {
        !self.lacks(if is_control(c) { 0x20 } else { c })
    }

    #[inline]
    pub fn lacks(&self, c: u32) -> bool {
        if is_control(c) {
            return false;
        }
        (c as i64) < self.first_char || c as i64 > self.last_char || self.gid(c) == 0
    }

    fn missing_glyph(&self) -> i64 {
        for c in [0xfffd, 0x3f, 0x20] {
            if c as i64 >= self.first_char && c as i64 <= self.last_char && self.gid(c) != 0 {
                return self.gid(c);
            }
        }
        0
    }

    pub fn glyph_of(&self, c: u32) -> i64 {
        if is_control(c) {
            return self.gid(0x20);
        }
        if self.lacks(c) {
            return self.missing_glyph();
        }
        self.gid(c)
    }
}

impl Font {
    /// NewFont: the font of the bytes, its program shared with a font of
    /// the same file among `fonts`; its number is given by the PDF
    pub fn new(fonts: &[Font], buf: Arc<[u8]>, obj_number: i64) -> Result<Font, String> {
        let data = font_data_of(&buf)?;
        let shared =
            fonts.iter().find(|o| o.name == data.name && o.checksum == data.checksum).map(|o| o.program.clone());
        let program = shared.unwrap_or_else(|| {
            Rc::new(RefCell::new(FontProgram::new(
                buf.clone(),
                data.cff,
                data.cff_off,
                data.cff_len,
                data.num_glyphs,
                data.forbidden,
            )))
        });
        Ok(Font {
            data,
            obj_number,
            file_obj_number: 0,
            font_descriptor_obj_number: 0,
            cid_font_dict_obj_number: 0,
            to_unicode_cmap_obj_number: 0,
            base_font: String::new(),
            program,
            size: 12.0,
            kern_pairs: false,
            ligatures: false,
        })
    }

    pub fn set_kern_pairs(&mut self, kern_pairs: bool) {
        if kern_pairs {
            self.kerning();
        }
        self.kern_pairs = kern_pairs;
    }

    fn kerning(&self) -> Option<&Kerning> {
        let g = self.gpos.as_ref()?;
        Some(
            g.kerning.get_or_init(|| {
                Kerning::read(&g.buf, g.offset, g.length, g.num_glyphs, &self.unicode_of, &self.ascii_gid)
            }),
        )
    }

    #[inline]
    pub fn kerns(&self) -> bool {
        self.kern_pairs && self.gpos.is_some()
    }

    /// The standard ligatures of the font turned on or off: fi, fl, ffi and
    /// the others of the liga feature of its GSUB table, drawn as one glyph
    /// each where the font has one. Off by default, as text that does not
    /// ask for them is as fast as it was. A font with ligatures measures its
    /// text as it draws it: string_width and the wrapping and alignment of
    /// text lines, text blocks and tables count the ligatures' advances.
    /// Text copied or searched in the PDF is its letters, as a ligature's
    /// glyph maps to them. Latin, Greek, Cyrillic and Armenian text is drawn
    /// with ligatures; the text of other scripts, and of marks the font
    /// places, is drawn as it was.
    pub fn set_ligatures(&mut self, ligatures: bool) {
        // The ligatures are read now, so that measuring text does not change the font
        if ligatures && let Some(g) = &self.gsub {
            g.read();
        }
        self.ligatures = ligatures;
    }

    /// The ligatures of the font, when they are on and it has some, from
    /// its GSUB table
    #[inline]
    pub(crate) fn ligatures_read(&self) -> Option<&Ligatures> {
        if !self.ligatures {
            return None;
        }
        self.gsub.as_ref().map(GsubCache::read).filter(|l| !l.is_empty())
    }

    /// The font's ligatures are on, and it has some
    #[inline]
    pub fn ligates(&self) -> bool {
        self.ligatures_read().is_some()
    }

    /// string_width of the font sums whole font units, so that a width can
    /// be made of runs: a font with no ligatures, or, with its ligatures on,
    /// one whose space no ligature takes in, so that none is drawn across
    /// the space where two runs of words are joined. TextBlock measured the
    /// whole line again for each word with them, five times the time of a
    /// text block without (11 December 2026)
    #[inline]
    pub fn measures_by_runs(&self) -> bool {
        match self.ligatures_read() {
            None => true,
            Some(l) => !l.takes_in(self.drawn_glyph(0x20).0),
        }
    }

    #[inline]
    pub fn glyph_kerning(&self, first: i64, second: i64) -> i64 {
        let Some(k) = self.kerning() else { return 0 };
        if self.ligatures
            && let Some(g) = &self.gsub
        {
            // A ligature's glyph has no character of its own, and is kerned
            // as the letters it is drawn for are
            let l = g.read();
            if l.is_ligature(first) || l.is_ligature(second) {
                if (k.is_kernable(first) || l.is_ligature(first)) && (k.is_kernable(second) || l.is_ligature(second)) {
                    return k.pair(first, second);
                }
                return 0;
            }
        }
        k.glyph_pair(first, second)
    }

    /// The glyph the character is drawn with, and whether it is drawn at all
    #[inline]
    pub fn drawn_glyph(&self, c: u32) -> (i64, bool) {
        if (0x20..0x7f).contains(&c) && self.ascii_gid[(c - 0x20) as usize] != 0 {
            return (self.ascii_gid[(c - 0x20) as usize] as i64, true);
        }
        if c == 0x200e || c == 0x200f || c == 0xfeff || is_ignorable(c) {
            return (0, false);
        }
        if (c == 0x200c || c == 0x200d) && self.gid(c) == 0 {
            return (0, false);
        }
        (self.glyph_of(c), true)
    }

    #[inline]
    fn advance(&self, c: u32) -> i64 {
        if (0x20..0x7f).contains(&c) && self.ascii_gid[(c - 0x20) as usize] != 0 {
            self.ascii_advance[(c - 0x20) as usize] as i64
        } else {
            self.advance_width_of(c)
        }
    }

    pub fn string_width(&self, font_size: f64, text: &[u32]) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        if let Some(glyphs) = self.ligated_runes(text) {
            let width = f(self.ligated_advance(&glyphs) as f64);
            return f(f(width * font_size) / self.units_per_em);
        }
        let r = self.run(text);
        let exact = self.run_width(r, font_size);
        if exact != -1.0 {
            return exact;
        }
        let mut width = 0.0;
        for &c in text {
            width = f(width + self.advance(c) as f64);
        }
        if self.kerns() {
            width = f(width + r.kerning as f64);
        }
        f(f(width * font_size) / self.units_per_em)
    }

    /// GetFitChars: how many characters of the start of the text fit the
    /// width, at the font's size, kerned as string_width measures them. A
    /// ligature fits whole or not at all, with the characters not drawn
    /// after it
    pub fn get_fit_chars(&self, text: &[u32], width: f64) -> usize {
        // Text of no size has no width, and all of it fits in any width
        if self.size <= 0.0 {
            return if width < 0.0 { 0 } else { text.len() };
        }
        // In no room nothing fits, not even a character not drawn
        if width < 0.0 {
            return 0;
        }
        // The characters fit while their width, measured as string_width
        // measures it, in font units summed and then scaled, is no more than
        // the width: so the text string_width measures fits whole in its
        // width. The width scaled into font units instead was rounded below
        // their sum at times, and the last character did not fit (the
        // ligature fuzzing of 11 December 2026: one string in a hundred)
        let kerned = self.kerns();
        if let Some(glyphs) = self.ligated_runes(text) {
            let mut units = 0;
            for (i, g) in glyphs.iter().enumerate() {
                units += self.glyph_advance(g.gid);
                if i > 0 && kerned {
                    units += self.glyph_kerning(glyphs[i - 1].gid, g.gid);
                }
                if self.wider(units, width) {
                    return g.start;
                }
            }
            return text.len();
        }
        let mut previous = -1;
        let mut units = 0;
        let mut i = 0;
        while i < text.len() {
            let mut advance = self.advance_width_of(text[i]);
            // A character fits with its kerning with the one drawn before
            // it, as string_width measures it: a pair kerned wider takes its
            // room only when its second character is there
            if kerned {
                let (gid, drawn) = self.drawn_glyph(text[i]);
                if drawn {
                    if previous >= 0 {
                        advance += self.glyph_kerning(previous, gid);
                    }
                    previous = gid;
                }
            }
            units += advance;
            if self.wider(units, width) {
                break;
            }
            i += 1;
        }
        i
    }

    /// Whether so many font units are wider than the width at the font's
    /// size, scaled as string_width scales them, so that the text
    /// string_width measures fits in its width
    fn wider(&self, units: i64, width: f64) -> bool {
        f(f(units as f64 * self.size) / self.units_per_em) > width
    }

    /// The run of the text, what string_width sums of it
    pub fn run(&self, text: &[u32]) -> TextRun {
        if let Some(glyphs) = self.ligated_runes(text) {
            return self.ligated_run(&glyphs);
        }
        let mut advance = 0;
        for &c in text {
            advance += self.advance(c);
        }
        let (mut kerning, mut first, mut last) = (0, -1, -1);
        if !self.kerns() {
            return TextRun { advance, kerning, first, last };
        }
        for &c in text {
            let (gid, drawn) = self.drawn_glyph(c);
            if !drawn {
                continue;
            }
            if first < 0 {
                first = gid;
            } else {
                kerning += self.glyph_kerning(last, gid);
            }
            last = gid;
        }
        TextRun { advance, kerning, first, last }
    }

    /// The run of the glyphs of a text with its ligatures, what
    /// ligated_advance sums of them
    fn ligated_run(&self, glyphs: &[LigatedGlyph]) -> TextRun {
        let mut r = TextRun { advance: 0, kerning: 0, first: -1, last: -1 };
        let kerns = self.kerns();
        for g in glyphs {
            r.advance += self.glyph_advance(g.gid);
            if r.first < 0 {
                r.first = g.gid;
            } else if kerns {
                r.kerning += self.glyph_kerning(r.last, g.gid);
            }
            r.last = g.gid;
        }
        r
    }

    pub fn join_runs(&self, a: TextRun, b: TextRun) -> TextRun {
        let mut kerning = a.kerning + b.kerning;
        if self.kerns() && a.last >= 0 && b.first >= 0 {
            kerning += self.glyph_kerning(a.last, b.first);
        }
        TextRun {
            advance: a.advance + b.advance,
            kerning,
            first: if a.first >= 0 { a.first } else { b.first },
            last: if b.last >= 0 { b.last } else { a.last },
        }
    }

    /// The width of a run at the size, or -1 when its units are too many to
    /// be summed exactly in float32
    pub fn run_width(&self, r: TextRun, font_size: f64) -> f64 {
        let units = r.advance + r.kerning;
        if r.advance >= 1 << 24 || r.kerning.abs() >= 1 << 24 || units.abs() >= 1 << 24 {
            return -1.0;
        }
        f(f(units as f64 * font_size) / self.units_per_em)
    }

    pub fn get_ascent(&self, size: f64) -> f64 {
        f(f(self.font_ascent * size) / self.units_per_em)
    }
    pub fn get_descent(&self, size: f64) -> f64 {
        f(f(-self.font_descent * size) / self.units_per_em)
    }
    pub fn get_line_gap(&self, size: f64) -> f64 {
        f(f(self.font_line_gap * size) / self.units_per_em)
    }
    pub fn get_underline_thickness(&self, size: f64) -> f64 {
        f(f(self.font_underline_thickness * size) / self.units_per_em)
    }
    pub fn get_underline_position(&self, size: f64) -> f64 {
        f(-f(f(self.font_underline_position * size) / self.units_per_em) + f(self.get_underline_thickness(size) / 2.0))
    }
    pub fn get_body_height(&self, size: f64) -> f64 {
        f(self.get_ascent(size) + self.get_descent(size))
    }

    pub(crate) fn advance_width_of(&self, c: u32) -> i64 {
        if is_joiner_or_rlm(c) || c == 0xfeff || is_ignorable(c) {
            return 0;
        }
        self.glyph_advance(self.glyph_of(c))
    }

    #[inline]
    pub fn record_glyph(&self, gid: i64) {
        self.program.borrow_mut().add(gid);
    }

    pub fn record_char(&self, c: u32, gid: i64) {
        if gid <= 0 || self.gid(c) != gid {
            return;
        }
        let mut program = self.program.borrow_mut();
        if program.ligature_texts.contains_key(&gid) {
            return; // The glyph copies as the ligature's letters, see record_char_drawn_as_another
        }
        program.record_first_char(gid, c);
    }

    /// The ligature's text recorded for the glyph is another than the
    /// character
    fn ligature_text_is_another(program: &FontProgram, gid: i64, c: u32) -> Option<bool> {
        program.ligature_texts.get(&gid).map(|text| text.chars().ne(char::from_u32(c)))
    }

    pub fn drawn_as_another(&self, c: u32) -> bool {
        let program = self.program.borrow();
        let own = self.gid(c);
        if let Some(another) = Self::ligature_text_is_another(&program, own, c) {
            return another;
        }
        is_another(program.first_char(own), c)
    }

    pub fn record_char_drawn_as_another(&self, c: u32, gid: i64) -> bool {
        let own = self.gid(c);
        // The glyph of a ligature drawn first for its letters, which the
        // ToUnicode map gives it: U+FB01 drawn after "fi" was is drawn as
        // itself, in a span, and not recorded, or every "fi" drawn copied as
        // U+FB01 (review of 11 December 2026)
        if let Some(another) = Self::ligature_text_is_another(&self.program.borrow(), own, c) {
            return another;
        }
        if gid > 0 && own == gid {
            return is_another(self.program.borrow_mut().record_first_char(gid, c), c);
        }
        is_another(self.program.borrow().first_char(own), c)
    }
}

fn check_embedding(otf: &OpenTypeFont) -> Result<(), String> {
    if otf.fs_type & 0x0200 != 0 {
        return Err(format!(
            "The font {} may not be embedded: its license allows its bitmaps alone to be embedded, and PDFjet embeds outlines. See \"Choosing a font you may embed\" in PDFjet's README.",
            otf.font_name
        ));
    }
    if otf.fs_type & 0x0002 != 0 && otf.fs_type & 0x000c == 0 {
        return Err(format!(
            "The font {} may not be embedded: its license asks for its maker's permission first. See \"Choosing a font you may embed\" in PDFjet's README.",
            otf.font_name
        ));
    }
    Ok(())
}

const FNV_PRIME: u64 = 0x100000001b3;

pub fn fold_checksum(hash: u64, value: i64) -> u64 {
    (hash ^ (value as u32 as u64)).wrapping_mul(FNV_PRIME)
}

fn checksum_of(font: &FontData) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    h = fold_checksum(h, font.units_per_em as i64);
    h = fold_checksum(h, font.advance_width.len() as i64);
    for &w in &font.advance_width {
        h = fold_checksum(h, w as i64);
    }
    for (b, block) in font.unicode_to_gid.blocks.iter().enumerate() {
        if let Some(block) = block {
            h = fold_checksum(h, b as i64);
            for &gid in block.iter() {
                h = fold_checksum(h, gid as i64);
            }
        }
    }
    h
}

fn is_another(first: i64, c: u32) -> bool {
    first >= 0 && first != c as i64 && !same_letters(first as u32, c)
}

fn same_letters(a: u32, b: u32) -> bool {
    letters_in(a) == letters_in(b)
}

/// letters_of, the character itself for none, without allocating: the
/// letters, and how many
fn letters_in(ch: u32) -> ([u32; 2], usize) {
    if (0xfef5..=0xfefc).contains(&ch) {
        let alefs = [0x0622, 0x0623, 0x0625, 0x0627];
        return ([alefs[((ch - 0xfef5) >> 1) as usize], 0x0644], 2);
    }
    if ch >= 0xfb50 {
        for row in FORMS.chunks(5) {
            if row[1..].contains(&ch) {
                return ([row[0], 0], 1);
            }
        }
    }
    ([ch, 0], 1)
}

/// The rule of fontOf by which a character is drawn in the font, not in the
/// fallback font
pub fn draws_in_font(font: &Font, fallback: &Font, c: u32) -> bool {
    font.has_glyph(c) || !fallback.has_glyph(c)
}

/// The font of the two that draws the character at i
pub fn font_of(fonts: &[Font], font: FontId, fallback: FontId, active: FontId, text: &[u32], i: usize) -> FontId {
    let mut cp = text[i];
    if i > 0 && is_nonspacing_mark(cp) && fonts[active].has_glyph(cp) {
        return active;
    }
    if is_joiner_or_rlm(cp) && i + 1 < text.len() {
        cp = text[i + 1];
    }
    if draws_in_font(&fonts[font], &fonts[fallback], cp) { font } else { fallback }
}

/// StringWidthUsingFallbackFont
pub fn string_width_fb(
    fonts: &[Font],
    font: FontId,
    fallback: FontId,
    font_size: f64,
    fallback_size: f64,
    text: &[u32],
) -> f64 {
    if fallback == font && fallback_size == font_size {
        return fonts[font].string_width(font_size, text);
    }
    let mut width = 0.0;
    let (mut active, mut size, mut start) = (font, font_size, 0);
    for i in 0..text.len() {
        let cf = font_of(fonts, font, fallback, active, text, i);
        if cf != active {
            width = f(width + fonts[active].string_width(size, &text[start..i]));
            start = i;
            active = cf;
            size = if active != font { fallback_size } else { font_size };
        }
    }
    f(width + fonts[active].string_width(size, &text[start..]))
}

/// The characters of a text, as code points
pub fn runes_of(text: &str) -> Vec<u32> {
    // ASCII, most text: its bytes are its characters, read without decoding
    if text.is_ascii() {
        return text.bytes().map(u32::from).collect();
    }
    text.chars().map(|c| c as u32).collect()
}

pub(crate) const FORMS: &[u32] = &[
    0x0623, 0xFE83, 0xFE84, 0x0623, 0x0623, 0x0628, 0xFE8F, 0xFE90, 0xFE92, 0xFE91, 0x062A, 0xFE95, 0xFE96, 0xFE98,
    0xFE97, 0x062B, 0xFE99, 0xFE9A, 0xFE9C, 0xFE9B, 0x062C, 0xFE9D, 0xFE9E, 0xFEA0, 0xFE9F, 0x062D, 0xFEA1, 0xFEA2,
    0xFEA4, 0xFEA3, 0x062E, 0xFEA5, 0xFEA6, 0xFEA8, 0xFEA7, 0x062F, 0xFEA9, 0xFEAA, 0x062F, 0x062F, 0x0630, 0xFEAB,
    0xFEAC, 0x0630, 0x0630, 0x0631, 0xFEAD, 0xFEAE, 0x0631, 0x0631, 0x0632, 0xFEAF, 0xFEB0, 0x0632, 0x0632, 0x0633,
    0xFEB1, 0xFEB2, 0xFEB4, 0xFEB3, 0x0634, 0xFEB5, 0xFEB6, 0xFEB8, 0xFEB7, 0x0635, 0xFEB9, 0xFEBA, 0xFEBC, 0xFEBB,
    0x0636, 0xFEBD, 0xFEBE, 0xFEC0, 0xFEBF, 0x0637, 0xFEC1, 0xFEC2, 0xFEC4, 0xFEC3, 0x0638, 0xFEC5, 0xFEC6, 0xFEC8,
    0xFEC7, 0x0639, 0xFEC9, 0xFECA, 0xFECC, 0xFECB, 0x063A, 0xFECD, 0xFECE, 0xFED0, 0xFECF, 0x0641, 0xFED1, 0xFED2,
    0xFED4, 0xFED3, 0x0642, 0xFED5, 0xFED6, 0xFED8, 0xFED7, 0x0643, 0xFED9, 0xFEDA, 0xFEDC, 0xFEDB, 0x0644, 0xFEDD,
    0xFEDE, 0xFEE0, 0xFEDF, 0x0645, 0xFEE1, 0xFEE2, 0xFEE4, 0xFEE3, 0x0646, 0xFEE5, 0xFEE6, 0xFEE8, 0xFEE7, 0x0647,
    0xFEE9, 0xFEEA, 0xFEEC, 0xFEEB, 0x0648, 0xFEED, 0xFEEE, 0x0648, 0x0648, 0x064A, 0xFEF1, 0xFEF2, 0xFEF4, 0xFEF3,
    0x0622, 0xFE81, 0xFE82, 0x0622, 0x0622, 0x0629, 0xFE93, 0xFE94, 0x0629, 0x0629, 0x0649, 0xFEEF, 0xFEF0, 0x0649,
    0x0649, 0x0621, 0xFE80, 0x0621, 0x0621, 0x0621, 0x0624, 0xFE85, 0xFE86, 0x0624, 0x0624, 0x0625, 0xFE87, 0xFE88,
    0x0625, 0x0625, 0x0626, 0xFE89, 0xFE8A, 0xFE8C, 0xFE8B, 0x0627, 0xFE8D, 0xFE8E, 0x0627, 0x0627, 0x067E, 0x067E,
    0xFB57, 0xFB59, 0xFB58, 0x0686, 0x0686, 0xFB7B, 0xFB7D, 0xFB7C, 0x0698, 0x0698, 0xFB8B, 0x0698, 0x0698, 0x06A9,
    0x06A9, 0xFB8F, 0xFB91, 0xFB90, 0x06AF, 0x06AF, 0xFB93, 0xFB95, 0xFB94, 0x06CC, 0x06CC, 0xFBFD, 0xFBFF, 0xFBFE,
    0x06C0, 0x06C0, 0xFBA5, 0x06C0, 0x06C0, 0x0679, 0x0679, 0xFB67, 0xFB69, 0xFB68, 0x0688, 0x0688, 0xFB89, 0x0688,
    0x0688, 0x0691, 0x0691, 0xFB8D, 0x0691, 0x0691, 0x06BA, 0x06BA, 0xFB9F, 0x06BA, 0x06BA, 0x06BE, 0x06BE, 0xFBAB,
    0xFBAD, 0xFBAC, 0x06C1, 0x06C1, 0xFBA7, 0xFBA9, 0xFBA8, 0x06D2, 0x06D2, 0xFBAF, 0x06D2, 0x06D2, 0x06D3, 0x06D3,
    0xFBB1, 0x06D3, 0x06D3, 0xFEF5, 0xFEF5, 0xFEF6, 0xFEF5, 0xFEF5, 0xFEF7, 0xFEF7, 0xFEF8, 0xFEF7, 0xFEF7, 0xFEF9,
    0xFEF9, 0xFEFA, 0xFEF9, 0xFEF9, 0xFEFB, 0xFEFB, 0xFEFC, 0xFEFB, 0xFEFB,
];

/// The letters an Arabic presentation form stands for
pub fn letters_of(ch: u32) -> Option<Vec<u32>> {
    let (letters, n) = letters_in(ch);
    if n == 1 && letters[0] == ch { None } else { Some(letters[..n].to_vec()) }
}

/// The letter of an Arabic isolated presentation form; 0 for any other
/// character
pub fn letter_of_isolated_form(ch: u32) -> u32 {
    if ch >= 0xfb50 {
        for row in FORMS.chunks(5) {
            if row[1] == ch {
                return row[0];
            }
        }
    }
    0
}
