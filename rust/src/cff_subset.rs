//! The subset of a font with CFF outlines: a CIDFont of the glyphs drawn, its
//! charset giving each glyph its number in the whole font as its CID, each
//! glyph written with the subroutines it calls, global and local, in place
//! of its calls, and no subroutines. A glyph that computes a number keeps
//! the subroutines it calls instead, the others emptied to no bytes,
//! keeping their numbers. A name-keyed font becomes a CIDFont of
//! Adobe-Identity-0; a CID-keyed one keeps its Font DICTs, those of the
//! glyphs kept. A seac glyph, or charstrings that cannot be followed, and
//! the font is embedded whole.

use std::collections::HashMap;

/// The table cannot be subset
pub(crate) enum Fail {
    NotSubset,
}

pub(crate) type R<T> = Result<T, Fail>;

fn not_subset<T>() -> R<T> {
    Err(Fail::NotSubset)
}

pub(crate) struct Index {
    pub(crate) end: usize,
    pub(crate) objects: Vec<usize>,
}

pub(crate) fn read_index(cff: &[u8], at: usize) -> R<Index> {
    if at + 2 > cff.len() {
        return not_subset();
    }
    let count = (cff[at] as usize) << 8 | cff[at + 1] as usize;
    if count == 0 {
        return Ok(Index { end: at + 2, objects: vec![at + 2] });
    }
    if at + 3 > cff.len() {
        return not_subset();
    }
    let off_size = cff[at + 2] as usize;
    if !(1..=4).contains(&off_size) || at + 3 + (count + 1) * off_size > cff.len() {
        return not_subset();
    }
    let data = at + 3 + (count + 1) * off_size - 1;
    let mut objects = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let mut offset = 0usize;
        for j in 0..off_size {
            offset = offset * 256 + cff[at + 3 + i * off_size + j] as usize;
        }
        let o = data + offset;
        if offset < 1 || o > cff.len() || (i > 0 && o < objects[i - 1]) {
            return not_subset();
        }
        objects.push(o);
    }
    Ok(Index { end: objects[count], objects })
}

pub(crate) fn append_index(out: &mut Vec<u8>, objects: &[&[u8]]) {
    out.push((objects.len() >> 8) as u8);
    out.push(objects.len() as u8);
    if objects.is_empty() {
        return;
    }
    let size: usize = 1 + objects.iter().map(|o| o.len()).sum::<usize>();
    let mut off_size = 1;
    while size as u64 >= 1u64 << (8 * off_size) {
        off_size += 1;
    }
    out.push(off_size as u8);
    let mut offset = 1usize;
    for i in 0..=objects.len() {
        for j in (0..off_size).rev() {
            out.push((offset >> (8 * j)) as u8);
        }
        if i < objects.len() {
            offset += objects[i].len();
        }
    }
    for o in objects {
        out.extend_from_slice(o);
    }
}

/// The length of the INDEX of the objects, as append_index writes it
pub(crate) fn index_length(objects: &[&[u8]]) -> usize {
    if objects.is_empty() {
        return 2;
    }
    let size: usize = 1 + objects.iter().map(|o| o.len()).sum::<usize>();
    let mut off_size = 1;
    while size as u64 >= 1u64 << (8 * off_size) {
        off_size += 1;
    }
    3 + (objects.len() + 1) * off_size + size - 1
}

fn index_bytes(objects: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    append_index(&mut out, objects);
    out
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) op: u32,
    pub(crate) raw: Vec<u8>,
    integers: Option<Vec<i64>>,
}

const CHARSET: u32 = 15;
const ENCODING: u32 = 16;
pub(crate) const CHAR_STRINGS: u32 = 17;
pub(crate) const PRIVATE: u32 = 18;
const SUBRS: u32 = 19;
pub(crate) const FD_ARRAY: u32 = 12 << 8 | 36;
pub(crate) const FD_SELECT: u32 = 12 << 8 | 37;
pub(crate) const ROS: u32 = 12 << 8 | 30;
const CID_COUNT: u32 = 12 << 8 | 34;
pub(crate) const FONT_MATRIX: u32 = 12 << 8 | 7;

pub(crate) fn read_dict(dict: &[u8]) -> R<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut start = 0;
    let mut integers = Vec::new();
    let mut is_integer = true;
    let mut i = 0;
    while i < dict.len() {
        let b0 = dict[i];
        if b0 <= 21 {
            let mut op = b0 as u32;
            i += 1;
            if b0 == 12 {
                if i >= dict.len() {
                    return not_subset();
                }
                op = 12 << 8 | dict[i] as u32;
                i += 1;
            }
            entries.push(Entry {
                op,
                raw: dict[start..i].to_vec(),
                integers: if is_integer { Some(std::mem::take(&mut integers)) } else { None },
            });
            start = i;
            integers.clear();
            is_integer = true;
        } else if b0 == 28 {
            if i + 3 > dict.len() {
                return not_subset();
            }
            integers.push(((dict[i + 1] as u16) << 8 | dict[i + 2] as u16) as i16 as i64);
            i += 3;
        } else if b0 == 29 {
            if i + 5 > dict.len() {
                return not_subset();
            }
            integers.push(i32::from_be_bytes([dict[i + 1], dict[i + 2], dict[i + 3], dict[i + 4]]) as i64);
            i += 5;
        } else if b0 == 30 {
            is_integer = false;
            i += 1;
            while i < dict.len() && dict[i] & 0x0f != 0x0f && dict[i] & 0xf0 != 0xf0 {
                i += 1;
            }
            if i >= dict.len() {
                return not_subset();
            }
            i += 1;
        } else if (32..=246).contains(&b0) {
            integers.push(b0 as i64 - 139);
            i += 1;
        } else if (247..=250).contains(&b0) {
            if i + 2 > dict.len() {
                return not_subset();
            }
            integers.push((b0 as i64 - 247) * 256 + dict[i + 1] as i64 + 108);
            i += 2;
        } else if (251..=254).contains(&b0) {
            if i + 2 > dict.len() {
                return not_subset();
            }
            integers.push(-(b0 as i64 - 251) * 256 - dict[i + 1] as i64 - 108);
            i += 2;
        } else {
            return not_subset();
        }
    }
    if start != dict.len() {
        return not_subset();
    }
    Ok(entries)
}

pub(crate) fn entry_of(entries: &[Entry], op: u32) -> Option<&Option<Vec<i64>>> {
    entries.iter().find(|e| e.op == op).map(|e| &e.integers)
}

pub(crate) fn append_offset(out: &mut Vec<u8>, v: i64) {
    let v = v as u32;
    out.extend_from_slice(&[29, (v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8]);
}

fn write_dict(entries: &[Entry], offsets: &HashMap<u32, i64>, private_size: i64) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entries {
        match offsets.get(&e.op) {
            None => out.extend_from_slice(&e.raw),
            Some(&offset) => {
                if e.op == PRIVATE {
                    append_offset(&mut out, private_size);
                }
                append_offset(&mut out, offset);
                if e.op > 0xff {
                    out.push(12);
                }
                out.push(e.op as u8);
            }
        }
    }
    out
}

pub(crate) fn block(cff: &[u8], at: i64, length: i64) -> R<&[u8]> {
    if at < 0 || length < 0 || at + length > cff.len() as i64 {
        return not_subset();
    }
    Ok(&cff[at as usize..(at + length) as usize])
}

pub(crate) const IDENTITY_MATRIX: [u8; 8] = [140, 139, 139, 140, 139, 139, 12, 7];
pub(crate) const THOUSANDTH_MATRIX: [u8; 12] = [30, 0x1c, 0x3f, 139, 139, 30, 0x1c, 0x3f, 139, 139, 12, 7];

/// The CFF table of the glyphs used and glyph 0, or of every glyph for
/// None, and the glyphs kept; Ok(None) for a font that cannot be subset
/// A subset's CFF, and which glyphs it kept.
pub type Subset = (Vec<u8>, Vec<bool>);

// The charstrings with their subroutines inlined, and where each one is
type Inlined = (Vec<u8>, Vec<(usize, usize)>);

pub fn subset_cff(cff: &[u8], used: Option<&[u8]>) -> Result<Option<Subset>, String> {
    match subset(cff, used) {
        Ok(v) => Ok(Some(v)),
        Err(Fail::NotSubset) => Ok(None),
    }
}

/// A Private DICT: its entries and the INDEX of its local subroutines
pub(crate) struct PrivateDict {
    entries: Vec<Entry>,
    pub(crate) subrs: Option<Index>,
}

/// readCFFPrivate: the Private DICT of the size at the offset
pub(crate) fn read_private(cff: &[u8], size: i64, at: i64) -> R<PrivateDict> {
    let entries = read_dict(block(cff, at, size)?)?;
    let subrs = match entry_of(&entries, SUBRS) {
        None | Some(None) => None,
        Some(Some(v)) if v.len() == 1 && at + v[0] >= 0 => Some(read_index(cff, (at + v[0]) as usize)?),
        Some(Some(_)) => return not_subset(),
    };
    Ok(PrivateDict { entries, subrs })
}

/// cffFDSelectLength: the length of the FDSelect at the offset
pub(crate) fn fd_select_length(cff: &[u8], at: i64, num_glyphs: usize) -> R<i64> {
    if at < 0 || at as usize >= cff.len() {
        return not_subset();
    }
    let at = at as usize;
    match cff[at] {
        0 => Ok(1 + num_glyphs as i64),
        3 => {
            if at + 3 > cff.len() {
                return not_subset();
            }
            let ranges = (cff[at + 1] as i64) << 8 | cff[at + 2] as i64;
            Ok(1 + 2 + 3 * ranges + 2)
        }
        _ => not_subset(),
    }
}

/// cffFDOf: the Font DICT of each glyph, from the FDSelect of a CID-keyed
/// font, or None for a name-keyed one
pub(crate) fn fd_of(fd_select: Option<&[u8]>, num_glyphs: usize, fds: usize) -> R<Option<Vec<usize>>> {
    let Some(sel) = fd_select else { return Ok(None) };
    let mut out = vec![0usize; num_glyphs];
    match sel[0] {
        0 => {
            for (gid, fd) in out.iter_mut().enumerate() {
                *fd = sel[1 + gid] as usize;
            }
        }
        3 => {
            let ranges = (sel[1] as usize) << 8 | sel[2] as usize;
            for r in 0..ranges {
                let first = (sel[3 + 3 * r] as usize) << 8 | sel[4 + 3 * r] as usize;
                // The first of the next range, or the sentinel
                let next = (sel[6 + 3 * r] as usize) << 8 | sel[7 + 3 * r] as usize;
                let fd = sel[5 + 3 * r] as usize;
                if first > next || next > num_glyphs {
                    return not_subset();
                }
                for v in &mut out[first..next] {
                    *v = fd;
                }
            }
        }
        _ => return not_subset(),
    }
    if out.iter().any(|&fd| fd >= fds) {
        return not_subset();
    }
    Ok(Some(out))
}

/// cffBias: the bias of the subroutine numbers of an INDEX of the count
pub(crate) fn bias(count: usize) -> i64 {
    if count < 1240 {
        107
    } else if count < 33900 {
        1131
    } else {
        32768
    }
}

/// cffMaxWork: the most bytes of charstrings the subroutines are looked
/// for in, which a font of nested calls that come back to the same
/// subroutines could otherwise make take as long as it likes
const MAX_WORK: usize = 1 << 24;

fn int32_at(b: &[u8], at: usize) -> i64 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as i64
}

/// cffNumber: the integer part of the number of a charstring at the offset
fn cs_number(b: &[u8], at: usize) -> i64 {
    let b0 = b[at];
    match b0 {
        28 => i16::from_be_bytes([b[at + 1], b[at + 2]]) as i64,
        32..=246 => b0 as i64 - 139,
        247..=250 => (b0 as i64 - 247) * 256 + b[at + 1] as i64 + 108,
        251..=254 => -(b0 as i64 - 251) * 256 - b[at + 1] as i64 - 108,
        _ => int32_at(b, at + 1) >> 16,
    }
}

/// cffUsage: the subroutines that the charstrings of the glyphs kept call,
/// directly or through other subroutines
struct Usage<'a> {
    cff: &'a [u8],
    global: &'a Index,
    local: Option<&'a Index>,
    used_g: Vec<bool>,
    used_l: Option<usize>, // Which of used_ls
    used_ls: Vec<Option<Vec<bool>>>,
    stack: i64,
    last: i64,
    stems: i64,
    work: usize,
    err: bool,
    stopped: bool,
    seac: bool,
}

impl Usage<'_> {
    fn run(&mut self, cs: &[u8], depth: u32) {
        if depth > 10 {
            self.err = true; // Type 2 nests subroutines 10 deep at most
            return;
        }
        self.work += cs.len();
        if self.work > MAX_WORK {
            self.err = true;
            return;
        }
        let mut i = 0;
        while i < cs.len() && !self.err && !self.stopped {
            let b0 = cs[i];
            match b0 {
                28 => {
                    if i + 3 > cs.len() {
                        self.err = true;
                        return;
                    }
                    self.last = i16::from_be_bytes([cs[i + 1], cs[i + 2]]) as i64;
                    self.stack += 1;
                    i += 3;
                }
                32..=246 => {
                    self.last = b0 as i64 - 139;
                    self.stack += 1;
                    i += 1;
                }
                247..=254 => {
                    if i + 2 > cs.len() {
                        self.err = true;
                        return;
                    }
                    self.last = if b0 <= 250 {
                        (b0 as i64 - 247) * 256 + cs[i + 1] as i64 + 108
                    } else {
                        -(b0 as i64 - 251) * 256 - cs[i + 1] as i64 - 108
                    };
                    self.stack += 1;
                    i += 2;
                }
                255 => {
                    // A 16.16 fixed number
                    if i + 5 > cs.len() {
                        self.err = true;
                        return;
                    }
                    self.last = int32_at(cs, i + 1) >> 16;
                    self.stack += 1;
                    i += 5;
                }
                1 | 3 | 18 | 23 => {
                    // The stem hints
                    self.stems += self.stack / 2;
                    self.stack = 0;
                    i += 1;
                }
                19 | 20 => {
                    // hintmask and cntrmask, and their mask
                    self.stems += self.stack / 2;
                    self.stack = 0;
                    i += 1 + ((self.stems + 7) / 8) as usize;
                }
                10 | 29 => {
                    // callsubr and callgsubr
                    if self.stack == 0 {
                        self.err = true;
                        return;
                    }
                    self.stack -= 1;
                    let subrs = if b0 == 29 { Some(self.global) } else { self.local };
                    let Some(subrs) = subrs else {
                        self.err = true;
                        return;
                    };
                    if b0 == 10 && self.used_l.is_none() {
                        self.err = true;
                        return;
                    }
                    let count = subrs.objects.len() - 1;
                    let number = self.last + bias(count);
                    if number < 0 || number as usize >= count {
                        self.err = true;
                        return;
                    }
                    let n = number as usize;
                    if b0 == 29 {
                        self.used_g[n] = true;
                    } else if let Some(Some(u)) = self.used_l.map(|l| self.used_ls[l].as_mut()) {
                        u[n] = true;
                    }
                    let cff = self.cff;
                    self.run(&cff[subrs.objects[n]..subrs.objects[n + 1]], depth + 1);
                    i += 1;
                }
                11 => return, // return
                14 => {
                    // endchar
                    if self.stack >= 4 {
                        // seac, an accented letter drawn from two others,
                        // which would have to be kept too: the font is
                        // embedded whole
                        self.seac = true;
                        self.err = true;
                    }
                    self.stopped = true;
                    return;
                }
                12 => {
                    // An escaped operator
                    self.stack = 0;
                    i += 2;
                }
                _ => {
                    self.stack = 0;
                    i += 1;
                }
            }
        }
    }
}

/// The arithmetic and storage operators of charstrings, escaped, which
/// leave numbers on the stack
const COMPUTING: [u8; 20] = [3, 4, 5, 9, 10, 11, 12, 14, 15, 18, 20, 21, 22, 23, 24, 26, 27, 28, 29, 30];

/// cffInliner: charstrings written again with each subroutine they call,
/// local or global, in place of its call (Technical Note #5177): the number
/// of the subroutine taken off the end, the bytes of the subroutine, its
/// own calls in place too, without its return. A charstring that computes
/// a number, by an arithmetic or storage operator, cannot be written so
struct Inliner<'a> {
    cff: &'a [u8],
    global: &'a Index,
    local: Option<&'a Index>,
    out: Vec<u8>,
    numbers: [usize; 48],
    stack: usize,
    stems: usize,
    work: usize,
    ended: bool,
    err: bool,
    seac: bool,
}

impl Inliner<'_> {
    /// The charstring written again with its subroutines in place: its
    /// range in out, after the charstrings written before it
    fn glyph(&mut self, cs: &[u8]) -> (usize, usize) {
        let start = self.out.len();
        self.stack = 0;
        self.stems = 0;
        self.ended = false;
        self.run(cs, 0);
        (start, self.out.len())
    }

    fn run(&mut self, cs: &[u8], depth: u32) {
        if depth > 10 {
            self.err = true;
            return;
        }
        let mut from = 0; // The bytes from here on are not written yet
        let mut i = 0;
        while i < cs.len() {
            let b0 = cs[i];
            if b0 >= 28 && b0 != 29 && b0 != 30 && b0 != 31 {
                // A number
                let n = if b0 == 28 {
                    3
                } else if b0 == 255 {
                    5
                } else if b0 >= 247 {
                    2
                } else {
                    1
                };
                if i + n > cs.len() || self.stack == 48 {
                    self.err = true;
                    return;
                }
                self.numbers[self.stack] = self.out.len() + i - from;
                self.stack += 1;
                i += n;
                continue;
            }
            let mut n = 1; // The bytes of the operator
            match b0 {
                1 | 3 | 18 | 23 => self.stems += self.stack >> 1,
                19 | 20 => {
                    self.stems += self.stack >> 1;
                    n += (self.stems + 7) >> 3;
                }
                10 | 29 => {
                    if self.stack == 0 {
                        self.err = true;
                        return;
                    }
                    self.out.extend_from_slice(&cs[from..i]);
                    self.stack -= 1;
                    let at = self.numbers[self.stack];
                    let last = cs_number(&self.out, at);
                    self.out.truncate(at);
                    let subrs = if b0 == 29 { Some(self.global) } else { self.local };
                    let Some(subrs) = subrs else {
                        self.err = true;
                        return;
                    };
                    let count = subrs.objects.len() - 1;
                    let number = last + bias(count);
                    if number < 0 || number as usize >= count {
                        self.err = true;
                        return;
                    }
                    let cff = self.cff;
                    let subr = &cff[subrs.objects[number as usize]..subrs.objects[number as usize + 1]];
                    self.work += subr.len();
                    if self.work > MAX_WORK {
                        self.err = true;
                        return;
                    }
                    self.run(subr, depth + 1);
                    if self.err || self.ended {
                        return;
                    }
                    i += 1;
                    from = i;
                    continue;
                }
                11 => {
                    self.out.extend_from_slice(&cs[from..i]);
                    return;
                }
                14 => {
                    if self.stack >= 4 {
                        self.seac = true;
                        self.err = true;
                        return;
                    }
                    self.out.extend_from_slice(&cs[from..i + 1]);
                    self.ended = true;
                    return;
                }
                12 => {
                    n = 2;
                    if i + 1 < cs.len() && COMPUTING.contains(&cs[i + 1]) {
                        self.err = true;
                        return;
                    }
                }
                _ => {}
            }
            if i + n > cs.len() {
                self.err = true;
                return;
            }
            // An operator, which takes its operands off the stack
            self.stack = 0;
            i += n;
        }
        self.out.extend_from_slice(&cs[from..i]);
    }
}

/// emptiedCFFIndex: the objects of the INDEX, those not used emptied to no
/// bytes, keeping their numbers, or every one for used None
fn emptied<'a>(cff: &'a [u8], index: &Index, used: Option<&[bool]>) -> Vec<&'a [u8]> {
    (0..index.objects.len() - 1)
        .map(|i| if used.is_none_or(|u| u[i]) { &cff[index.objects[i]..index.objects[i + 1]] } else { &[][..] })
        .collect()
}

fn subset(cff: &[u8], used: Option<&[u8]>) -> R<(Vec<u8>, Vec<bool>)> {
    if cff.len() < 4 || cff[0] != 1 {
        return not_subset(); // Not CFF version 1
    }
    let header_size = cff[2] as usize;
    let names = read_index(cff, header_size)?;
    let top_dicts = read_index(cff, names.end)?;
    if top_dicts.objects.len() != 2 {
        return not_subset(); // One font
    }
    let strings = read_index(cff, top_dicts.end)?;
    let global_subrs = read_index(cff, strings.end)?;
    let top = read_dict(&cff[top_dicts.objects[0]..top_dicts.objects[1]])?;
    let char_strings_at = match entry_of(&top, CHAR_STRINGS) {
        Some(Some(v)) if v.len() == 1 && v[0] >= 0 => v[0],
        _ => return not_subset(),
    };
    let char_strings = read_index(cff, char_strings_at as usize)?;
    let num_glyphs = char_strings.objects.len() - 1;
    if num_glyphs == 0 {
        return not_subset();
    }

    let cid_keyed = matches!(entry_of(&top, ROS), Some(Some(_)));
    let mut fd_select: Option<&[u8]> = None;
    if cid_keyed {
        match entry_of(&top, CID_COUNT) {
            Some(Some(c)) => {
                if c.len() != 1 || c[0] < num_glyphs as i64 {
                    return not_subset();
                }
            }
            _ if num_glyphs > 8720 => return not_subset(), // The default CIDCount
            _ => {}
        }
        let at = match entry_of(&top, FD_SELECT) {
            Some(Some(v)) if v.len() == 1 => v[0],
            _ => return not_subset(),
        };
        fd_select = Some(block(cff, at, fd_select_length(cff, at, num_glyphs)?)?);
    }
    // The Font DICTs of a CID-keyed font, each with its Private DICT, or the
    // Private DICT of a name-keyed one, which becomes its one Font DICT's
    let mut privates: Vec<PrivateDict> = Vec::new();
    let mut font_dicts: Vec<Vec<Entry>> = Vec::new();
    if cid_keyed {
        let at = match entry_of(&top, FD_ARRAY) {
            Some(Some(v)) if v.len() == 1 && v[0] >= 0 => v[0] as usize,
            _ => return not_subset(),
        };
        let fd_array = read_index(cff, at)?;
        for w in fd_array.objects.windows(2) {
            let entries = read_dict(&cff[w[0]..w[1]])?;
            let private1 = match entry_of(&entries, PRIVATE) {
                Some(Some(v)) if v.len() == 2 => v.clone(),
                _ => return not_subset(),
            };
            privates.push(read_private(cff, private1[0], private1[1])?);
            font_dicts.push(entries);
        }
    } else {
        let private1 = match entry_of(&top, PRIVATE) {
            Some(Some(v)) if v.len() == 2 => v.clone(),
            _ => return not_subset(),
        };
        privates.push(read_private(cff, private1[0], private1[1])?);
        // Its one Font DICT has the identity matrix, written, and its Top
        // DICT its FontMatrix, its own or the default, written
        font_dicts.push(vec![
            Entry { op: FONT_MATRIX, raw: IDENTITY_MATRIX.to_vec(), integers: None },
            Entry { op: PRIVATE, raw: Vec::new(), integers: None },
        ]);
    }

    // The glyphs kept, by their numbers in the font, which are their CIDs
    let mut kept = vec![false; num_glyphs];
    let mut kept_gids = Vec::new();
    for gid in 0..num_glyphs {
        if used.is_none_or(|u| gid == 0 || (gid < u.len() && u[gid] != 0)) {
            kept[gid] = true;
            kept_gids.push(gid);
        }
    }
    let originals: Vec<&[u8]> =
        kept_gids.iter().map(|&g| &cff[char_strings.objects[g]..char_strings.objects[g + 1]]).collect();

    // The subroutines the glyphs kept call, the others emptied. A font
    // whose charstrings cannot be followed keeps them all.
    let fd_of = fd_of(fd_select, num_glyphs, privates.len())?;
    let fd_of_gid = |gid: usize| fd_of.as_ref().map_or(0, |f| f[gid]);
    let mut usage = Usage {
        cff,
        global: &global_subrs,
        local: None,
        used_g: vec![false; global_subrs.objects.len() - 1],
        used_l: None,
        used_ls: privates.iter().map(|p| p.subrs.as_ref().map(|s| vec![false; s.objects.len() - 1])).collect(),
        stack: 0,
        last: 0,
        stems: 0,
        work: 0,
        err: used.is_none(), // Every glyph and subroutine kept
        stopped: false,
        seac: false,
    };
    // The glyphs of a subset written with the subroutines they call in
    // place of their calls, and no subroutines then, or, when that cannot
    // be done, with the subroutines they call
    let mut inlined_out: Option<Inlined> = None;
    if used.is_some() {
        let size: usize = originals.iter().map(|g| g.len()).sum();
        let mut inliner = Inliner {
            cff,
            global: &global_subrs,
            local: None,
            out: Vec::with_capacity(3 * size),
            numbers: [0; 48],
            stack: 0,
            stems: 0,
            work: 0,
            ended: false,
            err: false,
            seac: false,
        };
        let mut ranges = Vec::with_capacity(kept_gids.len());
        for (i, &gid) in kept_gids.iter().enumerate() {
            if inliner.err {
                break;
            }
            inliner.local = privates[fd_of_gid(gid)].subrs.as_ref();
            ranges.push(inliner.glyph(originals[i]));
        }
        if inliner.seac {
            return not_subset();
        }
        if !inliner.err {
            inlined_out = Some((inliner.out, ranges));
            for u in usage.used_ls.iter_mut().flatten() {
                u.iter_mut().for_each(|b| *b = false);
            }
        }
    }
    if inlined_out.is_none() {
        for (i, &gid) in kept_gids.iter().enumerate() {
            if usage.err {
                break;
            }
            let fd = fd_of_gid(gid);
            usage.local = None;
            usage.used_l = None;
            if fd < privates.len() && privates[fd].subrs.is_some() {
                usage.local = privates[fd].subrs.as_ref();
                usage.used_l = Some(fd);
            }
            usage.stack = 0;
            usage.stems = 0;
            usage.stopped = false;
            usage.run(originals[i], 0);
        }
    }
    let mut used_g: Option<Vec<bool>> = Some(std::mem::take(&mut usage.used_g));
    let mut used_l: Vec<Option<Vec<bool>>> = std::mem::take(&mut usage.used_ls);
    if usage.err {
        if usage.work > MAX_WORK || usage.seac {
            return not_subset();
        }
        used_g = None; // Kept whole
        used_l.iter_mut().for_each(|u| *u = None);
    }
    let glyphs: Vec<&[u8]> = match &inlined_out {
        Some((out, ranges)) => ranges.iter().map(|&(a, b)| &out[a..b]).collect(),
        None => originals.clone(),
    };

    // The Font DICTs the glyphs kept use, in their order in the font, and
    // the new number of each
    let mut used_fd = vec![false; privates.len()];
    for &gid in &kept_gids {
        used_fd[fd_of_gid(gid)] = true;
    }
    let mut new_fd = vec![0usize; privates.len()];
    let mut fds: Vec<usize> = Vec::new();
    for (fd, &u) in used_fd.iter().enumerate() {
        if u {
            new_fd[fd] = fds.len();
            fds.push(fd);
        }
    }
    let fd_of_glyph: Vec<u8> = kept_gids.iter().map(|&gid| new_fd[fd_of_gid(gid)] as u8).collect();

    // The blocks: the Name INDEX again; the String INDEX of the strings the
    // Top DICT and the Font DICTs kept name, in the order they name them, a
    // name-keyed font's with those of its ROS, Adobe and Identity, after
    // them; the charset of the CIDs; the FDSelect; the CharStrings
    let name_index = index_bytes(&emptied(cff, &names, None));
    let mut sids = Strings { old: emptied(cff, &strings, None), kept: Vec::new(), sids: HashMap::new() };
    let mut entries = Vec::new();
    for e in &top {
        if matches!(e.op, CHARSET | ENCODING | CHAR_STRINGS | PRIVATE | FD_ARRAY | FD_SELECT) {
            continue;
        }
        entries.push(sids.renumber(e)?);
    }
    let kept_font_dicts: Vec<Vec<Entry>> =
        fds.iter().map(|&fd| font_dicts[fd].iter().map(|e| sids.renumber(e)).collect::<R<_>>()).collect::<R<_>>()?;
    if !cid_keyed {
        let sid = 391 + sids.kept.len() as i64;
        sids.kept.push(b"Adobe".to_vec());
        sids.kept.push(b"Identity".to_vec());
        let mut ros = Vec::new();
        append_integer(&mut ros, sid);
        append_integer(&mut ros, sid + 1);
        append_integer(&mut ros, 0);
        ros.extend_from_slice(&[12, 30]);
        entries.insert(0, Entry { op: ROS, raw: ros, integers: None });
        if !top.iter().any(|e| e.op == FONT_MATRIX) {
            entries.push(Entry { op: FONT_MATRIX, raw: THOUSANDTH_MATRIX.to_vec(), integers: None });
        }
        let mut count = Vec::new();
        append_integer(&mut count, num_glyphs as i64);
        count.extend_from_slice(&[12, 34]);
        entries.push(Entry { op: CID_COUNT, raw: count, integers: None });
    }
    let kept_strings: Vec<&[u8]> = sids.kept.iter().map(|v| v.as_slice()).collect();
    let string_index = index_bytes(&kept_strings);
    for op in [CHARSET, FD_SELECT, CHAR_STRINGS, FD_ARRAY] {
        entries.push(Entry { op, raw: Vec::new(), integers: None });
    }
    let charset = charset_of(&kept_gids[1..]);
    let fd_select_new = fd_select_of(&fd_of_glyph);
    // The CharStrings, written straight into the table: the glyphs with
    // their subroutines in place may be megabytes
    let new_char_strings_length = index_length(&glyphs);
    // An INDEX of subroutines none of which is called is left out, global
    // ones as an empty INDEX, local ones with their Subrs operator: one of
    // objects of no bytes alone is not read by FreeType
    let globals: Vec<&[u8]> = if used_g.as_ref().is_some_and(|u| !u.contains(&true)) {
        Vec::new()
    } else {
        emptied(cff, &global_subrs, used_g.as_deref())
    };
    let new_global_subrs = index_bytes(&globals);

    // Each Private DICT of a Font DICT kept written again with its local
    // subroutines right after it, at its size
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut dict_sizes: Vec<i64> = Vec::new();
    for &fd in &fds {
        let p = &privates[fd];
        let used_of_fd = used_l[fd].as_deref();
        let drop_subrs = p.subrs.is_some() && used_of_fd.is_some_and(|u| !u.contains(&true));
        let entries_p: Vec<Entry> =
            if drop_subrs { p.entries.iter().filter(|e| e.op != SUBRS).cloned().collect() } else { p.entries.clone() };
        let subrs = if drop_subrs { None } else { p.subrs.as_ref() };
        let mut offsets = HashMap::new();
        if subrs.is_some() {
            offsets.insert(SUBRS, 0);
        }
        let size = write_dict(&entries_p, &offsets, 0).len() as i64;
        if subrs.is_some() {
            offsets.insert(SUBRS, size);
        }
        let mut b = write_dict(&entries_p, &offsets, 0);
        if let Some(subrs) = subrs {
            append_index(&mut b, &emptied(cff, subrs, used_of_fd));
        }
        dict_sizes.push(size);
        blocks.push(b);
    }

    // The layout: the Top DICT and the Font DICTs have the same size
    // whatever their offsets, so they are written once with none to know
    // where the blocks after them go, and once more with their offsets
    let top_offsets = |a: i64, b: i64, c: i64, d: i64| -> HashMap<u32, i64> {
        HashMap::from([(CHARSET, a), (FD_SELECT, b), (CHAR_STRINGS, c), (FD_ARRAY, d)])
    };
    let font_dict_of = |i: usize, private_at: i64| {
        write_dict(&kept_font_dicts[i], &HashMap::from([(PRIVATE, private_at)]), dict_sizes[i])
    };
    let top_size = write_dict(&entries, &top_offsets(0, 0, 0, 0), 0).len();
    let top_index_size = index_bytes(&[&vec![0u8; top_size]]).len();
    let mut at = header_size + name_index.len() + top_index_size + string_index.len() + new_global_subrs.len();
    let charset_at = at;
    at += charset.len();
    let fd_select_at = at;
    at += fd_select_new.len();
    let char_strings_new_at = at;
    at += new_char_strings_length;
    let fd_array_at = at;
    let zero_dicts: Vec<Vec<u8>> = (0..fds.len()).map(|i| font_dict_of(i, 0)).collect();
    at += index_bytes(&zero_dicts.iter().map(|d| d.as_slice()).collect::<Vec<_>>()).len();
    let mut private_ats = Vec::new();
    for b in &blocks {
        private_ats.push(at as i64);
        at += b.len();
    }
    let dicts: Vec<Vec<u8>> = (0..fds.len()).map(|i| font_dict_of(i, private_ats[i])).collect();
    let fd_array = index_bytes(&dicts.iter().map(|d| d.as_slice()).collect::<Vec<_>>());
    let new_top = write_dict(
        &entries,
        &top_offsets(charset_at as i64, fd_select_at as i64, char_strings_new_at as i64, fd_array_at as i64),
        0,
    );

    let mut out = Vec::with_capacity(at);
    out.extend_from_slice(&cff[..header_size]);
    out.extend_from_slice(&name_index);
    append_index(&mut out, &[&new_top]);
    for b in [&string_index, &new_global_subrs, &charset, &fd_select_new] {
        out.extend_from_slice(b);
    }
    append_index(&mut out, &glyphs);
    drop(glyphs);
    drop(inlined_out);
    out.extend_from_slice(&fd_array);
    for b in &blocks {
        out.extend_from_slice(b);
    }
    if out.len() != at {
        return not_subset();
    }
    Ok((out, kept))
}

fn sid_operands(op: u32) -> Option<usize> {
    match op {
        0..=4 => Some(1),
        x if x == 12 << 8 || x == (12 << 8 | 21) || x == (12 << 8 | 22) || x == (12 << 8 | 38) => Some(1),
        ROS => Some(2),
        _ => None,
    }
}

struct Strings<'a> {
    old: Vec<&'a [u8]>,
    kept: Vec<Vec<u8>>,
    sids: HashMap<i64, i64>,
}

impl Strings<'_> {
    fn renumber(&mut self, e: &Entry) -> R<Entry> {
        let Some(n) = sid_operands(e.op) else { return Ok(e.clone()) };
        let Some(ints) = &e.integers else { return not_subset() };
        if ints.len() < n {
            return not_subset();
        }
        let mut raw = Vec::new();
        let mut out = Vec::new();
        for (i, &v0) in ints.iter().enumerate() {
            let mut v = v0;
            if i < n && v >= 391 {
                if v - 391 >= self.old.len() as i64 {
                    return not_subset();
                }
                let sid = match self.sids.get(&v) {
                    Some(&s) => s,
                    None => {
                        let s = 391 + self.kept.len() as i64;
                        self.sids.insert(v, s);
                        self.kept.push(self.old[(v - 391) as usize].to_vec());
                        s
                    }
                };
                v = sid;
            }
            append_integer(&mut raw, v);
            out.push(v);
        }
        if e.op > 0xff {
            raw.push(12);
        }
        raw.push(e.op as u8);
        Ok(Entry { op: e.op, raw, integers: Some(out) })
    }
}

fn append_integer(out: &mut Vec<u8>, v: i64) {
    if (-107..=107).contains(&v) {
        out.push((v + 139) as u8);
    } else if (108..=1131).contains(&v) {
        let w = v - 108;
        out.push(((w >> 8) + 247) as u8);
        out.push(w as u8);
    } else if (-1131..=-108).contains(&v) {
        let w = -v - 108;
        out.push(((w >> 8) + 251) as u8);
        out.push(w as u8);
    } else if (-32768..=32767).contains(&v) {
        out.extend_from_slice(&[28, (v >> 8) as u8, v as u8]);
    } else {
        append_offset(out, v);
    }
}

fn ranges(cids: &[usize], max: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cids.len() {
        let mut j = i;
        while j + 1 < cids.len() && cids[j + 1] == cids[j] + 1 && j + 1 - i <= max {
            j += 1;
        }
        out.push((cids[i], j - i));
        i = j + 1;
    }
    out
}

fn charset_of(cids: &[usize]) -> Vec<u8> {
    let r1 = ranges(cids, 0xff);
    let r2 = ranges(cids, 0xffff);
    let (s0, s1, s2) = (1 + 2 * cids.len(), 1 + 3 * r1.len(), 1 + 4 * r2.len());
    let mut out = Vec::new();
    if s0 <= s1 && s0 <= s2 {
        out.push(0);
        for &c in cids {
            out.extend_from_slice(&[(c >> 8) as u8, c as u8]);
        }
    } else if s1 <= s2 {
        out.push(1);
        for (first, n) in r1 {
            out.extend_from_slice(&[(first >> 8) as u8, first as u8, n as u8]);
        }
    } else {
        out.push(2);
        for (first, n) in r2 {
            out.extend_from_slice(&[(first >> 8) as u8, first as u8, (n >> 8) as u8, n as u8]);
        }
    }
    out
}

fn fd_select_of(fd_of: &[u8]) -> Vec<u8> {
    let firsts: Vec<usize> = (0..fd_of.len()).filter(|&g| g == 0 || fd_of[g] != fd_of[g - 1]).collect();
    let mut out = Vec::new();
    if 5 + 3 * firsts.len() > fd_of.len() {
        out.push(0);
        out.extend_from_slice(fd_of);
        return out;
    }
    out.extend_from_slice(&[3, (firsts.len() >> 8) as u8, firsts.len() as u8]);
    for &first in &firsts {
        out.extend_from_slice(&[(first >> 8) as u8, first as u8, fd_of[first]]);
    }
    out.extend_from_slice(&[(fd_of.len() >> 8) as u8, fd_of.len() as u8]);
    out
}
