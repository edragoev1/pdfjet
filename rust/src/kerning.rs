//! The kerning of a font: the PairPos lookups of the kern feature of the
//! GPOS table.

use crate::characters::is_right_to_left;
use crate::gpos::Table;
use crate::otf::is_mark;
use std::collections::HashSet;

/// A PairPos subtable. covered has a bit for each glyph, in words of 64,
/// which the work counts (a byte for each, a hostile font's subtables took
/// 64 MB); the classes are a font's 16 bits.
#[derive(Default)]
struct PairSubtable {
    covered: Vec<u64>,
    pair_sets: Option<Vec<usize>>,
    seconds: Vec<Vec<i32>>,
    values: Vec<Vec<i16>>,
    first_class: Vec<u16>,
    second_class: Vec<u16>,
    second_count: i64,
    class_advance: Vec<i16>,
}

pub(crate) fn grow(t: &mut Table, length: i64, grown: i64, per_word: i64) -> bool {
    let work = (grown + per_word - 1) / per_word - (length + per_word - 1) / per_word;
    if work > t.work {
        t.work = 0;
        return false;
    }
    t.work -= work;
    true
}

impl PairSubtable {
    fn cover(&mut self, t: &mut Table, gid: i64) -> bool {
        let words = self.covered.len() as i64;
        if gid >> 6 >= words {
            if !grow(t, words, (gid >> 6) + 1, 1) {
                return false;
            }
            self.covered.resize(((gid >> 6) + 1) as usize, 0);
        }
        self.covered[(gid >> 6) as usize] |= 1 << (gid & 63);
        true
    }

    /// How far the subtable moves the second glyph after the first, when it
    /// has the pair
    fn value(&self, first: i64, second: i64) -> Option<i64> {
        if self.pair_sets.is_some() {
            return self.pair_value(first, second);
        }
        let c1 = self.first_class.get(first as usize).map_or(0, |&c| c as i64);
        let c2 = self.second_class.get(second as usize).map_or(0, |&c| c as i64);
        if c2 >= self.second_count || c1 * self.second_count + c2 >= self.class_advance.len() as i64 {
            return None;
        }
        Some(self.class_advance[(c1 * self.second_count + c2) as usize] as i64)
    }

    fn pair_value(&self, first: i64, second: i64) -> Option<i64> {
        let sets = self.pair_sets.as_ref()?;
        if first as usize >= sets.len() || sets[first as usize] == 0 {
            return None;
        }
        let set = sets[first as usize] - 1;
        let seconds = &self.seconds[set];
        let lo = seconds.partition_point(|&s| (s as i64) < second);
        if lo < seconds.len() && seconds[lo] as i64 == second {
            return Some(self.values[set][lo] as i64);
        }
        None
    }
}

pub struct Kerning {
    /// The subtables of the lookups, in their order, and the lookup of each
    subtables: Vec<PairSubtable>,
    lookup_of: Vec<u32>,
    /// The subtables that cover each first glyph, in their order: those of
    /// first glyph g are covering[covering_start[g]..covering_start[g + 1]].
    /// A pair asks those alone, not every subtable of the font (a hostile
    /// font of 250,000 subtables asked them all for each pair of ASCII)
    covering_start: Vec<u32>,
    covering: Vec<u32>,
    kernable: Vec<u8>,
    ascii_index: Vec<i8>,
    ascii_kern: Vec<i16>,
}

impl Kerning {
    /// The table read, and the font's glyphs prepared: the character of each
    /// glyph and the glyphs of the printable ASCII characters
    pub fn read(
        buf: &[u8],
        offset: i64,
        length: i64,
        num_glyphs: i64,
        unicode_of: &[i64],
        ascii_gid: &[u16; 95],
    ) -> Kerning {
        let mut t = Table::new(buf, offset, length, num_glyphs);
        let mut k = Kerning {
            subtables: Vec::new(),
            lookup_of: Vec::new(),
            covering_start: Vec::new(),
            covering: Vec::new(),
            kernable: Vec::new(),
            ascii_index: Vec::new(),
            ascii_kern: Vec::new(),
        };
        k.read_kern_feature(&mut t);
        k.index_first_glyphs();
        k.prepare(unicode_of, ascii_gid);
        k
    }

    /// The subtables of each first glyph, from the glyphs they cover, which
    /// are let go then
    fn index_first_glyphs(&mut self) {
        let words = self.subtables.iter().map(|s| s.covered.len()).max().unwrap_or(0);
        let mut start = vec![0u32; words * 64 + 1];
        for s in &self.subtables {
            for (w, &bits) in s.covered.iter().enumerate() {
                let mut b = bits;
                while b != 0 {
                    start[w * 64 + b.trailing_zeros() as usize + 1] += 1;
                    b &= b - 1;
                }
            }
        }
        for g in 1..start.len() {
            start[g] += start[g - 1];
        }
        let mut next = start.clone();
        let mut covering = vec![0u32; *start.last().unwrap_or(&0) as usize];
        for (i, s) in self.subtables.iter_mut().enumerate() {
            for (w, &bits) in s.covered.iter().enumerate() {
                let mut b = bits;
                while b != 0 {
                    let g = w * 64 + b.trailing_zeros() as usize;
                    covering[next[g] as usize] = i as u32;
                    next[g] += 1;
                    b &= b - 1;
                }
            }
            s.covered = Vec::new();
        }
        self.covering_start = start;
        self.covering = covering;
    }

    fn prepare(&mut self, unicode_of: &[i64], ascii_gid: &[u16; 95]) {
        self.kernable = vec![0; unicode_of.len()];
        for (gid, &c) in unicode_of.iter().enumerate().skip(1) {
            if c >= 0 && !is_mark(c as u32) && !is_right_to_left(c as u32) {
                self.kernable[gid] = 1;
            }
        }
        self.ascii_index = vec![-1; unicode_of.len()];
        for (i, &gid) in ascii_gid.iter().enumerate() {
            let gid = gid as usize;
            if gid != 0 && gid < self.ascii_index.len() && self.ascii_index[gid] < 0 {
                self.ascii_index[gid] = i as i8;
            }
        }
        self.ascii_kern = vec![0; 95 * 95];
        for (i, &first) in ascii_gid.iter().enumerate() {
            for (j, &second) in ascii_gid.iter().enumerate() {
                if first != 0 && second != 0 && self.is_kernable(first as i64) && self.is_kernable(second as i64) {
                    self.ascii_kern[i * 95 + j] = self.pair(first as i64, second as i64) as i16;
                }
            }
        }
    }

    #[inline]
    pub(crate) fn is_kernable(&self, gid: i64) -> bool {
        gid > 0 && (gid as usize) < self.kernable.len() && self.kernable[gid as usize] != 0
    }

    /// How far the second glyph moves after the first, in font units
    #[inline]
    pub fn glyph_pair(&self, first: i64, second: i64) -> i64 {
        if !self.is_kernable(first) || !self.is_kernable(second) {
            return 0;
        }
        let (a, b) = (self.ascii_index[first as usize], self.ascii_index[second as usize]);
        if a >= 0 && b >= 0 {
            return self.ascii_kern[a as usize * 95 + b as usize] as i64;
        }
        self.pair(first, second)
    }

    pub(crate) fn pair(&self, first: i64, second: i64) -> i64 {
        if first < 0 || second < 0 {
            return 0;
        }
        let g = first as usize;
        if g + 1 >= self.covering_start.len() {
            return 0;
        }
        // The first subtable of each lookup that has the pair
        let (mut total, mut done) = (0, u32::MAX);
        for &i in &self.covering[self.covering_start[g] as usize..self.covering_start[g + 1] as usize] {
            let lookup = self.lookup_of[i as usize];
            if lookup == done {
                continue;
            }
            if let Some(v) = self.subtables[i as usize].value(first, second) {
                total += v;
                done = lookup;
            }
        }
        total
    }

    fn read_kern_feature(&mut self, g: &mut Table) {
        if g.end - g.start < 10 {
            return;
        }
        let feature_list = g.start + g.u16(g.start + 6);
        let lookup_list = g.start + g.u16(g.start + 8);
        let feature_count = g.u16(feature_list);
        let lookup_count = g.u16(lookup_list);
        let defaults = default_features(g, feature_count);
        let mut kern = vec![false; lookup_count as usize];
        let mut i = 0;
        while i < feature_count && g.work > 0 {
            g.work -= 1;
            let k = i;
            i += 1;
            if !defaults[k as usize] {
                continue;
            }
            let record = feature_list + 2 + 6 * k;
            if g.u16(record) != 0x6b65 || g.u16(record + 2) != 0x726e {
                continue;
            }
            let feature = feature_list + g.u16(record + 4);
            let n = g.u16(feature + 2).min(g.work);
            g.work -= n;
            for j in 0..n {
                let index = g.u16(feature + 4 + 2 * j);
                if index < lookup_count {
                    kern[index as usize] = true;
                }
            }
        }
        let mut i = 0;
        while i < lookup_count && g.work > 0 {
            let k = i;
            i += 1;
            if !kern[k as usize] {
                continue;
            }
            let lookup = lookup_list + g.u16(lookup_list + 2 + 2 * k);
            let lookup_type = g.u16(lookup);
            let count = g.u16(lookup + 4);
            let mut subtables = Vec::new();
            let mut read = HashSet::new();
            let mut j = 0;
            while j < count && g.work > 0 {
                g.work -= 1;
                let mut sub = lookup + g.u16(lookup + 6 + 2 * j);
                let mut ty = lookup_type;
                j += 1;
                if ty == 9 {
                    ty = g.u16(sub + 2);
                    let ext = g.u16(sub + 4) * 65536 + g.u16(sub + 6);
                    if ext >= g.end - sub {
                        continue;
                    }
                    sub += ext;
                }
                if ty != 2 || !read.insert(sub) {
                    continue;
                }
                match g.u16(sub) {
                    1 => subtables.push(pairs_subtable(g, sub)),
                    2 => subtables.push(classes_subtable(g, sub)),
                    _ => {}
                }
            }
            if !subtables.is_empty() {
                let lookup = self.lookup_of.last().map_or(0, |&l| l + 1);
                self.lookup_of.extend(std::iter::repeat_n(lookup, subtables.len()));
                self.subtables.extend(subtables);
            }
        }
    }
}

/// The features of the default languages of the scripts of the GPOS or
/// GSUB table, by their index in the feature list
pub(crate) fn default_features(g: &mut Table, feature_count: i64) -> Vec<bool> {
    let mut features = vec![false; feature_count as usize];
    let script_list = g.start + g.u16(g.start + 4);
    let script_count = g.u16(script_list);
    let mut i = 0;
    while i < script_count && g.work > 0 {
        g.work -= 1;
        let script = script_list + g.u16(script_list + 2 + 6 * i + 4);
        i += 1;
        let default = g.u16(script);
        if default == 0 {
            continue;
        }
        let lang_sys = script + default;
        let required = g.u16(lang_sys + 2);
        if required < feature_count {
            features[required as usize] = true;
        }
        let n = g.u16(lang_sys + 4).min(g.work);
        g.work -= n;
        for j in 0..n {
            let index = g.u16(lang_sys + 6 + 2 * j);
            if index < feature_count {
                features[index as usize] = true;
            }
        }
    }
    features
}

fn value_size(format: i64) -> (i64, i64) {
    let (mut size, mut x_advance) = (0, 0);
    for bit in 0..8 {
        if format & (1 << bit) != 0 {
            if bit == 2 {
                x_advance = size;
            }
            size += 2;
        }
    }
    if format & 4 == 0 {
        x_advance = -1;
    }
    (size, x_advance)
}

fn pairs_subtable(g: &mut Table, sub: i64) -> PairSubtable {
    let first_glyphs = g.coverage_glyphs(sub + g.u16(sub + 2));
    let (size1, x_advance) = value_size(g.u16(sub + 4));
    let (size2, _) = value_size(g.u16(sub + 6));
    let pair_set_count = g.u16(sub + 8);
    let mut s = PairSubtable::default();
    let mut pair_sets: Vec<usize> = Vec::new();
    for (i, &first) in first_glyphs.iter().enumerate() {
        if i as i64 >= pair_set_count || g.work == 0 {
            break;
        }
        if !(g.num_glyphs <= 0 || first < g.num_glyphs) {
            continue;
        }
        if !s.cover(g, first) {
            break;
        }
        if first as usize >= pair_sets.len() {
            if !grow(g, pair_sets.len() as i64, first + 1, 2) {
                break;
            }
            pair_sets.resize(first as usize + 1, 0);
        }
        let pair_set = sub + g.u16(sub + 10 + 2 * i as i64);
        let n = g.u16(pair_set).min(g.work);
        g.work -= n;
        let mut pairs: Vec<(i32, i16)> = (0..n)
            .map(|j| {
                let record = pair_set + 2 + j * (2 + size1 + size2);
                let v = if x_advance >= 0 { g.i16(record + 2 + x_advance) } else { 0 };
                (g.u16(record) as i32, v as i16)
            })
            .collect();
        if !pairs.windows(2).all(|w| w[1].0 > w[0].0) {
            pairs.sort_by_key(|p| p.0); // stable
            pairs.dedup_by_key(|p| p.0); // keeps the first of each
        }
        if pair_sets[first as usize] == 0 {
            s.seconds.push(pairs.iter().map(|p| p.0).collect());
            s.values.push(pairs.iter().map(|p| p.1).collect());
            pair_sets[first as usize] = s.seconds.len();
        }
    }
    s.pair_sets = Some(pair_sets);
    s
}

fn classes_subtable(g: &mut Table, sub: i64) -> PairSubtable {
    let first_glyphs = g.coverage_glyphs(sub + g.u16(sub + 2));
    let (size1, x_advance) = value_size(g.u16(sub + 4));
    let (size2, _) = value_size(g.u16(sub + 6));
    let first_classes = g.u16(sub + 12);
    let second_classes = g.u16(sub + 14);
    let mut s = PairSubtable { second_count: second_classes, ..Default::default() };
    for &first in &first_glyphs {
        if (g.num_glyphs <= 0 || first < g.num_glyphs) && !s.cover(g, first) {
            break;
        }
    }
    s.first_class = class_def(g, sub + g.u16(sub + 8));
    s.second_class = class_def(g, sub + g.u16(sub + 10));
    let count = first_classes * second_classes;
    if count > g.work {
        return PairSubtable::default();
    }
    g.work -= count;
    s.class_advance = vec![0; count as usize];
    if x_advance >= 0 {
        let record = sub + 16;
        for c in 0..count {
            s.class_advance[c as usize] = g.i16(record + c * (size1 + size2) + x_advance) as i16;
        }
    }
    s
}

fn class_def(g: &mut Table, offset: i64) -> Vec<u16> {
    let mut classes: Vec<u16> = Vec::new();
    let limit = if g.num_glyphs > 0 { g.num_glyphs } else { 0x10000 };
    let set = |g: &mut Table, classes: &mut Vec<u16>, glyph: i64, cls: i64| {
        if cls == 0 {
            return;
        }
        if glyph as usize >= classes.len() {
            if !grow(g, classes.len() as i64, glyph + 1, 4) {
                return;
            }
            classes.resize(glyph as usize + 1, 0);
        }
        classes[glyph as usize] = cls as u16;
    };
    match g.u16(offset) {
        1 => {
            let start = g.u16(offset + 2);
            let count = g.u16(offset + 4).min(g.work).min(limit);
            g.work -= count;
            let mut i = 0;
            while i < count && start + i < limit && g.work > 0 {
                let cls = g.u16(offset + 6 + 2 * i);
                set(g, &mut classes, start + i, cls);
                i += 1;
            }
        }
        2 => {
            let n = g.u16(offset + 2).min(g.work);
            g.work -= n;
            let mut i = 0;
            while i < n && g.work > 0 {
                let record = offset + 4 + 6 * i;
                let start = g.u16(record);
                let end = g.u16(record + 2).min(limit - 1);
                let cls = g.u16(record + 4);
                let mut glyph = start;
                while glyph <= end && g.work > 0 {
                    g.work -= 1;
                    set(g, &mut classes, glyph, cls);
                    glyph += 1;
                }
                i += 1;
            }
        }
        _ => {}
    }
    classes
}
