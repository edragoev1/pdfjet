//! The rvrn feature of a variable font, its required variation alternates:
//! glyphs that the font swaps for others at some values of its axes, with
//! the FeatureVariations of its GSUB table, where the outlines alone cannot
//! make the change. Fraunces draws its "wonky" h, m, n and s by default and
//! swaps them for upright ones when WONK is off, and at its smallest optical
//! sizes. A shaper applies rvrn at the font's coordinates before any other
//! feature; an instance, which has no coordinates, has it applied once: its
//! cmap maps each character to the glyph rvrn swaps in, so that PDFjet
//! draws, kerns and joins in ligatures the glyph a browser draws. OpenType
//! 1.9, GSUB: FeatureVariations, ConditionSet, FeatureTableSubstitution;
//! rvrn in the feature registry. As pdfjet's src/varrvrn.go, byte for byte.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{R, Sfnt, bad};

/// The cmap of the instance, when the font's rvrn feature swaps glyphs at
/// the coordinates, normalized after avar in the order of the fvar axes;
/// None when it swaps none and the font's cmap stays as it is. A font whose
/// GSUB or cmap cannot be read keeps its cmap too: rvrn is a refinement,
/// never a reason to refuse the font.
pub(super) fn rvrn_cmap(gsub: Option<Sfnt>, cmap: Option<Sfnt>, maxp: Option<Sfnt>, coords: &[f64]) -> Option<Vec<u8>> {
    let (gsub, cmap, maxp) = (gsub?, cmap?, maxp?);
    let swap = substitutions(gsub, coords, maxp.u16(4).ok()?).ok()?;
    if swap.is_empty() {
        return None;
    }
    let mut mapped = read_unicode_cmap(cmap).ok()?;
    let mut changed = false;
    for m in mapped.iter_mut() {
        if let Some(&to) = swap.get(&m.1) {
            m.1 = to;
            changed = true;
        }
    }
    if changed { Some(write_unicode_cmap(&mapped)) } else { None }
}

/// The work the rvrn feature may take, per byte of the GSUB table, past a
/// floor: the conditions checked, the glyphs looked up and the glyphs of the
/// coverages read. Fraunces takes a few thousand; a GSUB made to take more,
/// as one with thousands of lookups that each pass over every glyph, has its
/// rvrn left out, and the font is kept as it is. As Go.
const WORK_PER_BYTE: i64 = 16;
const WORK_FLOOR: i64 = 1 << 20;

/// The work left to the rvrn feature
struct Work(i64);

impl Work {
    fn spend(&mut self, n: i64) -> R<()> {
        self.0 -= n;
        if self.0 < 0 {
            return bad("a GSUB table whose rvrn takes more work than its size allows");
        }
        Ok(())
    }
}

/// The glyphs the rvrn feature swaps at the coordinates. The first
/// FeatureVariation record whose conditions the coordinates meet replaces
/// the lookups of the features it names; the lookups of each rvrn feature
/// then apply in the order of the lookup list, each to the glyphs the ones
/// before it left. Only single substitutions are applied, which are what
/// rvrn holds.
fn substitutions(gsub: Sfnt, coords: &[f64], num_glyphs: i64) -> R<BTreeMap<i64, i64>> {
    let mut swap = BTreeMap::new();
    if gsub.u16(0)? != 1 {
        return Ok(swap);
    }
    let mut work = Work(WORK_PER_BYTE * gsub.len() + WORK_FLOOR);
    let feature_list = gsub.u16(6)?;
    let lookup_list = gsub.u16(8)?;
    // The rvrn features, by their index in the feature list, with the
    // offsets of their feature tables
    let mut features: BTreeMap<i64, i64> = BTreeMap::new();
    let count = gsub.u16(feature_list)?;
    for i in 0..count {
        let record = feature_list + 2 + 6 * i;
        if gsub.slice(record, record + 4)?.0 == b"rvrn" {
            features.insert(i, feature_list + gsub.u16(record + 4)?);
        }
    }
    if features.is_empty() {
        return Ok(swap);
    }
    if gsub.u16(2)? >= 1 {
        let variations = gsub.u32(10)?;
        if variations != 0 {
            for (index, at) in matched_feature_tables(gsub, variations, coords, &mut work)? {
                if let Some(f) = features.get_mut(&index) {
                    *f = at;
                }
            }
        }
    }
    let mut lookups = BTreeSet::new();
    for &at in features.values() {
        let n = gsub.u16(at + 2)?;
        for j in 0..n {
            lookups.insert(gsub.u16(at + 4 + 2 * j)?);
        }
    }
    for index in lookups {
        if index >= gsub.u16(lookup_list)? {
            return bad("a lookup index past the GSUB lookup list");
        }
        let lookup = lookup_list + gsub.u16(lookup_list + 2 + 2 * index)?;
        apply_single_lookup(gsub, lookup, num_glyphs, &mut swap, &mut work)?;
    }
    swap.retain(|from, to| from != to);
    Ok(swap)
}

/// Of the first FeatureVariation record whose condition set the
/// coordinates meet, the offsets in GSUB of the feature tables that replace
/// the features of the feature list, by their index; none when no record
/// matches.
fn matched_feature_tables(gsub: Sfnt, variations: i64, coords: &[f64], work: &mut Work) -> R<BTreeMap<i64, i64>> {
    let mut tables = BTreeMap::new();
    if gsub.u16(variations)? != 1 {
        return Ok(tables);
    }
    let records = gsub.u32(variations + 4)?;
    for i in 0..records {
        let record = variations + 8 + 8 * i;
        let condition_set = gsub.u32(record)?;
        if condition_set != 0 && !conditions_met(gsub, variations + condition_set, coords, work)? {
            continue;
        }
        let substitution = gsub.u32(record + 4)?;
        if substitution != 0 {
            let at = variations + substitution;
            let n = gsub.u16(at + 4)?;
            for j in 0..n {
                tables.insert(gsub.u16(at + 6 + 6 * j)?, at + gsub.u32(at + 8 + 6 * j)?);
            }
        }
        return Ok(tables);
    }
    Ok(tables)
}

/// Whether the coordinates meet each condition of the set: a value of its
/// axis in its range, bounds included. A condition of a format other than
/// 1, the only one OpenType defines, or of an axis the font has not, is not
/// met, as the specification asks.
fn conditions_met(gsub: Sfnt, set: i64, coords: &[f64], work: &mut Work) -> R<bool> {
    let n = gsub.u16(set)?;
    for i in 0..n {
        work.spend(1)?;
        let at = set + gsub.u32(set + 2 + 4 * i)?;
        if gsub.u16(at)? != 1 {
            return Ok(false);
        }
        let axis = gsub.u16(at + 2)? as usize;
        if axis >= coords.len() {
            return Ok(false);
        }
        let v = coords[axis];
        if v < gsub.f2dot14(at + 4)? || v > gsub.f2dot14(at + 6)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Applies a lookup of single substitutions, of type 1 or of type 7 that
/// extends one, to the glyphs: a glyph already swapped is looked up as the
/// glyph it became, and the first subtable that covers it swaps it. A
/// subtable of another type is passed over, and a substitute past the
/// glyphs of the font is not taken.
fn apply_single_lookup(
    gsub: Sfnt,
    lookup: i64,
    num_glyphs: i64,
    swap: &mut BTreeMap<i64, i64>,
    work: &mut Work,
) -> R<()> {
    let lookup_type = gsub.u16(lookup)?;
    let mut subtables = Vec::new();
    let n = gsub.u16(lookup + 4)?;
    for i in 0..n {
        let mut at = lookup + gsub.u16(lookup + 6 + 2 * i)?;
        let mut kind = lookup_type;
        if kind == 7 {
            if gsub.u16(at)? != 1 {
                continue;
            }
            kind = gsub.u16(at + 2)?;
            at += gsub.u32(at + 4)?;
        }
        if kind == 1 {
            subtables.push(single_substitutions(gsub, at, work)?);
        }
    }
    if subtables.is_empty() {
        return Ok(());
    }
    work.spend(num_glyphs * subtables.len() as i64)?; // each glyph is looked up in each subtable
    for from in 0..num_glyphs {
        let now = swap.get(&from).copied().unwrap_or(from);
        for subst in &subtables {
            if let Some(&to) = subst.get(&now) {
                if to < num_glyphs {
                    swap.insert(from, to);
                }
                break;
            }
        }
    }
    Ok(())
}

/// The glyphs a single substitution subtable, of format 1 or 2, swaps
fn single_substitutions(gsub: Sfnt, at: i64, work: &mut Work) -> R<HashMap<i64, i64>> {
    let format = gsub.u16(at)?;
    let covered = coverage_glyphs(gsub, at + gsub.u16(at + 2)?)?;
    work.spend(covered.len() as i64 + 1)?;
    let mut subst = HashMap::new();
    if format == 1 {
        let delta = gsub.i16(at + 4)?;
        for gid in covered {
            subst.insert(gid, (gid + delta) & 0xFFFF);
        }
    } else if format == 2 {
        let n = gsub.u16(at + 4)?;
        for (i, gid) in covered.into_iter().enumerate() {
            let i = i as i64;
            if i < n {
                subst.insert(gid, gsub.u16(at + 6 + 2 * i)?);
            }
        }
    }
    Ok(subst)
}

/// The glyphs of a coverage table, in the order of their coverage indexes
fn coverage_glyphs(gsub: Sfnt, at: i64) -> R<Vec<i64>> {
    let mut glyphs = Vec::new();
    let n = gsub.u16(at + 2)?;
    match gsub.u16(at)? {
        1 => {
            for i in 0..n {
                glyphs.push(gsub.u16(at + 4 + 2 * i)?);
            }
        }
        2 => {
            for i in 0..n {
                let record = at + 4 + 6 * i;
                let (start, end) = (gsub.u16(record)?, gsub.u16(record + 2)?);
                if end < start || glyphs.len() as i64 + end - start + 1 > 0x10000 {
                    return bad("a coverage range out of order");
                }
                glyphs.extend(start..=end);
            }
        }
        _ => {}
    }
    Ok(glyphs)
}

/// The characters the font maps and their glyphs, by character, from its
/// Unicode subtable of format 12 (platform 3, encoding 10, or platform 0,
/// encoding 4 or 6), else of format 4 (platform 3, encoding 1, or platform
/// 0, encoding 3): the ones PDFjet reads. As PDFjet's font reader, a group
/// or a segment maps only the characters past those of the ones before it:
/// the first wins, and no font is read for longer than its characters take,
/// as one whose groups each cover all of Unicode would be.
fn read_unicode_cmap(cmap: Sfnt) -> R<Vec<(i64, i64)>> {
    let n = cmap.u16(2)?;
    let (mut format12, mut format4) = (-1i64, -1i64);
    for i in 0..n {
        let record = 4 + 8 * i;
        let (platform, encoding) = (cmap.u16(record)?, cmap.u16(record + 2)?);
        let offset = cmap.u32(record + 4)?;
        let full = (platform == 3 && encoding == 10) || (platform == 0 && (encoding == 4 || encoding == 6));
        let bmp = (platform == 3 && encoding == 1) || (platform == 0 && encoding == 3);
        if full && format12 == -1 && cmap.u16(offset)? == 12 {
            format12 = offset;
        } else if bmp && format4 == -1 && cmap.u16(offset)? == 4 {
            format4 = offset;
        }
    }
    let mut mapped = BTreeMap::new();
    if format12 != -1 {
        let groups = cmap.u32(format12 + 12)?;
        let mut next = 0;
        for i in 0..groups {
            let record = format12 + 16 + 12 * i;
            let (start, end, gid) = (cmap.u32(record)?, cmap.u32(record + 4)?, cmap.u32(record + 8)?);
            if end < start || end > 0x10FFFF {
                return bad("a cmap group out of order");
            }
            for c in start.max(next)..=end {
                mapped.insert(c, gid + c - start);
            }
            next = next.max(end + 1);
        }
    } else if format4 != -1 {
        let seg_count = cmap.u16(format4 + 6)? / 2;
        let ends = format4 + 14;
        let starts = ends + 2 * seg_count + 2;
        let deltas = starts + 2 * seg_count;
        let ranges = deltas + 2 * seg_count;
        let mut next = 0;
        for i in 0..seg_count {
            let (start, end) = (cmap.u16(starts + 2 * i)?, cmap.u16(ends + 2 * i)?);
            let (delta, range_offset) = (cmap.u16(deltas + 2 * i)?, cmap.u16(ranges + 2 * i)?);
            let mut c = start.max(next);
            while c <= end && c != 0xFFFF {
                let gid = if range_offset == 0 {
                    (c + delta) & 0xFFFF
                } else {
                    let g = cmap.u16(ranges + 2 * i + range_offset + 2 * (c - start))?;
                    if g != 0 { (g + delta) & 0xFFFF } else { 0 }
                };
                if gid != 0 {
                    mapped.insert(c, gid);
                }
                c += 1;
            }
            next = next.max(end + 1);
        }
    } else {
        return bad("no Unicode cmap subtable");
    }
    Ok(mapped.into_iter().collect())
}

fn put_u16(b: &mut Vec<u8>, v: i64) {
    b.extend_from_slice(&(v as u16).to_be_bytes());
}

fn put_u32(b: &mut Vec<u8>, v: i64) {
    b.extend_from_slice(&(v as u32).to_be_bytes());
}

/// A cmap table of the characters, in order, and their glyphs: a format 4
/// subtable of the characters of the Basic Multilingual Plane (platform 3,
/// encoding 1) and a format 12 subtable of all (platform 3, encoding 10). A
/// format 4 subtable larger than its 16-bit length allows is left out;
/// PDFjet reads the format 12 one alone too.
fn write_unicode_cmap(mapped: &[(i64, i64)]) -> Vec<u8> {
    // The runs of characters whose glyphs follow one another: start, end, glyph
    let mut runs: Vec<(i64, i64, i64)> = Vec::new();
    for &(c, gid) in mapped {
        match runs.last_mut() {
            Some(last) if last.1 == c - 1 && last.2 + c - last.0 == gid => last.1 = c,
            _ => runs.push((c, c, gid)),
        }
    }
    let mut bmp: Vec<(i64, i64, i64)> = Vec::new();
    for &(start, end, gid) in &runs {
        if start > 0xFFFE {
            break;
        }
        bmp.push((start, end.min(0xFFFE), gid));
    }
    bmp.push((0xFFFF, 0xFFFF, 0)); // The segment that ends the subtable
    let seg_count = bmp.len() as i64;
    let length = 16 + 8 * seg_count;
    let format4 = if length <= 0xFFFF {
        let mut t = Vec::new();
        let mut entry_selector = 0i64;
        while 1i64 << (entry_selector + 1) <= seg_count {
            entry_selector += 1;
        }
        let search_range = 2i64 << entry_selector;
        put_u16(&mut t, 4);
        put_u16(&mut t, length);
        put_u16(&mut t, 0); // language
        put_u16(&mut t, 2 * seg_count);
        put_u16(&mut t, search_range);
        put_u16(&mut t, entry_selector);
        put_u16(&mut t, 2 * seg_count - search_range);
        for r in &bmp {
            put_u16(&mut t, r.1);
        }
        put_u16(&mut t, 0); // reservedPad
        for r in &bmp {
            put_u16(&mut t, r.0);
        }
        for r in &bmp {
            put_u16(&mut t, if r.0 == 0xFFFF { 1 } else { (r.2 - r.0) & 0xFFFF }); // 0xFFFF maps to glyph 0
        }
        for _ in &bmp {
            put_u16(&mut t, 0); // idRangeOffset
        }
        Some(t)
    } else {
        None
    };
    let mut format12 = Vec::new();
    put_u16(&mut format12, 12);
    put_u16(&mut format12, 0);
    put_u32(&mut format12, 16 + 12 * runs.len() as i64);
    put_u32(&mut format12, 0); // language
    put_u32(&mut format12, runs.len() as i64);
    for r in &runs {
        put_u32(&mut format12, r.0);
        put_u32(&mut format12, r.1);
        put_u32(&mut format12, r.2);
    }
    let subtables = if format4.is_some() { 2 } else { 1 };
    let mut cmap = Vec::new();
    put_u16(&mut cmap, 0);
    put_u16(&mut cmap, subtables);
    let mut offset = 4 + 8 * subtables;
    if let Some(f) = &format4 {
        put_u16(&mut cmap, 3);
        put_u16(&mut cmap, 1);
        put_u32(&mut cmap, offset);
        offset += f.len() as i64;
    }
    put_u16(&mut cmap, 3);
    put_u16(&mut cmap, 10);
    put_u32(&mut cmap, offset);
    if let Some(f) = format4 {
        cmap.extend_from_slice(&f);
    }
    cmap.extend_from_slice(&format12);
    cmap
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GSUB whose rvrn feature names 32,000 lookups, each of a subtable
    /// that covers every glyph, which would pass over 65,535 glyphs 32,000
    /// times, has its rvrn left out: more work than its size allows
    #[test]
    fn an_rvrn_of_too_many_lookups_is_left_out() {
        let lookups = 32000; // as many as the 16-bit offsets of the lookup list reach
        let feature_list = 12;
        let feature = feature_list + 8;
        let lookup_list = feature + 4 + 2 * lookups;
        let lookup = lookup_list + 2 + 2 * lookups;
        let subtable = lookup + 8;
        let coverage = subtable + 6;
        let mut gsub = Vec::new();
        for v in [1, 0, 10, feature_list, lookup_list, 0, 1] {
            put_u16(&mut gsub, v);
        }
        gsub.extend_from_slice(b"rvrn");
        put_u16(&mut gsub, feature - feature_list);
        put_u16(&mut gsub, 0);
        put_u16(&mut gsub, lookups);
        for i in 0..lookups {
            put_u16(&mut gsub, i);
        }
        put_u16(&mut gsub, lookups);
        for _ in 0..lookups {
            put_u16(&mut gsub, lookup - lookup_list); // every lookup the same
        }
        for v in [1, 0, 1, subtable - lookup, 1, coverage - subtable, 1, 2, 1, 0, 0xFFFF, 0] {
            put_u16(&mut gsub, v);
        }
        let start = std::time::Instant::now();
        assert!(substitutions(Sfnt(&gsub), &[], 0xFFFF).is_err());
        assert!(start.elapsed().as_secs() < 10, "rvrn took {:?}", start.elapsed());
    }

    /// A GSUB whose rvrn lookup has 32,000 subtables, the same one each
    /// time, which covers one glyph, has its rvrn left out: the work of a
    /// lookup is its glyphs times its subtables
    #[test]
    fn an_rvrn_of_too_many_subtables_is_left_out() {
        let subtables = 32000; // as many as the 16-bit offsets of the lookup reach
        let feature_list = 12;
        let feature = feature_list + 8;
        let lookup_list = feature + 6;
        let lookup = lookup_list + 4;
        let subtable = lookup + 6 + 2 * subtables;
        let coverage = subtable + 6;
        let mut gsub = Vec::new();
        for v in [1, 0, 10, feature_list, lookup_list, 0, 1] {
            put_u16(&mut gsub, v);
        }
        gsub.extend_from_slice(b"rvrn");
        for v in [feature - feature_list, 0, 1, 0, 1, lookup - lookup_list, 1, 0, subtables] {
            put_u16(&mut gsub, v);
        }
        for _ in 0..subtables {
            put_u16(&mut gsub, subtable - lookup); // every subtable the same
        }
        for v in [1, coverage - subtable, 1, 1, 1, 0] {
            put_u16(&mut gsub, v);
        }
        let start = std::time::Instant::now();
        assert!(substitutions(Sfnt(&gsub), &[], 0xFFFF).is_err());
        assert!(start.elapsed().as_secs() < 10, "rvrn took {:?}", start.elapsed());
    }
}
