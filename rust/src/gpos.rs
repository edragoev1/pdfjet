//! Where the marks go, from the GPOS table of a font: MarkToBase,
//! MarkToLigature and MarkToMark.
//! Read the first time a mark is drawn.

const MAX_GPOS_WORK: i64 = 1 << 20;

/// Values by glyph, or by pair of glyphs, in vectors sorted by them: a
/// hostile font's million pairs took 40 MB in a HashMap, and a vector of
/// its own for each letter's anchors
pub struct SortedMap<V> {
    keys: Vec<u32>,
    values: Vec<V>,
}

impl<V> SortedMap<V> {
    /// The entries in the order they were read; of those of one key, the
    /// first kept, as HashMap's entry().or_insert() keeps it, or the last,
    /// as its insert()
    fn of(mut entries: Vec<(u32, V)>, first_wins: bool) -> Self {
        entries.sort_by_key(|e| e.0); // Stable
        let mut keys = Vec::with_capacity(entries.len());
        let mut values: Vec<V> = Vec::with_capacity(entries.len());
        for (k, v) in entries {
            if keys.last() == Some(&k) {
                if !first_wins {
                    *values.last_mut().unwrap() = v;
                }
                continue;
            }
            keys.push(k);
            values.push(v);
        }
        keys.shrink_to_fit();
        values.shrink_to_fit();
        SortedMap { keys, values }
    }

    pub fn get(&self, key: &u32) -> Option<&V> {
        self.keys.binary_search(key).ok().map(|i| &self.values[i])
    }
}

/// The anchors of the letters of a subtable: 1 and an anchor, or 0 and
/// none, for each class, of each letter, in one vector
pub struct BaseAnchors {
    of: SortedMap<(u32, u32)>,
    anchors: Vec<i32>,
}

impl BaseAnchors {
    pub fn get(&self, glyph: &u32) -> Option<&[i32]> {
        self.of.get(glyph).map(|&(start, length)| &self.anchors[start as usize..(start + length) as usize])
    }
}

pub struct GposTables {
    /// By the other mark's glyph times 65536 and the mark's
    pub mark_to_mark: SortedMap<(i32, i32)>,
    /// For each MarkToBase or MarkToLigature subtable: each mark's class and anchor
    pub mark_anchors: Vec<SortedMap<[i32; 3]>>,
    /// For each such subtable: 1 and an anchor, or 0 and none, for each class
    pub base_anchors: Vec<BaseAnchors>,
}

pub(crate) struct Table<'a> {
    pub buf: &'a [u8],
    pub start: i64,
    pub end: i64,
    pub num_glyphs: i64,
    pub work: i64,
}

impl<'a> Table<'a> {
    pub fn new(buf: &'a [u8], offset: i64, length: i64, num_glyphs: i64) -> Self {
        let start = offset.min(buf.len() as i64).max(0);
        let end = if length > 0 { (start + length).min(buf.len() as i64) } else { start };
        Table { buf, start, end, num_glyphs, work: MAX_GPOS_WORK }
    }

    #[inline]
    pub fn u16(&self, offset: i64) -> i64 {
        if offset < self.start || offset > self.end - 2 {
            return 0;
        }
        (self.buf[offset as usize] as i64) << 8 | self.buf[offset as usize + 1] as i64
    }

    #[inline]
    pub fn i16(&self, offset: i64) -> i64 {
        self.u16(offset) as u16 as i16 as i64
    }

    /// The glyphs of a coverage table, in the order of their indexes
    pub fn coverage_glyphs(&mut self, offset: i64) -> Vec<i64> {
        let format = self.u16(offset);
        let mut count = self.u16(offset + 2);
        if count > self.work {
            count = self.work;
        }
        self.work -= count;
        if format == 1 {
            return (0..count).map(|i| self.u16(offset + 4 + 2 * i)).collect();
        }
        let mut size = 0;
        for i in 0..count {
            let r = offset + 4 + 6 * i;
            let (start, end) = (self.u16(r), self.u16(r + 2));
            if end >= start && self.u16(r + 4) + end - start + 1 > size {
                size = self.u16(r + 4) + end - start + 1;
            }
        }
        let limit = if self.num_glyphs > 0 { self.num_glyphs } else { 0x10000 };
        size = size.min(limit).min(self.work);
        self.work -= size;
        let mut glyphs = vec![0i64; size as usize];
        let mut i = 0;
        while i < count && self.work > 0 {
            let r = offset + 4 + 6 * i;
            let start = self.u16(r);
            let index = self.u16(r + 4);
            let end = self.u16(r + 2).min(start + size - 1 - index);
            let mut g = start;
            while g <= end && self.work > 0 {
                self.work -= 1;
                glyphs[(index + g - start) as usize] = g;
                g += 1;
            }
            i += 1;
        }
        glyphs
    }
}

pub fn read_gpos(buf: &[u8], offset: i64, length: i64, num_glyphs: i64) -> GposTables {
    let mut t = Table::new(buf, offset, length, num_glyphs);
    let mut out = GposTables {
        mark_to_mark: SortedMap::of(Vec::new(), true),
        mark_anchors: Vec::new(),
        base_anchors: Vec::new(),
    };
    let mut mark_to_mark_entries = Vec::new();
    let lookup_list = t.start + t.u16(t.start + 8);
    let lookup_count = t.u16(lookup_list);
    let mut i = 0;
    while i < lookup_count && t.work > 0 {
        let lookup = lookup_list + t.u16(lookup_list + 2 + 2 * i);
        let lookup_type = t.u16(lookup);
        let count = t.u16(lookup + 4);
        let mut j = 0;
        while j < count && t.work > 0 {
            t.work -= 1;
            let mut sub = lookup + t.u16(lookup + 6 + 2 * j);
            let mut ty = lookup_type;
            j += 1;
            if ty == 9 {
                ty = t.u16(sub + 2);
                let ext = t.u16(sub + 4) * 65536 + t.u16(sub + 6);
                if ext >= t.end - sub {
                    continue;
                }
                sub += ext;
            }
            if ty == 4 && t.u16(sub) == 1 {
                mark_to_base(&mut t, &mut out, sub, false);
            } else if ty == 5 && t.u16(sub) == 1 {
                mark_to_base(&mut t, &mut out, sub, true);
            } else if ty == 6 && t.u16(sub) == 1 {
                mark_to_mark(&mut t, &mut mark_to_mark_entries, sub);
            }
        }
        i += 1;
    }
    out.mark_to_mark = SortedMap::of(mark_to_mark_entries, true);
    out
}

fn mark_to_base(t: &mut Table, out: &mut GposTables, sub: i64, ligature: bool) {
    let mark_glyphs = t.coverage_glyphs(sub + t.u16(sub + 2));
    let base_glyphs = t.coverage_glyphs(sub + t.u16(sub + 4));
    let class_count = t.u16(sub + 6);
    let mark_array = sub + t.u16(sub + 8);
    let base_array = sub + t.u16(sub + 10);
    let mut marks = Vec::with_capacity(mark_glyphs.len());
    for (m, &g) in mark_glyphs.iter().enumerate() {
        if t.work == 0 {
            break;
        }
        t.work -= 1;
        let m = m as i64;
        let anchor = mark_array + t.u16(mark_array + 4 + 4 * m);
        marks.push((
            g as u32,
            [t.u16(mark_array + 2 + 4 * m) as i32, t.i16(anchor + 2) as i32, t.i16(anchor + 4) as i32],
        ));
    }
    let mut bases = Vec::new();
    let mut pool: Vec<i32> = Vec::new();
    for (b, &g) in base_glyphs.iter().enumerate() {
        let work = class_count.max(1);
        if t.work < work {
            break;
        }
        t.work -= work;
        let b = b as i64;
        let mut table = base_array;
        let mut record = base_array + 2 + 2 * b * class_count;
        if ligature {
            table = base_array + t.u16(base_array + 2 + 2 * b);
            record = table + 2;
            if t.u16(table) == 0 {
                continue;
            }
        }
        let start = pool.len();
        pool.resize(start + 3 * class_count as usize, 0);
        let anchors = &mut pool[start..];
        for c in 0..class_count {
            let a = t.u16(record + 2 * c);
            if a != 0 {
                let c = c as usize;
                anchors[3 * c] = 1;
                anchors[3 * c + 1] = t.i16(table + a + 2) as i32;
                anchors[3 * c + 2] = t.i16(table + a + 4) as i32;
            }
        }
        bases.push((g as u32, (start as u32, 3 * class_count as u32)));
    }
    pool.shrink_to_fit();
    out.mark_anchors.push(SortedMap::of(marks, false));
    out.base_anchors.push(BaseAnchors { of: SortedMap::of(bases, false), anchors: pool });
}

fn mark_to_mark(t: &mut Table, out: &mut Vec<(u32, (i32, i32))>, sub: i64) {
    let mark1 = t.coverage_glyphs(sub + t.u16(sub + 2));
    let mark2 = t.coverage_glyphs(sub + t.u16(sub + 4));
    let class_count = t.u16(sub + 6);
    let a1 = sub + t.u16(sub + 8);
    let a2 = sub + t.u16(sub + 10);
    for (m1, &g1) in mark1.iter().enumerate() {
        let work = (mark2.len() as i64).max(1);
        if t.work < work {
            break;
        }
        t.work -= work;
        let m1 = m1 as i64;
        let class = t.u16(a1 + 2 + 4 * m1);
        let anchor1 = a1 + t.u16(a1 + 4 + 4 * m1);
        for (m2, &g2) in mark2.iter().enumerate() {
            let off = t.u16(a2 + 2 + 2 * (m2 as i64 * class_count + class));
            if off == 0 {
                continue;
            }
            let anchor2 = a2 + off;
            let key = (g2 * 65536 + g1) as u32;
            out.push((
                key,
                ((t.i16(anchor2 + 2) - t.i16(anchor1 + 2)) as i32, (t.i16(anchor2 + 4) - t.i16(anchor1 + 4)) as i32),
            ));
        }
    }
}
