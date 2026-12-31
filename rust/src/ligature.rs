//! The standard ligatures of a font, fi, fl, ffi and the others its
//! designer drew: the LigatureSubst lookups (type 4, and type 4 in an
//! extension lookup, type 7) of the liga feature of its GSUB table.
//! Font::set_ligatures(true) turns them on; off, which they are unless
//! asked for, nothing is read and nothing is slower. Contextual and
//! discretionary ligatures (calt, clig, dlig) are not read.
//!
//! The table is read when the ligatures are turned on, once for the bytes
//! of a font, within the same limit of work as the GPOS table, with the
//! same reader: GSUB has the script, feature and lookup lists of GPOS.

use crate::font::Font;
use crate::gpos::Table;
use crate::kerning::{default_features, grow};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// The most glyphs a ligature is read with: the ligatures of the fonts
/// PDFjet ships are of 2 to 4, and a component count of the table past it
/// is of no font
const MAX_LIGATURE_COMPONENTS: i64 = 16;

/// A ligature glyph and the glyphs after the first it stands for
struct Ligature {
    glyph: i64,
    components: Vec<i64>,
}

/// A LigatureSubst lookup: by the first glyph of a ligature, the ligatures
/// it begins, in the order of the font, which puts the one to prefer
/// first, ffi before ff
type LigatureLookup = HashMap<i64, Vec<Ligature>>;

/// The ligatures of a font, from its GSUB table
#[derive(Default)]
pub struct Ligatures {
    /// The liga feature's lookups, in their order
    lookups: Vec<LigatureLookup>,
    /// A bit for each glyph that begins a ligature of any lookup, so that
    /// text with none of them is drawn as it is without ligatures
    firsts: Vec<u64>,
    /// A bit for each glyph a ligature is drawn with
    glyphs: Vec<u64>,
    /// A bit for each glyph after the first of a ligature, so that a text
    /// can be measured a word at a time when no ligature takes in the space
    parts: Vec<u64>,
}

/// The GSUB table of the bytes of a font, its ligatures read the first
/// time they are turned on, and shared by the documents of the font
pub struct GsubCache {
    ligatures: OnceLock<Ligatures>,
    buf: Arc<[u8]>,
    offset: i64,
    length: i64,
    num_glyphs: i64,
}

impl GsubCache {
    pub fn new(buf: Arc<[u8]>, offset: i64, length: i64, num_glyphs: i64) -> GsubCache {
        GsubCache { ligatures: OnceLock::new(), buf, offset, length, num_glyphs }
    }

    /// The ligatures, read the first time
    pub fn read(&self) -> &Ligatures {
        self.ligatures.get_or_init(|| Ligatures::read(&self.buf, self.offset, self.length, self.num_glyphs))
    }
}

fn has_bit(bits: &[u64], gid: i64) -> bool {
    gid >= 0 && ((gid >> 6) as usize) < bits.len() && bits[(gid >> 6) as usize] & (1 << (gid & 63)) != 0
}

impl Ligatures {
    /// The ligatures of the GSUB table of the font's bytes, at its offset
    /// and of its length
    pub fn read(buf: &[u8], offset: i64, length: i64, num_glyphs: i64) -> Ligatures {
        let mut t = Table::new(buf, offset, length, num_glyphs);
        let mut l = Ligatures::default();
        l.read_liga_feature(&mut t);
        l
    }

    /// No ligature was read
    pub fn is_empty(&self) -> bool {
        self.lookups.is_empty()
    }

    /// A ligature begins with the glyph
    #[inline]
    fn begins(&self, gid: i64) -> bool {
        has_bit(&self.firsts, gid)
    }

    /// A ligature is drawn of the glyph: it begins one, or is one of the
    /// glyphs after the first
    pub fn takes_in(&self, gid: i64) -> bool {
        self.begins(gid) || has_bit(&self.parts, gid)
    }

    /// The glyph is drawn for a ligature
    #[inline]
    pub fn is_ligature(&self, gid: i64) -> bool {
        has_bit(&self.glyphs, gid)
    }

    /// The bit of the glyph set; false, with nothing set, when there is not
    /// the work left for the words it adds to the bits
    fn mark(t: &mut Table, bits: &mut Vec<u64>, gid: i64) -> bool {
        let words = bits.len() as i64;
        if gid >> 6 >= words {
            if !grow(t, words, (gid >> 6) + 1, 1) {
                return false;
            }
            bits.resize(((gid >> 6) + 1) as usize, 0);
        }
        bits[(gid >> 6) as usize] |= 1 << (gid & 63);
        true
    }

    /// The lookups of the liga feature of every script's default language,
    /// as the kerning reads those of kern
    fn read_liga_feature(&mut self, g: &mut Table) {
        if g.end - g.start < 10 {
            return;
        }
        let feature_list = g.start + g.u16(g.start + 6);
        let lookup_list = g.start + g.u16(g.start + 8);
        let feature_count = g.u16(feature_list);
        let lookup_count = g.u16(lookup_list);
        let defaults = default_features(g, feature_count);
        let mut liga = vec![false; lookup_count as usize];
        let mut i = 0;
        while i < feature_count && g.work > 0 {
            g.work -= 1;
            let k = i;
            i += 1;
            if !defaults[k as usize] {
                continue;
            }
            let record = feature_list + 2 + 6 * k;
            if g.u16(record) != 0x6c69 || g.u16(record + 2) != 0x6761 {
                continue; // "liga"
            }
            let feature = feature_list + g.u16(record + 4);
            let n = g.u16(feature + 2).min(g.work);
            g.work -= n;
            for j in 0..n {
                let index = g.u16(feature + 4 + 2 * j);
                if index < lookup_count {
                    liga[index as usize] = true;
                }
            }
        }
        let mut i = 0;
        while i < lookup_count && g.work > 0 {
            let k = i;
            i += 1;
            if !liga[k as usize] {
                continue;
            }
            let lookup = lookup_list + g.u16(lookup_list + 2 + 2 * k);
            let lookup_type = g.u16(lookup);
            let count = g.u16(lookup + 4);
            let mut ligatures = LigatureLookup::new();
            // A subtable the lookup names again is read once: the second
            // time it has no ligature the first did not
            let mut read = HashSet::new();
            let mut j = 0;
            while j < count && g.work > 0 {
                g.work -= 1;
                let mut sub = lookup + g.u16(lookup + 6 + 2 * j);
                let mut ty = lookup_type;
                j += 1;
                if ty == 7 {
                    // An extension lookup holds the subtable at an offset of
                    // 32 bits, read unsigned, as GPOS's extension lookups are
                    ty = g.u16(sub + 2);
                    let ext = g.u16(sub + 4) * 65536 + g.u16(sub + 6);
                    if ext >= g.end - sub {
                        continue;
                    }
                    sub += ext;
                }
                if ty != 4 || read.contains(&sub) || g.u16(sub) != 1 {
                    continue;
                }
                read.insert(sub);
                self.read_ligature_subst(g, sub, &mut ligatures);
            }
            if !ligatures.is_empty() {
                self.lookups.push(ligatures);
            }
        }
    }

    /// A LigatureSubst subtable, format 1, read into the lookup's
    /// ligatures: of each glyph of its coverage table, its ligature set,
    /// after those of the earlier subtables of the lookup that cover the
    /// glyph, as a lookup tries its subtables in their order until one
    /// applies: fi in one and ffi in the next, both are drawn
    fn read_ligature_subst(&mut self, g: &mut Table, sub: i64, lookup: &mut LigatureLookup) {
        let is_glyph = |g: &Table, gid: i64| g.num_glyphs <= 0 || gid < g.num_glyphs;
        let firsts = g.coverage_glyphs(sub + g.u16(sub + 2));
        let set_count = g.u16(sub + 4);
        for (i, &first) in firsts.iter().enumerate() {
            let i = i as i64;
            if i >= set_count || g.work <= 0 {
                return;
            }
            if !is_glyph(g, first) {
                continue;
            }
            let set = sub + g.u16(sub + 6 + 2 * i);
            let count = g.u16(set).min(g.work);
            g.work -= count;
            let mut list = Vec::new();
            for j in 0..count {
                let at = set + g.u16(set + 2 + 2 * j);
                let glyph = g.u16(at);
                let component_count = g.u16(at + 2);
                if !(2..=MAX_LIGATURE_COMPONENTS).contains(&component_count) || !is_glyph(g, glyph) {
                    continue;
                }
                g.work -= component_count;
                let components: Vec<i64> = (0..component_count - 1).map(|k| g.u16(at + 4 + 2 * k)).collect();
                // Each component marked in parts, in the order of Go's reader,
                // so that the work left reads the same ligatures
                let valid = components.iter().all(|&c| is_glyph(g, c) && Self::mark(g, &mut self.parts, c));
                if !valid || !Self::mark(g, &mut self.glyphs, glyph) {
                    continue;
                }
                list.push(Ligature { glyph, components });
            }
            if !list.is_empty() && Self::mark(g, &mut self.firsts, first) {
                lookup.entry(first).or_default().extend(list);
            }
        }
    }
}

/// A glyph drawn and the characters it is drawn for, those of the text from
/// start to end, more than one for a ligature
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LigatedGlyph {
    pub gid: i64,
    pub start: usize,
    pub end: usize,
}

/// The first of the ligatures that the glyphs from i are drawn of: its
/// glyphs after the first, with no break before any of them
fn ligature_at<'a>(
    ligatures: Option<&'a Vec<Ligature>>,
    glyphs: &[LigatedGlyph],
    breaks: &[bool],
    i: usize,
) -> Option<&'a Ligature> {
    ligatures?.iter().find(|lig| {
        let n = lig.components.len();
        i + n < glyphs.len()
            && lig.components.iter().enumerate().all(|(k, &c)| !breaks[i + 1 + k] && glyphs[i + 1 + k].gid == c)
    })
}

/// A ligature can be drawn for the character: a Latin, Greek, Cyrillic or
/// Armenian letter, a digit or a sign of left to right text, below the
/// Hebrew block or among the Latin and Greek ones after it. The letters of the
/// other scripts are drawn as shaping places them, and a mark is placed by
/// the GPOS table, so neither is drawn in a ligature
#[inline]
pub fn is_ligatable(c: u32) -> bool {
    c < 0x0590 || (0x1e00..=0x1fff).contains(&c)
}

impl Font {
    /// The glyphs the text is drawn with, its ligatures drawn; None when no
    /// ligature is drawn in it. A character that is not drawn, as a soft
    /// hyphen, and one that is not is_ligatable, ends the run of glyphs a
    /// ligature is drawn of
    pub(crate) fn ligated(&self, l: &Ligatures, runes: &[u32]) -> Option<Vec<LigatedGlyph>> {
        let found = runes.iter().any(|&c| {
            let (gid, drawn) = self.drawn_glyph(c);
            drawn && is_ligatable(c) && l.begins(gid)
        });
        if !found {
            return None;
        }
        let mut glyphs: Vec<LigatedGlyph> = Vec::with_capacity(runes.len());
        // A glyph that ends the run of glyphs a ligature is drawn of before
        // it: one after a character not drawn, and one of a character, or
        // after one, that is not is_ligatable
        let mut breaks: Vec<bool> = Vec::with_capacity(runes.len());
        let mut broken = false;
        for (i, &c) in runes.iter().enumerate() {
            let (gid, drawn) = self.drawn_glyph(c);
            if !drawn {
                broken = true;
                continue;
            }
            glyphs.push(LigatedGlyph { gid, start: i, end: i + 1 });
            breaks.push(broken || !is_ligatable(c));
            broken = !is_ligatable(c);
        }
        let mut ligated = false;
        // Each lookup in one pass over the glyphs, a ligature written in place
        // of the glyphs it is drawn of: the glyphs taken out of the vector for
        // each ligature made the text's time the square of its length, 66 s
        // for 700,000 characters (11 December 2026)
        for lookup in &l.lookups {
            let mut w = 0;
            let mut i = 0;
            while i < glyphs.len() {
                let g = glyphs[i];
                // Most glyphs begin no ligature: the bit of the glyph, before
                // the lookup's map is looked in
                if l.begins(g.gid)
                    && is_ligatable(runes[g.start])
                    && let Some(lig) = ligature_at(lookup.get(&g.gid), &glyphs, &breaks, i)
                {
                    let n = lig.components.len();
                    glyphs[w] = LigatedGlyph { gid: lig.glyph, start: g.start, end: glyphs[i + n].end };
                    breaks[w] = breaks[i];
                    w += 1;
                    i += n + 1;
                    ligated = true;
                    continue;
                }
                glyphs[w] = g;
                breaks[w] = breaks[i];
                w += 1;
                i += 1;
            }
            glyphs.truncate(w);
            breaks.truncate(w);
        }
        ligated.then_some(glyphs)
    }

    /// ligated of the text drawn with the font, when its ligatures are on
    /// and the text needs no shaping, which places its glyphs as they are
    pub fn ligated_runes(&self, runes: &[u32]) -> Option<Vec<LigatedGlyph>> {
        let l = self.ligatures_read()?;
        if crate::page::needs_shaping(self, runes) {
            return None;
        }
        self.ligated(l, runes)
    }

    /// The advance of the glyphs, with their kerning, in font units, as
    /// string_width measures text drawn with ligatures
    pub fn ligated_advance(&self, glyphs: &[LigatedGlyph]) -> i64 {
        let kerns = self.kerns();
        let mut advance = 0;
        for (i, g) in glyphs.iter().enumerate() {
            advance += self.glyph_advance(g.gid);
            if kerns && i > 0 {
                advance += self.glyph_kerning(glyphs[i - 1].gid, g.gid);
            }
        }
        advance
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::{f, runes_of};
    use crate::pdf::{Pdf, PdfOptions, joined};
    use crate::text_line::TextLine;
    use std::io::Read;

    const SERIF: &str = "testdata/fonts/SourceSerif4/SourceSerif4-Regular.ttf";
    const PLEX: &str = "fonts/IBMPlexSans/IBMPlexSans-Regular.otf";

    fn bytes(path: &str) -> Arc<[u8]> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap().into()
    }

    fn font(path: &str, ligatures: bool) -> Font {
        let mut font = Font::new(&[], bytes(path), 1).unwrap();
        font.set_ligatures(ligatures);
        font
    }

    /// The glyphs the text is drawn with, its ligatures drawn, or the glyphs
    /// of its characters when it has none
    fn ligated_gids(font: &Font, text: &str) -> Vec<i64> {
        let runes = runes_of(text);
        if let Some(glyphs) = font.ligated_runes(&runes) {
            return glyphs.iter().map(|g| g.gid).collect();
        }
        runes.iter().map(|&c| font.drawn_glyph(c)).filter(|&(_, drawn)| drawn).map(|(gid, _)| gid).collect()
    }

    /// The glyphs of hb-shape --features=-kern,-calt,-clig,-ccmp,-locl,-mark,-mkmk,-rlig,-dlig,-rclt:
    /// HarfBuzz with the liga feature alone
    #[test]
    fn ligatures_as_harfbuzz_draws_them() {
        let serif = font(SERIF, true);
        let plex = font(PLEX, true);
        let cases: [(&Font, &str, &[i64]); 5] = [
            (&serif, "office affluent fjord", &[42, 422, 30, 32, 1, 28, 424, 48, 32, 41, 47, 1, 418, 42, 45, 31]),
            (&serif, "fifty-fifth flight", &[417, 420, 52, 502, 417, 420, 35, 1, 419, 36, 34, 35, 47]),
            (&serif, "Afterward", &[2, 420, 32, 45, 50, 28, 45, 31]),
            (&serif, "ffl ffi ff fi fl ft fj", &[424, 1, 422, 1, 421, 1, 417, 1, 419, 1, 420, 1, 418]),
            (&plex, "office fifty", &[18, 7, 194, 4, 6, 993, 194, 7, 23, 28]),
        ];
        for (font, text, want) in cases {
            assert_eq!(ligated_gids(font, text), want, "{text:?}");
        }
    }

    /// Off unless turned on, and off again: the text drawn with the glyphs
    /// of its characters
    #[test]
    fn ligatures_off_by_default() {
        let mut font = font(SERIF, false);
        let office = runes_of("office");
        assert!(font.ligated_runes(&office).is_none(), "ligatures drawn without set_ligatures(true)");
        font.set_ligatures(true);
        assert!(font.ligated_runes(&office).is_some(), "no ligature with set_ligatures(true)");
        font.set_ligatures(false);
        assert!(font.ligated_runes(&office).is_none(), "ligatures drawn after set_ligatures(false)");
    }

    /// A character not drawn, as a soft hyphen, ends the run of a ligature,
    /// and so do the letters of other scripts; marks are drawn as shaping
    /// places them
    #[test]
    fn ligatures_where_they_are_not() {
        let font = font(SERIF, true);
        for text in ["of\u{ad}fice", "f\u{200c}i", "fi\u{301}", "abc", ""] {
            let runes = runes_of(text);
            for g in font.ligated_runes(&runes).unwrap_or_default() {
                let over: String = runes[g.start..g.end].iter().filter_map(|&c| char::from_u32(c)).collect();
                assert!(
                    g.end - g.start == 1 || !over.contains(['\u{ad}', '\u{200c}', '\u{301}']),
                    "{text:?}: a ligature over {over:?}"
                );
            }
        }
        // The soft hyphen: f, then fi
        assert_eq!(ligated_gids(&font, "of\u{ad}fice"), [42, 33, 417, 30, 32]);
    }

    /// string_width and get_fit_chars measure the text as it is drawn: the
    /// ligature's advance, not its letters'
    #[test]
    fn ligatures_measured() {
        let mut font = font(SERIF, false);
        font.size = 10.0;
        let office = runes_of("office");
        let without = font.string_width(10.0, &office);
        font.set_ligatures(true);
        let with = font.string_width(10.0, &office);
        let glyphs = font.ligated_runes(&office).unwrap();
        let units: i64 = glyphs.iter().map(|g| font.glyph_advance(g.gid)).sum();
        assert_eq!(with, f(f(units as f64 * 10.0) / font.units_per_em));
        assert_ne!(with, without, "the same width with ligatures as without");
        // "office" fits whole in its width; in the room of "o" and part of
        // the ffi, only "o"
        assert_eq!(font.get_fit_chars(&office, with), 6);
        let o = font.string_width(10.0, &runes_of("o"));
        assert_eq!(font.get_fit_chars(&office, f(o + 0.5)), 1, "the ffi fits whole or not");
        // In no room nothing fits, a soft hyphen before a ligature either,
        // as without ligatures
        assert_eq!(font.get_fit_chars(&runes_of("\u{ad}office"), -1.0), 0, "fit in no room");
        let offi = font.string_width(10.0, &runes_of("offi"));
        assert_eq!(font.get_fit_chars(&office, offi), 4);
    }

    /// The text string_width measures fits whole in its width, and not in
    /// the width one float below it: get_fit_chars scaled the width into font
    /// units, where it was rounded below their sum at times, and the last
    /// character did not fit, one string in a hundred (the ligature fuzzing
    /// of 11 December 2026). Each of these did not, as in the other ports
    #[test]
    fn the_text_fits_whole_in_the_width_string_width_measures() {
        let mut serif = font(SERIF, true);
        serif.size = 9.5;
        let mut plex = font(PLEX, false);
        plex.size = 9.5;
        for (font, text) in [(&serif, "aj"), (&serif, "TAt"), (&plex, "Vi"), (&plex, "Tl")] {
            let runes = runes_of(text);
            let width = font.string_width(9.5, &runes);
            assert_eq!(font.get_fit_chars(&runes, width), runes.len(), "{text}");
            let less = (width as f32).next_down() as f64;
            assert_eq!(font.get_fit_chars(&runes, less), runes.len() - 1, "{text}");
        }
    }

    /// Kerned with the letters around it as the font kerns its glyph
    #[test]
    fn ligatures_kerned() {
        let mut font = font(SERIF, true);
        font.set_kern_pairs(true);
        font.size = 10.0;
        let toffi = runes_of("Toffi");
        let glyphs = font.ligated_runes(&toffi).unwrap();
        let want = f(f(font.ligated_advance(&glyphs) as f64 * 10.0) / font.units_per_em);
        assert_eq!(font.string_width(10.0, &toffi), want);
        let g = font.gpos.as_ref().unwrap();
        let k = g.kerning.get().unwrap();
        assert_eq!(font.glyph_kerning(glyphs[0].gid, glyphs[1].gid), k.pair(glyphs[0].gid, glyphs[1].gid));
    }

    /// The streams of the PDF, inflated, one after the other
    fn inflated(pdf: &[u8]) -> String {
        let mut all = String::new();
        let mut at = 0;
        while let Some(i) = find(pdf, b"stream", at) {
            let mut start = i + 6;
            if pdf.get(start) == Some(&b'\r') {
                start += 1;
            }
            if pdf.get(start) != Some(&b'\n') {
                at = start;
                continue;
            }
            start += 1;
            let Some(end) = find(pdf, b"endstream", start) else { break };
            let mut out = String::new();
            if flate2::read::ZlibDecoder::new(&pdf[start..end]).read_to_string(&mut out).is_ok() {
                all += &out;
            }
            at = end + 9;
        }
        all
    }

    fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        haystack.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| i + from)
    }

    /// The glyph of a ligature is copied as its letters, through the
    /// ToUnicode map, and one drawn for other text than its first is in a
    /// span of its own text
    #[test]
    fn ligatures_copied_as_their_letters() {
        let mut pdf = Pdf::new(PdfOptions {
            create_date: Some("2026-12-11T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            ligatures: true,
            ..PdfOptions::default()
        });
        pdf.set_title("Ligatures");
        let id = pdf.add_font(bytes(SERIF)).unwrap();
        let page = pdf.new_page(612.0, 792.0).unwrap();
        let mut line = TextLine::new(id, 12.0, "office affluent \u{fb01} fifty");
        line.set_location(50.0, 50.0);
        line.draw_on(&mut pdf.page(page));
        let streams = inflated(&joined(pdf.complete().unwrap())).to_lowercase();
        for want in ["<01a6> <006600660069>", "<01a8> <00660066006c>", "<01a1> <fb01>"] {
            assert!(streams.contains(want), "no {want} in the ToUnicode map");
        }
        // U+FB01 was drawn first with the glyph of fi, which is copied as
        // it: the fi of fifty is in a span of its own text
        assert!(streams.contains("/actualtext <feff00660069>"), "no span of fi");
    }

    /// U+FB01 drawn after "fi" was drawn as the ligature's glyph is drawn in
    /// a span of its own: the glyph copies as the letters it was first drawn
    /// for, and every "fi" before is not copied as U+FB01 (review of 11
    /// December 2026)
    #[test]
    fn ligatures_their_form_drawn_after_them() {
        let mut pdf = Pdf::new(PdfOptions {
            create_date: Some("2026-12-11T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            ligatures: true,
            ..PdfOptions::default()
        });
        pdf.set_title("Ligatures");
        let id = pdf.add_font(bytes(PLEX)).unwrap();
        let page = pdf.new_page(612.0, 792.0).unwrap();
        for (text, y) in [("final figure", 100.0), ("\u{fb01}", 200.0)] {
            let mut line = TextLine::new(id, 12.0, text);
            line.set_location(50.0, y);
            line.draw_on(&mut pdf.page(page));
        }
        let streams = inflated(&joined(pdf.complete().unwrap())).to_lowercase();
        assert!(streams.contains("<00c2> <00660069>"), "the glyph of fi not copied as f, i");
        assert!(streams.contains("/span <</actualtext <fefffb01>>> bdc"), "U+FB01 not drawn in a span of its own");
    }

    /// The glyph of a ligature past the glyphs of the character map, where
    /// fonts often put them, is copied as its letters too: IBM Plex Sans of
    /// the letters of "office" alone, made by pyftsubset, its fi glyph 6 and
    /// its character map to glyph 5
    #[test]
    fn ligatures_past_the_character_map() {
        let mut pdf = Pdf::new(PdfOptions {
            create_date: Some("2026-12-11T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            ligatures: true,
            ..PdfOptions::default()
        });
        pdf.set_title("Ligatures");
        let id = pdf.add_font(bytes("testdata/fonts/IBMPlexSans-office/IBMPlexSans-office.otf")).unwrap();
        assert_eq!(pdf.fonts[id].unicode_of.len(), 6);
        let page = pdf.new_page(612.0, 792.0).unwrap();
        let mut line = TextLine::new(id, 12.0, "office");
        line.set_location(50.0, 50.0);
        line.draw_on(&mut pdf.page(page));
        let streams = inflated(&joined(pdf.complete().unwrap())).to_lowercase();
        assert!(streams.contains("<0006> <00660069>"), "the fi past the character map not in the map");
    }

    /// A GSUB table of one liga lookup of LigatureSubst subtables, each of a
    /// ligature: its first glyph, the ligature's glyph and the components
    /// after the first
    fn gsub_of(subtables: &[&[u16]]) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        let u16s = |b: &mut Vec<u8>, values: &[u16]| values.iter().for_each(|v| b.extend(v.to_be_bytes()));
        u16s(&mut b, &[1, 0, 10, 30, 44]); // Version, ScriptList, FeatureList, LookupList
        u16s(&mut b, &[1]);
        b.extend(b"DFLT"); // ScriptList at 10
        u16s(&mut b, &[8, 4, 0, 0, 0xFFFF, 1, 0]); // Its Script, at 18, its LangSys at 22: feature 0
        u16s(&mut b, &[1]);
        b.extend(b"liga"); // FeatureList at 30
        u16s(&mut b, &[8, 0, 1, 0, 1, 4, 4, 0, subtables.len() as u16]); // Feature: lookup 0; Lookup at 48, type 4
        let mut at = 6 + 2 * subtables.len();
        for s in subtables {
            u16s(&mut b, &[at as u16]);
            at += 22 + 2 * (s.len() - 2);
        }
        for s in subtables {
            u16s(&mut b, &[1, 8, 1, 14, 1, 1, s[0], 1, 4, s[1], s.len() as u16 - 1]);
            u16s(&mut b, &s[2..]);
        }
        b
    }

    /// A lookup tries its subtables in their order until one applies: fi in
    /// the first and ffi in the second, both are read, fi first
    #[test]
    fn ligatures_of_two_subtables() {
        let gsub = gsub_of(&[&[1, 10, 2], &[1, 11, 1, 2]]); // f=1, i=2: fi=10, ffi=11
        let l = Ligatures::read(&gsub, 0, gsub.len() as i64, 20);
        assert_eq!(l.lookups.len(), 1);
        let of_f: Vec<(i64, Vec<i64>)> = l.lookups[0][&1].iter().map(|g| (g.glyph, g.components.clone())).collect();
        assert_eq!(of_f, [(10, vec![2]), (11, vec![1, 2])]);
    }

    /// The document's "ligatures": every font drawn with them, "office" in
    /// Plex Sans with its fi, a glyph fewer; off by default; anything but
    /// true or false refused, in a document and in a request
    #[test]
    fn ligatures_of_the_document() {
        use std::collections::HashMap;
        let loader = |name: &str| -> Result<Arc<[u8]>, String> {
            let family = name.split('-').next().unwrap_or("");
            Ok(bytes(&format!("fonts/{family}/{name}.otf")))
        };
        let options = || PdfOptions {
            create_date: Some("2026-12-11T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            ..PdfOptions::default()
        };
        let none = HashMap::new();
        let write = |ligatures: &str| {
            let doc =
                format!(r#"{{"title": "t", "language": "en-US"{ligatures}, "content": [{{"paragraph": "office"}}]}}"#);
            crate::flow::write_json(doc.as_bytes(), &none, &none, &loader, &HashMap::new(), options()).map(joined)
        };
        let off = inflated(&write("").unwrap()).to_lowercase();
        assert!(!off.contains("<00660069>"), "a ligature without ligatures");
        assert_eq!(inflated(&write(r#", "ligatures": false"#).unwrap()).to_lowercase(), off);
        let on = inflated(&write(r#", "ligatures": true"#).unwrap()).to_lowercase();
        assert!(on.contains("<00660069>"), "no fi in {on}");
        assert_eq!(write(r#", "ligatures": "yes""#).err().as_deref(), Some("ligatures: true or false"));
        let request = br#"{"ligatures": 1, "document": {"pages": []}}"#;
        let refused = crate::request::write_request(request, &loader, &|_| true, options());
        assert_eq!(refused.err().as_deref(), Some("ligatures: true or false"));
    }

    /// The document's "kerning": off by default, "AV" in Plex Sans drawn
    /// letter by letter; true draws it with the pair's adjustment, a TJ;
    /// anything but true or false refused, in a document and in a request
    #[test]
    fn kerning_of_the_document() {
        use std::collections::HashMap;
        let loader = |name: &str| -> Result<Arc<[u8]>, String> {
            let family = name.split('-').next().unwrap_or("");
            Ok(bytes(&format!("fonts/{family}/{name}.otf")))
        };
        let options = || PdfOptions {
            create_date: Some("2026-12-13T00:00:00Z".into()),
            uuid: Some("0".repeat(32)),
            ..PdfOptions::default()
        };
        let none = HashMap::new();
        let write = |kerning: &str| {
            let doc =
                format!(r#"{{"title": "t", "language": "en-US"{kerning}, "content": [{{"paragraph": "AVAV To"}}]}}"#);
            crate::flow::write_json(doc.as_bytes(), &none, &none, &loader, &HashMap::new(), options()).map(joined)
        };
        let off = inflated(&write("").unwrap());
        assert!(!off.contains("] TJ"), "kerning by default in {off}");
        assert_eq!(inflated(&write(r#", "kerning": false"#).unwrap()), off);
        let on = inflated(&write(r#", "kerning": true"#).unwrap());
        assert!(on.contains("] TJ"), "no kerning with kerning true in {on}");
        assert_eq!(write(r#", "kerning": "no""#).err().as_deref(), Some("kerning: true or false"));
        let request = br#"{"kerning": 0, "document": {"pages": []}}"#;
        let refused = crate::request::write_request(request, &loader, &|_| true, options());
        assert_eq!(refused.err().as_deref(), Some("kerning: true or false"));
    }
}
