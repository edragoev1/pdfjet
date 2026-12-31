//! The instances of variable fonts of CFF2 outlines, variable .otf files such
//! as Adobe's Source Serif 4 and Source Sans 3: the CFF2 table, as the
//! OpenType specification, version 1.9, describes it, its charstrings run at
//! the coordinates of the instance, their blends resolved and their
//! subroutines called, and written again as the charstrings of a CFF table
//! of version 1 (Technical Notes #5176 and #5177), which a static .otf has.
//! The advance widths are those of the HVAR table at the coordinates. The
//! port of Go's varcff2.go: the same bytes, for the same font and values.
//!
//! The instance is a CIDFont of the ordering Adobe-Identity-0, each glyph
//! its own CID, of one Font DICT and no subroutines, as cff_subset.rs writes
//! a font. Its charstrings draw the outlines and no hints, as viewers draw a
//! PDF's text at any size, which the instances of TrueType fonts leave out
//! too: each point is rounded to the unit of the font, as the points of a
//! glyf table are, and the path written with rmoveto, rlineto and rrcurveto
//! alone.
//!
//! A float made an integer is made one as Go makes it on amd64 (go_int), and
//! the integers of a malformed font's points are added and subtracted with
//! wrapping, as Go's are: the same bytes, and never a panic.

use super::{Instancer, ItemVarStore, Points, R, Sfnt, Shape, bad, ot_round};
use crate::cff_subset::{IDENTITY_MATRIX, THOUSANDTH_MATRIX, append_index, append_offset, index_length};
use crate::svg_gradient::cubic_reach;
use std::borrow::Cow;
use std::collections::BTreeMap;

// The operators of the DICTs of a CFF2 table that the instance reads
const CHAR_STRINGS: i64 = 17;
const PRIVATE: i64 = 18;
const SUBRS: i64 = 19;
const VS_INDEX: i64 = 22;
const BLEND: i64 = 23;
const VSTORE: i64 = 24;
const FONT_MATRIX: i64 = 12 << 8 | 7;
const FD_ARRAY: i64 = 12 << 8 | 36;
const FD_SELECT: i64 = 12 << 8 | 37;

/// The most operands a charstring of CFF2 may have on its stack
const MAX_STACK: usize = 513;

/// How deep subroutines may call each other
const MAX_DEPTH: i32 = 10;

/// The most operators a glyph's charstring may run, its subroutines
/// included: a font of subroutines that call each other ten deep, each
/// calling many, would run billions
const MAX_OPS: i64 = 1 << 16;

/// How much work the charstrings of a CFF2 table may do in all, an operator
/// run or a point made each costing 1, for each byte of the table, and for
/// each of 65,536 more: the fonts tried, Source Sans 3 the most, do 1.23 for
/// each byte. The limit of a glyph alone would let an invalid font of 65,535
/// glyphs, each calling one long subroutine, make billions of points
const WORK_PER_BYTE: i64 = 16;

/// The integer of a float as Go makes it on amd64: toward zero, and the
/// least i64 for NaN and for a float outside the range of i64
fn go_int(v: f64) -> i64 {
    if (-9223372036854775808.0..9223372036854775808.0).contains(&v) { v as i64 } else { i64::MIN }
}

/// ot_round of a value that a malformed font may make as large as it likes
fn go_round(v: f64) -> i64 {
    go_int((v + 0.5).floor())
}

/// The CFF2 table of a variable font, read once for its instances: its
/// INDEXes as the offsets of their objects in the table
pub(super) struct Cff2Font {
    char_strings: Vec<(i64, i64)>,
    global_subrs: Vec<(i64, i64)>,
    fds: Vec<Cff2Fd>,
    /// The Font DICT of each glyph
    fd_of: Vec<usize>,
    /// The offset of the item variation store, or -1
    vstore: i64,
    /// The Top DICT's FontMatrix
    font_matrix: Option<Vec<f64>>,
}

/// A Font DICT of a CFF2 table: the local subroutines of its Private DICT
/// and the vsindex its charstrings start with
#[derive(Default)]
struct Cff2Fd {
    subrs: Vec<(i64, i64)>,
    vsindex: i64,
}

/// The advance widths of the hmtx table of a font of CFF2 outlines, whose
/// side bearings are those of the outlines of each instance, and its CFF2
/// table
pub(super) fn read_cff2_metrics(file: &[u8], shape: &Shape) -> R<(Points, Cff2Font)> {
    let maxp = shape.needed(file, b"maxp")?;
    let hhea = shape.needed(file, b"hhea")?;
    let hmtx = shape.needed(file, b"hmtx")?;
    let num_glyphs = maxp.u16(4)?;
    let num_metrics = hhea.u16(34)?;
    if num_metrics == 0 || num_metrics > num_glyphs {
        return bad("no horizontal metrics");
    }
    let n = num_glyphs as usize;
    let mut points = Points { advance: Vec::with_capacity(n), lsb: vec![0; n], ..Points::default() };
    for gid in 0..num_glyphs {
        points.advance.push(hmtx.u16(4 * gid.min(num_metrics - 1))?);
    }
    let font = read_cff2(shape.needed(file, b"CFF2")?, num_glyphs)?;
    Ok((points, font))
}

/// The CFF2 table of the font, of num_glyphs glyphs
fn read_cff2(t: Sfnt, num_glyphs: i64) -> R<Cff2Font> {
    if t.u8(0)? != 2 {
        return bad(&format!("a CFF2 table of the major version {}", t.u8(0)?));
    }
    let header_size = t.u8(2)?;
    let top_size = t.u16(3)?;
    let mut font = Cff2Font {
        char_strings: Vec::new(),
        global_subrs: Vec::new(),
        fds: Vec::new(),
        fd_of: Vec::new(),
        vstore: -1,
        font_matrix: None,
    };
    let top = t.slice(header_size, header_size + top_size)?;
    let (mut char_strings, mut fd_array, mut fd_select) = (-1, -1, -1);
    read_dict(top, |op, operands| match op {
        CHAR_STRINGS => char_strings = offset_of(operands),
        FD_ARRAY => fd_array = offset_of(operands),
        FD_SELECT => fd_select = offset_of(operands),
        VSTORE => font.vstore = offset_of(operands),
        FONT_MATRIX if operands.len() == 6 => font.font_matrix = Some(operands.to_vec()),
        _ => {}
    })?;
    if char_strings < 0 || fd_array < 0 {
        return bad("a CFF2 table of no CharStrings or no FDArray");
    }
    font.global_subrs = read_index(t, header_size + top_size)?;
    font.char_strings = read_index(t, char_strings)?;
    if font.char_strings.len() as i64 != num_glyphs {
        return bad("a CFF2 table not of the glyphs of the maxp table");
    }
    let fds = read_index(t, fd_array)?;
    if fds.is_empty() {
        return bad("a CFF2 table of no Font DICTs");
    }
    for (start, end) in fds {
        let mut private = (0, 0);
        read_dict(t.slice(start, end)?, |op, operands| {
            if op == PRIVATE && operands.len() == 2 {
                private = (go_int(operands[0]), go_int(operands[1]));
            }
        })?;
        font.fds.push(read_private(t, private.0, private.1)?);
    }
    font.fd_of = vec![0; num_glyphs as usize];
    if fd_select >= 0 {
        read_fd_select(t, &mut font, fd_select, num_glyphs)?;
    } else if font.fds.len() > 1 {
        return bad("a CFF2 table of many Font DICTs and no FDSelect");
    }
    Ok(font)
}

/// The Private DICT of the size at the offset: its local subroutines and its
/// vsindex
fn read_private(t: Sfnt, size: i64, offset: i64) -> R<Cff2Fd> {
    let mut fd = Cff2Fd::default();
    if size < 0 || offset < 0 || size > t.len() - offset {
        return bad("a Private DICT outside the CFF2 table");
    }
    let mut subrs = -1;
    read_dict(t.slice(offset, offset + size)?, |op, operands| match op {
        SUBRS => subrs = offset_of(operands),
        VS_INDEX => fd.vsindex = offset_of(operands),
        _ => {}
    })?;
    if subrs >= 0 {
        fd.subrs = read_index(t, offset + subrs)?;
    }
    Ok(fd)
}

/// The Font DICT of each glyph, from the FDSelect at the offset, of the
/// format 0, 3 or 4
fn read_fd_select(t: Sfnt, font: &mut Cff2Font, at: i64, num_glyphs: i64) -> R<()> {
    let fds = font.fds.len() as i64;
    match t.u8(at)? {
        0 => {
            for gid in 0..num_glyphs {
                let fd = t.u8(at + 1 + gid)?;
                if fd >= fds {
                    return bad("an FDSelect of a Font DICT it has not");
                }
                font.fd_of[gid as usize] = fd as usize;
            }
            Ok(())
        }
        3 => fd_ranges(t, &mut font.fd_of, fds, t.u16(at + 1)?, at + 3, false),
        4 => fd_ranges(t, &mut font.fd_of, fds, t.u32(at + 1)?, at + 5, true),
        _ => bad("an FDSelect of an unknown format"),
    }
}

/// The ranges of an FDSelect of the format 3, or of the format 4 (long):
/// each its first glyph, of 2 or 4 bytes, and its Font DICT, of 1 or 2, and
/// a sentinel after them
fn fd_ranges(t: Sfnt, fd_of: &mut [usize], fds: i64, count: i64, first: i64, long: bool) -> R<()> {
    let read = |at: i64| if long { t.u32(at) } else { t.u16(at) };
    let step = if long { 6 } else { 3 };
    for i in 0..count {
        let record = first + i * step;
        let start = read(record)?;
        let fd = if long { t.u16(record + step - 2)? } else { t.u8(record + step - 1)? };
        let mut end = read(first + count * step)?;
        if i + 1 < count {
            end = read(record + step)?;
        }
        if start > end || end > fd_of.len() as i64 || fd >= fds {
            return bad("an FDSelect of ranges out of order");
        }
        for gid in start..end {
            fd_of[gid as usize] = fd as usize;
        }
    }
    Ok(())
}

/// The one operand of an offset, or -1 for operands that are not one offset
fn offset_of(operands: &[f64]) -> i64 {
    if operands.len() != 1 || operands[0] < 0.0 || operands[0] > i32::MAX as f64 {
        return -1;
    }
    operands[0] as i64
}

/// The objects of the INDEX at the offset, whose count is a Card32 in a
/// CFF2 table
fn read_index(t: Sfnt, at: i64) -> R<Vec<(i64, i64)>> {
    let count = t.u32(at)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let off_size = t.u8(at + 4)?;
    if !(1..=4).contains(&off_size) || count > (t.len() - at) / off_size {
        return bad("an INDEX of the CFF2 table that cannot be read");
    }
    let offsets = at + 5;
    let data = offsets + (count + 1) * off_size - 1;
    let offset = |i: i64| -> R<i64> {
        let mut v = 0;
        for k in 0..off_size {
            v = v << 8 | t.u8(offsets + i * off_size + k)?;
        }
        Ok(data + v)
    };
    let mut objects = Vec::with_capacity(count as usize);
    let mut previous = offset(0)?;
    for i in 0..count {
        let next = offset(i + 1)?;
        if next < previous || next > t.len() {
            return bad("an INDEX of the CFF2 table of offsets out of order");
        }
        objects.push((previous, next));
        previous = next;
    }
    Ok(objects)
}

/// The operators of a DICT, each given its operands. The operands a blend
/// makes are those of its default values: the Top DICT and the Font DICTs
/// have none, and of a Private DICT the instance keeps only the local
/// subroutines and the vsindex, which do not vary
fn read_dict(d: Sfnt, mut operator: impl FnMut(i64, &[f64])) -> R<()> {
    let mut operands: Vec<f64> = Vec::new();
    let mut at = 0;
    while at < d.len() {
        let b0 = d.u8(at)?;
        match b0 {
            0..=21 => {
                let mut op = b0;
                at += 1;
                if b0 == 12 {
                    op = 12 << 8 | d.u8(at)?;
                    at += 1;
                }
                operator(op, &operands);
                operands.clear();
            }
            BLEND => {
                // The values blended are those of a hint of the Private
                // DICT, which the instance does not keep: they are let go
                at += 1;
                operands.clear();
            }
            VS_INDEX | VSTORE => {
                operator(b0, &operands);
                operands.clear();
                at += 1;
            }
            28 => {
                operands.push(d.i16(at + 1)? as f64);
                at += 3;
            }
            29 => {
                operands.push(d.i32(at + 1)? as f64);
                at += 5;
            }
            30 => {
                let (v, next) = read_real(d, at + 1)?;
                operands.push(v);
                at = next;
            }
            32..=246 => {
                operands.push((b0 - 139) as f64);
                at += 1;
            }
            247..=250 => {
                operands.push(((b0 - 247) * 256 + d.u8(at + 1)? + 108) as f64);
                at += 2;
            }
            251..=254 => {
                operands.push((-(b0 - 251) * 256 - d.u8(at + 1)? - 108) as f64);
                at += 2;
            }
            _ => return bad("a DICT of the CFF2 table that cannot be read"),
        }
        if operands.len() > MAX_STACK {
            return bad("a DICT of too many operands");
        }
    }
    Ok(())
}

/// The real number of a DICT, its nibbles after the byte 30, and where it
/// ends
fn read_real(d: Sfnt, mut at: i64) -> R<(f64, i64)> {
    let mut text = Vec::new();
    loop {
        let b = d.u8(at)?;
        at += 1;
        for nibble in [b >> 4, b & 15] {
            match nibble {
                0..=9 => text.push(b'0' + nibble as u8),
                0xa => text.push(b'.'),
                0xb => text.push(b'E'),
                0xc => text.extend_from_slice(b"E-"),
                0xe => text.push(b'-'),
                0xf => return Ok((parse_real(&text), at)),
                _ => {}
            }
        }
        if text.len() > 64 {
            return bad("a real number of a DICT too long");
        }
    }
}

/// The real number of the text of a DICT's nibbles, 0 for one that is not a
/// number
fn parse_real(text: &[u8]) -> f64 {
    let (mut mantissa, mut exponent, mut scale) = (0.0f64, 0i64, 0i64);
    let (mut negative, mut in_exponent, mut negative_exponent, mut point) = (false, false, false, false);
    for (i, &c) in text.iter().enumerate() {
        if c == b'-' && i == 0 {
            negative = true;
        } else if c == b'-' && in_exponent {
            negative_exponent = true;
        } else if c == b'E' {
            in_exponent = true;
        } else if c == b'.' {
            point = true;
        } else if in_exponent {
            exponent = exponent * 10 + (c - b'0') as i64;
            if exponent > 400 {
                return 0.0;
            }
        } else {
            // A minus sign in the middle counts as Go counts it, its byte
            // less '0' wrapping to 253
            mantissa = mantissa * 10.0 + c.wrapping_sub(b'0') as f64;
            if point {
                scale += 1;
            }
        }
    }
    if negative_exponent {
        exponent = -exponent;
    }
    let mut v = mantissa * go_pow10(exponent - scale);
    if negative {
        v = -v;
    }
    if v.is_nan() || v.is_infinite() {
        return 0.0;
    }
    v
}

/// 10 to the power of a whole number as Go's math.Pow reckons it, which
/// powi does not: 10 as 0.625 times 2^4, the mantissa squared and the
/// exponent doubled for each bit of n, then for a negative n one over the
/// product, and the power of two applied last
fn go_pow10(n: i64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return 10.0;
    }
    let (mut a1, mut ae) = (1.0f64, 0i64);
    let (mut x1, mut xe) = (0.625f64, 4i64);
    let mut i = n.abs();
    while i != 0 {
        if !(-(1 << 12)..=1 << 12).contains(&xe) {
            ae += xe;
            break;
        }
        if i & 1 == 1 {
            a1 *= x1;
            ae += xe;
        }
        x1 *= x1;
        xe <<= 1;
        if x1 < 0.5 {
            x1 += x1;
            xe -= 1;
        }
        i >>= 1;
    }
    if n < 0 {
        a1 = 1.0 / a1;
        ae = -ae;
    }
    go_ldexp(a1, ae)
}

/// frac times 2^exp as Go's math.Ldexp makes it: rounded once, 0 or an
/// infinity past the doubles
fn go_ldexp(frac: f64, exp: i64) -> f64 {
    if frac == 0.0 || frac.is_infinite() || frac.is_nan() {
        return frac;
    }
    let (mut frac, mut exp) = (frac, exp);
    if frac.abs() < f64::MIN_POSITIVE {
        frac *= (1u64 << 52) as f64;
        exp -= 52;
    }
    let mut x = frac.to_bits();
    exp += ((x >> 52) & 0x7FF) as i64 - 1023;
    if exp < -1075 {
        return 0.0f64.copysign(frac);
    }
    if exp > 1023 {
        return f64::INFINITY.copysign(frac);
    }
    let mut m = 1.0;
    if exp < -1022 {
        // A subnormal
        exp += 53;
        m = 1.0 / (1u64 << 53) as f64;
    }
    x &= !(0x7FF << 52);
    x |= ((exp + 1023) as u64) << 52;
    m * f64::from_bits(x)
}

/// The outline of a glyph of the instance: its points, rounded, each of a
/// moveto, a lineto or the three of a curveto
#[derive(Default)]
struct Cff2Glyph {
    /// 'M', 'L' and 'C', one for each point or each three
    ops: Vec<u8>,
    /// x and y of each point
    points: Vec<i64>,
}

/// Runs the charstrings of a glyph at the coordinates of an instance
struct Runner<'a> {
    font: &'a Cff2Font,
    t: Sfnt<'a>,
    store: Option<ItemVarStore<'a>>,
    fd: usize,
    stack: Vec<f64>,
    /// The scalars of the regions of each vsindex, worked out once
    scalars_of: Vec<Option<Vec<f64>>>,
    vsindex: i64,
    ops: i64,
    /// The work left in the whole font: each operator and each point costs 1
    work: i64,
    stems: i64,
    x: f64,
    y: f64,
    /// The outline of the glyph run, its buffers used again for the next
    glyph: Cff2Glyph,
}

impl ItemVarStore<'_> {
    /// The scalars of the regions of the item variation data of the index,
    /// at the coordinates
    fn region_scalars(&self, outer: i64) -> R<Vec<f64>> {
        if outer < 0 || outer >= self.data.len() as i64 {
            return bad("a vsindex of item variation data the store has not");
        }
        let d = self.data[outer as usize];
        let count = self.t.u16(d + 4)?;
        let mut scalars = Vec::with_capacity(count as usize);
        for k in 0..count {
            let region = self.t.u16(d + 6 + 2 * k)? as usize;
            if region >= self.scalars.len() {
                return bad("an item variation of a region that is not in the list");
            }
            scalars.push(self.scalars[region]);
        }
        Ok(scalars)
    }
}

/// The bias of the numbers of the subroutines of an INDEX
fn subr_bias(count: usize) -> i64 {
    match count {
        0..1240 => 107,
        1240..33900 => 1131,
        _ => 32768,
    }
}

impl<'a> Runner<'a> {
    fn new(font: &'a Cff2Font, t: Sfnt<'a>, store: Option<ItemVarStore<'a>>, work: i64) -> Self {
        Runner {
            font,
            t,
            store,
            fd: 0,
            stack: Vec::with_capacity(MAX_STACK),
            scalars_of: Vec::new(),
            vsindex: 0,
            ops: 0,
            work,
            stems: 0,
            x: 0.0,
            y: 0.0,
            glyph: Cff2Glyph::default(),
        }
    }

    /// The outline of the glyph, its charstring run, in self.glyph until the
    /// next outline
    fn outline(&mut self, gid: usize) -> R<()> {
        self.glyph.ops.clear();
        self.glyph.points.clear();
        self.fd = self.font.fd_of[gid];
        self.stack.clear();
        self.vsindex = self.font.fds[self.fd].vsindex;
        (self.ops, self.stems) = (0, 0);
        (self.x, self.y) = (0.0, 0.0);
        let (start, end) = self.font.char_strings[gid];
        self.run(self.t.slice(start, end)?, 0)
    }

    /// The scalars of the regions of the current vsindex, worked out the
    /// first time it blends
    fn scalars(&mut self) -> R<&[f64]> {
        let v = self.vsindex;
        let known = v >= 0 && (v as usize) < self.scalars_of.len() && self.scalars_of[v as usize].is_some();
        if !known {
            let Some(store) = &self.store else {
                return bad("a blend in a CFF2 table of no item variation store");
            };
            let scalars = store.region_scalars(v)?;
            // region_scalars refuses a vsindex outside the store's data
            if self.scalars_of.len() <= v as usize {
                self.scalars_of.resize(v as usize + 1, None);
            }
            self.scalars_of[v as usize] = Some(scalars);
        }
        Ok(self.scalars_of[v as usize].as_deref().unwrap_or_default())
    }

    /// A unit of the work left in the font spent
    fn spend(&mut self) -> R<()> {
        self.work -= 1;
        if self.work < 0 {
            return bad("a CFF2 table of more work than its size can hold");
        }
        Ok(())
    }

    /// Runs a charstring, or a subroutine at the depth
    fn run(&mut self, cs: Sfnt<'a>, depth: i32) -> R<()> {
        if depth > MAX_DEPTH {
            return bad("subroutines that call each other too deep");
        }
        let mut at = 0;
        while at < cs.len() {
            let b0 = cs.u8(at)?;
            if b0 >= 32 || b0 == 28 {
                let v = match b0 {
                    28 => {
                        at += 3;
                        cs.i16(at - 2)? as f64
                    }
                    32..=246 => {
                        at += 1;
                        (b0 - 139) as f64
                    }
                    247..=250 => {
                        at += 2;
                        ((b0 - 247) * 256 + cs.u8(at - 1)? + 108) as f64
                    }
                    251..=254 => {
                        at += 2;
                        (-(b0 - 251) * 256 - cs.u8(at - 1)? - 108) as f64
                    }
                    _ => {
                        at += 5;
                        cs.i32(at - 4)? as f64 / 65536.0
                    }
                };
                if self.stack.len() >= MAX_STACK {
                    return bad("a charstring of too many operands");
                }
                self.stack.push(v);
                continue;
            }
            at += 1;
            let mut op = b0;
            if b0 == 12 {
                op = 12 << 8 | cs.u8(at)?;
                at += 1;
            }
            self.ops += 1;
            self.spend()?;
            if self.ops > MAX_OPS {
                return bad("a charstring that runs too long");
            }
            match op {
                10 | 29 => {
                    // callsubr, callgsubr
                    let font = self.font;
                    let subrs = if op == 29 { &font.global_subrs } else { &font.fds[self.fd].subrs };
                    let n = self.pop1()? + subr_bias(subrs.len());
                    if n < 0 || n >= subrs.len() as i64 {
                        return bad("a call of a subroutine the font has not");
                    }
                    let (start, end) = subrs[n as usize];
                    self.run(self.t.slice(start, end)?, depth + 1)?;
                }
                15 => {
                    // vsindex
                    self.vsindex = self.pop1()?;
                }
                16 => self.blend()?,
                19 | 20 => {
                    // hintmask, cntrmask: their stems first, then their bytes
                    self.stems += self.stack.len() as i64 / 2;
                    self.stack.clear();
                    at += (self.stems + 7) / 8;
                }
                1 | 3 | 18 | 23 => {
                    // hstem, vstem, hstemhm, vstemhm
                    self.stems += self.stack.len() as i64 / 2;
                    self.stack.clear();
                }
                _ => {
                    let s = std::mem::take(&mut self.stack);
                    let drawn = self.draw(op, &s);
                    self.stack = s;
                    self.stack.clear();
                    drawn?;
                }
            }
        }
        Ok(())
    }

    /// The operand of a call or a vsindex, popped
    fn pop1(&mut self) -> R<i64> {
        let Some(v) = self.stack.pop() else { return bad("an operator of no operand") };
        if v < -((1 << 30) as f64) || v > (1 << 30) as f64 {
            return bad("an operand out of range");
        }
        Ok(go_int(v))
    }

    /// Its operands replaced with the values they blend: n default values,
    /// then the deltas of each, one for each region of the vsindex, then n
    fn blend(&mut self) -> R<()> {
        let n = self.pop1()?;
        let k = self.scalars()?.len() as i64;
        let len = self.stack.len() as i64;
        if n < 0 || n > len || n * (k + 1) > len {
            return bad("a blend of more values than its operands");
        }
        let (n, k) = (n as usize, k as usize);
        let base = self.stack.len() - n * (k + 1);
        let scalars = self.scalars_of[self.vsindex as usize].as_deref().unwrap_or_default();
        let (values, deltas) = self.stack[base..].split_at_mut(n);
        for (i, value) in values.iter_mut().enumerate() {
            let mut v = *value;
            for (j, scalar) in scalars.iter().enumerate() {
                v += deltas[i * k + j] * scalar;
            }
            *value = v;
        }
        self.stack.truncate(base + n);
        Ok(())
    }

    fn line(&mut self, dx: f64, dy: f64) -> R<()> {
        (self.x, self.y) = (self.x + dx, self.y + dy);
        self.point(b'L', self.x, self.y)
    }

    fn curve(&mut self, dx1: f64, dy1: f64, dx2: f64, dy2: f64, dx3: f64, dy3: f64) -> R<()> {
        let (x1, y1) = (self.x + dx1, self.y + dy1);
        let (x2, y2) = (x1 + dx2, y1 + dy2);
        (self.x, self.y) = (x2 + dx3, y2 + dy3);
        self.point(b'C', x1, y1)?;
        self.point(0, x2, y2)?;
        self.point(0, self.x, self.y)
    }

    /// Starts a contour at the point moved to
    fn move_to(&mut self, dx: f64, dy: f64) -> R<()> {
        (self.x, self.y) = (self.x + dx, self.y + dy);
        self.point(b'M', self.x, self.y)
    }

    /// A point of the outline, rounded, under its operator, or 0 for the
    /// second and third points of a curve
    fn point(&mut self, op: u8, x: f64, y: f64) -> R<()> {
        let g = &mut self.glyph;
        if (op == b'L' || op == b'C') && g.ops.is_empty() {
            // A path that does not start with a moveto starts at 0, 0
            g.ops.push(b'M');
            g.points.extend([0, 0]);
        }
        if op != 0 {
            g.ops.push(op);
        }
        if g.points.len() as i64 >= 2 * MAX_OPS {
            return bad("a glyph of too many points");
        }
        g.points.extend([go_round(x), go_round(y)]);
        self.spend()
    }

    /// Runs an operator of the path, with its operands
    fn draw(&mut self, op: i64, s: &[f64]) -> R<()> {
        let need = |ok: bool| if ok { Ok(()) } else { bad("a path operator of the wrong number of operands") };
        let n = s.len();
        match op {
            21 => {
                // rmoveto
                need(n == 2)?;
                self.move_to(s[0], s[1])?;
            }
            22 => {
                // hmoveto
                need(n == 1)?;
                self.move_to(s[0], 0.0)?;
            }
            4 => {
                // vmoveto
                need(n == 1)?;
                self.move_to(0.0, s[0])?;
            }
            5 => {
                // rlineto
                need(n >= 2 && n.is_multiple_of(2))?;
                for p in s.as_chunks::<2>().0 {
                    self.line(p[0], p[1])?;
                }
            }
            6 | 7 => {
                // hlineto, vlineto
                need(n >= 1)?;
                let mut horizontal = op == 6;
                for &d in s {
                    if horizontal {
                        self.line(d, 0.0)?
                    } else {
                        self.line(0.0, d)?
                    }
                    horizontal = !horizontal;
                }
            }
            8 => {
                // rrcurveto
                need(n >= 6 && n.is_multiple_of(6))?;
                for c in s.as_chunks::<6>().0 {
                    self.curve(c[0], c[1], c[2], c[3], c[4], c[5])?;
                }
            }
            24 => {
                // rcurveline
                need(n >= 8 && (n - 2).is_multiple_of(6))?;
                let mut i = 0;
                while i + 6 < n {
                    self.curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5])?;
                    i += 6;
                }
                self.line(s[i], s[i + 1])?;
            }
            25 => {
                // rlinecurve
                need(n >= 8 && (n - 6).is_multiple_of(2))?;
                let mut i = 0;
                while i + 6 < n {
                    self.line(s[i], s[i + 1])?;
                    i += 2;
                }
                self.curve(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5])?;
            }
            26 | 27 => {
                // vvcurveto, hhcurveto
                need(n >= 4 && n % 4 <= 1)?;
                let (mut i, mut first) = (0, 0.0);
                if n % 4 == 1 {
                    (first, i) = (s[0], 1);
                }
                while i < n {
                    if op == 26 {
                        self.curve(first, s[i], s[i + 1], s[i + 2], 0.0, s[i + 3])?;
                    } else {
                        self.curve(s[i], first, s[i + 1], s[i + 2], s[i + 3], 0.0)?;
                    }
                    first = 0.0;
                    i += 4;
                }
            }
            30 | 31 => {
                // vhcurveto, hvcurveto
                need(n >= 4 && n % 4 <= 1)?;
                let mut horizontal = op == 31;
                let mut i = 0;
                while i + 4 <= n {
                    let last = if i + 5 == n { s[i + 4] } else { 0.0 };
                    if horizontal {
                        self.curve(s[i], 0.0, s[i + 1], s[i + 2], last, s[i + 3])?;
                    } else {
                        self.curve(0.0, s[i], s[i + 1], s[i + 2], s[i + 3], last)?;
                    }
                    horizontal = !horizontal;
                    i += 4;
                }
            }
            0xC23 => {
                // flex
                need(n == 13)?;
                self.curve(s[0], s[1], s[2], s[3], s[4], s[5])?;
                self.curve(s[6], s[7], s[8], s[9], s[10], s[11])?;
            }
            0xC22 => {
                // hflex
                need(n == 7)?;
                let y = self.y;
                self.curve(s[0], 0.0, s[1], s[2], s[3], 0.0)?;
                let dy = y - self.y;
                self.curve(s[4], 0.0, s[5], dy, s[6], 0.0)?;
            }
            0xC24 => {
                // hflex1
                need(n == 9)?;
                let y = self.y;
                self.curve(s[0], s[1], s[2], s[3], s[4], 0.0)?;
                let dy = y - (self.y + s[7]);
                self.curve(s[5], 0.0, s[6], s[7], s[8], dy)?;
            }
            0xC25 => {
                // flex1
                need(n == 11)?;
                let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                self.curve(s[0], s[1], s[2], s[3], s[4], s[5])?;
                if dx.abs() > dy.abs() {
                    self.curve(s[6], s[7], s[8], s[9], s[10], -dy)?;
                } else {
                    self.curve(s[6], s[7], s[8], s[9], -dx, s[10])?;
                }
            }
            _ => return bad("a charstring of an operator CFF2 has not"),
        }
        Ok(())
    }
}

/// The bounds of the outline: those of its points and of the farthest reach
/// of its curves, not of their control points
fn bounds(g: &Cff2Glyph) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut add = |x0: f64, x1: f64, y0: f64, y1: f64| {
        b = [b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)];
    };
    let p = &g.points;
    let mut at = 0;
    for &op in &g.ops {
        if op == b'C' {
            let (px, py) = (p[at - 2] as f64, p[at - 1] as f64);
            let (x0, x1) = cubic_reach(px, p[at] as f64, p[at + 2] as f64, p[at + 4] as f64);
            let (y0, y1) = cubic_reach(py, p[at + 1] as f64, p[at + 3] as f64, p[at + 5] as f64);
            add(x0, x1, y0, y1);
            at += 6;
        } else {
            let (x, y) = (p[at] as f64, p[at + 1] as f64);
            add(x, x, y, y);
            at += 2;
        }
    }
    b
}

/// An integer operand of a charstring or a DICT appended, in the fewest
/// bytes, -32768 to 32767
fn append_int(b: &mut Vec<u8>, v: i64) {
    match v {
        -107..=107 => b.push((v + 139) as u8),
        108..=1131 => {
            let v = v - 108;
            b.extend([((v >> 8) + 247) as u8, v as u8]);
        }
        -1131..=-108 => {
            let v = -v - 108;
            b.extend([((v >> 8) + 251) as u8, v as u8]);
        }
        _ => {
            let v = v.clamp(-32768, 32767);
            b.extend([28, (v >> 8) as u8, v as u8]);
        }
    }
}

impl Cff2Glyph {
    /// The Type 2 charstring of the outline and the advance width appended:
    /// the width, then each contour's moveto and its lines and curves, at
    /// most 48 operands to an operator, and endchar
    fn append_char_string(&self, cs: &mut Vec<u8>, advance: i64) {
        append_int(cs, advance);
        let p = &self.points;
        let (mut x, mut y, mut at, mut args) = (0i64, 0i64, 0, 0);
        let mut pending = 0u8; // The operator of the operands written, not yet written itself
        for &op in &self.ops {
            let (count, operator) = match op {
                b'L' => (2, 5),
                b'C' => (6, 8),
                _ => (2, 21),
            };
            if pending != 0 && (operator != pending || operator == 21 || args + count > 48) {
                cs.push(pending);
                args = 0;
            }
            for _ in 0..count / 2 {
                append_int(cs, p[at].wrapping_sub(x));
                append_int(cs, p[at + 1].wrapping_sub(y));
                (x, y) = (p[at], p[at + 1]);
                at += 2;
            }
            pending = operator;
            args += count;
        }
        if pending != 0 {
            cs.push(pending);
        }
        cs.push(14);
    }
}

/// The size of the INDEX of the objects written one after another in the
/// buffer, each ending where ends has it, as append_index writes it
fn index_size_of(buffer: &[u8], ends: &[usize]) -> usize {
    if ends.is_empty() {
        return 2;
    }
    let size = 1 + buffer.len();
    3 + (ends.len() + 1) * off_size_of(size) + size - 1
}

/// The bytes of the offsets of an INDEX of the size, its data and 1
fn off_size_of(size: usize) -> usize {
    let mut off_size = 1;
    while size as u64 >= 1u64 << (8 * off_size) {
        off_size += 1;
    }
    off_size
}

/// The INDEX of the objects written one after another in the buffer, each
/// ending where ends has it, appended as append_index appends it
fn append_index_of(out: &mut Vec<u8>, buffer: &[u8], ends: &[usize]) {
    out.extend([(ends.len() >> 8) as u8, ends.len() as u8]);
    if ends.is_empty() {
        return;
    }
    let off_size = off_size_of(1 + buffer.len());
    out.push(off_size as u8);
    for offset in std::iter::once(0).chain(ends.iter().copied()) {
        for j in (0..off_size).rev() {
            out.push(((offset + 1) >> (8 * j)) as u8);
        }
    }
    out.extend_from_slice(buffer);
}

/// The CFF table of the instance, a CIDFont of the name, of the charstrings
/// written one after another in the buffer, each ending where ends has it,
/// and of the bounds of all its glyphs
fn write_cff(name: &str, buffer: &[u8], ends: &[usize], bbox: [i64; 4], font_matrix: Option<&[f64]>) -> Vec<u8> {
    let num_glyphs = ends.len();
    // The strings of the ROS, Adobe and Identity, are the first two SIDs
    // past the standard strings
    let strings: [&[u8]; 2] = [b"Adobe", b"Identity"];
    let private = [139u8, 20, 139, 21]; // defaultWidthX 0, nominalWidthX 0
    let fd_dict = |private_offset: i64| {
        let mut d = IDENTITY_MATRIX.to_vec();
        append_int(&mut d, private.len() as i64);
        append_offset(&mut d, private_offset);
        d.push(18);
        d
    };
    let top_dict = |charset: i64, fd_select: i64, char_strings_at: i64, fd_array: i64| {
        let mut d = Vec::new();
        for v in [391, 392, 0] {
            append_int(&mut d, v);
        }
        d.extend([12, 30]); // ROS
        // FontBBox between the ROS and the FontMatrix, as fonts have it: a
        // reader, veraPDF 1.30, took the operands of the ROS for those of a
        // FontMatrix right after it
        for v in bbox {
            append_int(&mut d, v);
        }
        d.push(5); // FontBBox
        match font_matrix {
            Some(matrix) => {
                for &v in matrix {
                    append_real(&mut d, v);
                }
                d.extend([12, 7]);
            }
            None => d.extend_from_slice(&THOUSANDTH_MATRIX),
        }
        // CIDCount, in the five-byte form past 32767: a font may have 65,535
        // glyphs, as Noto Sans CJK has
        if num_glyphs > 32767 {
            append_offset(&mut d, num_glyphs as i64);
        } else {
            append_int(&mut d, num_glyphs as i64);
        }
        d.extend([12, 34]);
        append_offset(&mut d, charset);
        d.push(15);
        append_offset(&mut d, fd_select);
        d.extend([12, 37]);
        append_offset(&mut d, char_strings_at);
        d.push(17);
        append_offset(&mut d, fd_array);
        d.extend([12, 36]);
        d
    };
    // The charset: the CIDs 1 to numGlyphs-1, of the glyphs 1 and on
    let mut charset = vec![2u8];
    if num_glyphs > 1 {
        charset.extend([0, 1, ((num_glyphs - 2) >> 8) as u8, (num_glyphs - 2) as u8]);
    }
    let fd_select = [3, 0, 1, 0, 0, 0, (num_glyphs >> 8) as u8, num_glyphs as u8];
    let header = [1u8, 0, 4, 4];
    let mut names = Vec::new();
    append_index(&mut names, &[name.as_bytes()]);
    let mut string_index = Vec::new();
    append_index(&mut string_index, &strings);
    let mut global_subrs = Vec::new();
    append_index(&mut global_subrs, &[]);
    let top_size = index_length(&[top_dict(0, 0, 0, 0).as_slice()]);
    let charset_at = header.len() + names.len() + top_size + string_index.len() + global_subrs.len();
    let fd_select_at = charset_at + charset.len();
    let char_strings_at = fd_select_at + fd_select.len();
    let fd_array_at = char_strings_at + index_size_of(buffer, ends);
    let private_at = fd_array_at + index_length(&[fd_dict(0).as_slice()]);
    let mut cff = Vec::with_capacity(private_at + private.len());
    cff.extend_from_slice(&header);
    cff.extend_from_slice(&names);
    let top = top_dict(charset_at as i64, fd_select_at as i64, char_strings_at as i64, fd_array_at as i64);
    append_index(&mut cff, &[top.as_slice()]);
    cff.extend_from_slice(&string_index);
    cff.extend_from_slice(&global_subrs);
    cff.extend_from_slice(&charset);
    cff.extend_from_slice(&fd_select);
    append_index_of(&mut cff, buffer, ends);
    append_index(&mut cff, &[fd_dict(private_at as i64).as_slice()]);
    cff.extend_from_slice(&private);
    cff
}

/// A real operand of a DICT appended, its nibbles after the byte 30, of the
/// number written with up to 8 significant digits
fn append_real(b: &mut Vec<u8>, v: f64) {
    let text = format_g8(v);
    let text = text.as_bytes();
    let mut nibbles = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            c @ b'0'..=b'9' => nibbles.push(c - b'0'),
            b'.' => nibbles.push(0xa),
            b'-' => nibbles.push(0xe),
            b'e' if i + 1 < text.len() && text[i + 1] == b'-' => {
                nibbles.push(0xc);
                i += 1;
            }
            b'e' => {
                nibbles.push(0xb);
                if i + 1 < text.len() && text[i + 1] == b'+' {
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    nibbles.push(0xf);
    if nibbles.len() % 2 == 1 {
        nibbles.push(0xf);
    }
    b.push(30);
    b.extend(nibbles.as_chunks::<2>().0.iter().map(|p| p[0] << 4 | p[1]));
}

/// The number as Go's strconv.FormatFloat(v, 'g', 8, 64) writes it: 8
/// significant digits, rounded half to even from the exact value, without
/// trailing zeros; with an exponent of two digits at least, as 1e-05, for an
/// exponent under -4 or of 8 and over
fn format_g8(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "+Inf" } else { "-Inf" }.into();
    }
    let sign = if v.is_sign_negative() { "-" } else { "" };
    if v == 0.0 {
        return format!("{sign}0");
    }
    // Rust's exact formatting rounds half to even, as Go's does
    let e = format!("{:.7e}", v.abs());
    let (mantissa, exponent) = e.split_once('e').unwrap_or((&e, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let exp: i64 = exponent.parse().unwrap_or(0);
    let nd = digits.len() as i64;
    let dp = exp + 1; // Where the decimal point is, after the digit dp
    if !(-4..8).contains(&exp) {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let exp_sign = if exp < 0 { '-' } else { '+' };
        return format!("{sign}{first}{point}{rest}e{exp_sign}{:02}", exp.abs());
    }
    if dp <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(-dp as usize))
    } else if dp >= nd {
        format!("{sign}{digits}{}", "0".repeat((dp - nd) as usize))
    } else {
        format!("{sign}{}.{}", &digits[..dp as usize], &digits[dp as usize..])
    }
}

/// The outer and inner index of the item of the glyph in the delta-set
/// index map at the offset; the last one for a glyph past them
fn delta_set_index(t: Sfnt, at: i64, gid: i64) -> R<(i64, i64)> {
    let format = t.u8(at)?;
    let entry_format = t.u8(at + 1)?;
    let (count, data) = match format {
        0 => (t.u16(at + 2)?, at + 4),
        1 => (t.u32(at + 2)?, at + 6),
        _ => return bad("a delta-set index map of an unknown format"),
    };
    if count == 0 {
        return Ok((0, gid));
    }
    let size = (entry_format >> 4 & 3) + 1;
    let inner_bits = (entry_format & 15) + 1;
    let mut entry = 0;
    let record = data + size * gid.min(count - 1);
    for k in 0..size {
        entry = entry << 8 | t.u8(record + k)?;
    }
    Ok((entry >> inner_bits, entry & ((1 << inner_bits) - 1)))
}

impl<'a> Instancer<'a> {
    /// Each advance width with its delta at the coordinates, of the HVAR
    /// table, by its delta-set index map or by the glyph's own index
    fn apply_hvar(&mut self) -> R<()> {
        let Some(hvar) = self.table(b"HVAR") else { return Ok(()) };
        if hvar.u16(0)? != 1 {
            return bad("an HVAR table of an unknown version");
        }
        let mut store = ItemVarStore::new(hvar, hvar.u32(4)?, &self.coords)?;
        let map_at = hvar.u32(8)?;
        for gid in 0..self.p.advance.len() {
            let (outer, inner) = if map_at != 0 { delta_set_index(hvar, map_at, gid as i64)? } else { (0, gid as i64) };
            self.p.advance[gid] = ot_round(self.p.advance[gid] as f64 + store.delta(outer, inner)?).max(0);
        }
        Ok(())
    }

    /// The font of the instance of a font of CFF2 outlines: its CFF table,
    /// and its metrics of its outlines and of the HVAR table
    pub(super) fn cff2_instance(mut self, font: &Cff2Font) -> R<Vec<u8>> {
        let t = self.shape.needed(self.file, b"CFF2")?;
        self.apply_hvar()?;
        let store = if font.vstore >= 0 { Some(ItemVarStore::new(t, font.vstore + 2, &self.coords)?) } else { None };
        // 16 units of work for each byte of the table and for each of 65,536
        // more, in an i64: a usize of 32 bits would not hold it
        let work = WORK_PER_BYTE * t.len() + (WORK_PER_BYTE << 16);
        let mut runner = Runner::new(font, t, store, work);
        let num_glyphs = font.char_strings.len();
        self.outlined = vec![false; num_glyphs];
        self.bounds = vec![[0; 4]; num_glyphs];
        // The charstrings written one after another in one buffer, each
        // ending where ends has it
        let mut buffer = Vec::with_capacity(t.0.len());
        let mut ends = Vec::with_capacity(num_glyphs);
        let mut bbox: Option<[i64; 4]> = None;
        for gid in 0..num_glyphs {
            runner.outline(gid)?;
            let glyph = &runner.glyph;
            self.p.lsb[gid] = 0;
            if !glyph.ops.is_empty() {
                let b = bounds(glyph);
                let g = [go_int(b[0].floor()), go_int(b[1].floor()), go_int(b[2].ceil()), go_int(b[3].ceil())];
                self.outlined[gid] = true;
                self.bounds[gid] = g;
                self.p.lsb[gid] = g[0];
                bbox = Some(match bbox {
                    None => g,
                    Some(b) => [b[0].min(g[0]), b[1].min(g[1]), b[2].max(g[2]), b[3].max(g[3])],
                });
            }
            glyph.append_char_string(&mut buffer, self.p.advance[gid]);
            ends.push(buffer.len());
        }
        let mut tables: BTreeMap<[u8; 4], Cow<[u8]>> = BTreeMap::new();
        for (tag, &(start, end)) in &self.shape.tables {
            if !super::DROP_FROM_INSTANCE.contains(&tag) && tag != b"CFF2" && tag != b"BASE" {
                tables.insert(*tag, Cow::Borrowed(&self.file[start..end]));
            }
        }
        let mut ps_name = "Instance".to_string();
        if let Some(name) = self.table(b"name") {
            ps_name = self.post_script_name(name)?;
            tables.insert(*b"name", self.write_name(name)?.into());
        }
        let cff = write_cff(&ps_name, &buffer, &ends, bbox.unwrap_or_default(), font.font_matrix.as_deref());
        tables.insert(*b"CFF ", cff.into());
        tables.insert(*b"hmtx", self.write_hmtx().into());
        let mut head = self.write_head()?;
        super::set_u16(&mut head, 50, 0); // indexToLocFormat, of no loca table
        tables.insert(*b"head", head.into());
        tables.insert(*b"hhea", self.write_hhea()?.into());
        self.patch_metrics(&mut tables)?;
        if let Some(gpos) = self.table(b"GPOS") {
            tables.insert(*b"GPOS", self.patch_gpos(gpos)?);
        }
        if let Some(cmap) = self.rvrn_cmap() {
            tables.insert(*b"cmap", cmap.into());
        }
        Ok(super::write_sfnt(&tables))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The work a runner of the tests has, as Go's tests give it
    const WORK: i64 = 1 << 20;

    /// The font of one glyph of the charstring, of no subroutines and no
    /// blends
    fn font_of(cs: &[u8]) -> Cff2Font {
        Cff2Font {
            char_strings: vec![(0, cs.len() as i64)],
            global_subrs: Vec::new(),
            fds: vec![Cff2Fd::default()],
            fd_of: vec![0],
            vstore: -1,
            font_matrix: None,
        }
    }

    /// The outline of the glyph 0 of the font, its charstring run with the
    /// work given
    fn outline_with(font: &Cff2Font, t: &[u8], work: i64) -> R<Cff2Glyph> {
        let mut r = Runner::new(font, Sfnt(t), None, work);
        r.outline(0)?;
        Ok(std::mem::take(&mut r.glyph))
    }

    /// The outline of a charstring run as the glyph of a CFF2 table of no
    /// subroutines, with no blends
    fn outline_of(cs: &[u8]) -> R<Cff2Glyph> {
        outline_with(&font_of(cs), cs, WORK)
    }

    /// The charstring of the glyph written, alone
    fn char_string(g: &Cff2Glyph, advance: i64) -> Vec<u8> {
        let mut cs = Vec::new();
        g.append_char_string(&mut cs, advance);
        cs
    }

    /// The operands of a charstring
    fn ints(values: &[i64]) -> Vec<u8> {
        let mut b = Vec::new();
        for &v in values {
            append_int(&mut b, v);
        }
        b
    }

    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    /// Each operator of the path, its points as the Type 2 charstring format
    /// (Technical Note #5177) describes them
    #[test]
    fn the_operators_of_the_path() {
        let moved = ints(&[0, 0]);
        let m: &[u8] = &moved;
        let cases: Vec<(&str, Vec<u8>, &str, Vec<i64>)> = vec![
            (
                "rmoveto rlineto",
                cat(&[&ints(&[10, 20]), &[21], &ints(&[5, 0, 0, 5]), &[5]]),
                "MLL",
                vec![10, 20, 15, 20, 15, 25],
            ),
            (
                "hmoveto hlineto",
                cat(&[&ints(&[10]), &[22], &ints(&[5, 6, 7]), &[6]]),
                "MLLL",
                vec![10, 0, 15, 0, 15, 6, 22, 6],
            ),
            ("vmoveto vlineto", cat(&[&ints(&[10]), &[4], &ints(&[5, 6]), &[7]]), "MLL", vec![0, 10, 0, 15, 6, 15]),
            ("rrcurveto", cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6]), &[8]]), "MC", vec![0, 0, 1, 2, 4, 6, 9, 12]),
            (
                "hhcurveto of dy1",
                cat(&[m, &[21], &ints(&[7, 1, 2, 3, 4]), &[27]]),
                "MC",
                vec![0, 0, 1, 7, 3, 10, 7, 10],
            ),
            ("vvcurveto of dx1", cat(&[m, &[21], &ints(&[7, 1, 2, 3, 4]), &[26]]), "MC", vec![0, 0, 7, 1, 9, 4, 9, 8]),
            (
                "hvcurveto, the last of dyf",
                cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6, 7, 8, 9]), &[31]]),
                "MCC",
                vec![0, 0, 1, 0, 3, 3, 3, 7, 3, 12, 9, 19, 17, 28],
            ),
            ("vhcurveto", cat(&[m, &[21], &ints(&[1, 2, 3, 4]), &[30]]), "MC", vec![0, 0, 0, 1, 2, 4, 6, 4]),
            (
                "rcurveline",
                cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6, 7, 8]), &[24]]),
                "MCL",
                vec![0, 0, 1, 2, 4, 6, 9, 12, 16, 20],
            ),
            (
                "rlinecurve",
                cat(&[m, &[21], &ints(&[7, 8, 1, 2, 3, 4, 5, 6]), &[25]]),
                "MLC",
                vec![0, 0, 7, 8, 8, 10, 11, 14, 16, 20],
            ),
            (
                "flex",
                cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 50]), &[12, 35]]),
                "MCC",
                vec![0, 0, 1, 2, 4, 6, 9, 12, 16, 20, 25, 30, 36, 42],
            ),
            (
                "hflex",
                cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6, 7]), &[12, 34]]),
                "MCC",
                vec![0, 0, 1, 0, 3, 3, 7, 3, 12, 3, 18, 0, 25, 0],
            ),
            (
                "hflex1",
                cat(&[m, &[21], &ints(&[1, 2, 3, 4, 5, 6, 7, 8, 9]), &[12, 36]]),
                "MCC",
                vec![0, 0, 1, 2, 4, 6, 9, 6, 15, 6, 22, 14, 31, 0],
            ),
            (
                "flex1, dx the larger",
                cat(&[m, &[21], &ints(&[10, 1, 10, 1, 10, 1, 10, -1, 10, -1, 10]), &[12, 37]]),
                "MCC",
                vec![0, 0, 10, 1, 20, 2, 30, 3, 40, 2, 50, 1, 60, 0],
            ),
            (
                "flex1, dy the larger",
                cat(&[m, &[21], &ints(&[1, 10, 1, 10, 1, 10, -1, 10, -1, 10, 10]), &[12, 37]]),
                "MCC",
                vec![0, 0, 1, 10, 2, 20, 3, 30, 2, 40, 1, 50, 0, 60],
            ),
            ("a line with no moveto starts at 0, 0", cat(&[&ints(&[5, 5]), &[5]]), "ML", vec![0, 0, 5, 5]),
            (
                "stems and a hintmask of their bytes",
                cat(&[&ints(&[1, 2, 3, 4]), &[1], &ints(&[5, 6]), &[19, 0xff], &ints(&[10, 20]), &[21]]),
                "M",
                vec![10, 20],
            ),
            ("a fixed number, 16.16", cat(&[&[255, 0, 2, 0x80, 0], &ints(&[0]), &[21]]), "M", vec![3, 0]),
        ];
        for (name, cs, ops, points) in cases {
            let g = outline_of(&cs).unwrap();
            assert_eq!((g.ops.as_slice(), &g.points), (ops.as_bytes(), &points), "{name}");
        }
    }

    /// The charstring written again: the width, each moveto, and its lines
    /// and curves under one operator, at most 48 operands to it
    #[test]
    fn the_charstring_written() {
        let g =
            Cff2Glyph { ops: b"MLLCM".to_vec(), points: vec![10, 20, 15, 20, 15, 25, 16, 26, 17, 27, 18, 28, 0, 0] };
        let want = cat(&[
            &ints(&[500, 10, 20]),
            &[21],
            &ints(&[5, 0, 0, 5]),
            &[5],
            &ints(&[1, 1, 1, 1, 1, 1]),
            &[8],
            &ints(&[-18, -28]),
            &[21, 14],
        ]);
        assert_eq!(char_string(&g, 500), want);
        let mut long = Cff2Glyph { ops: b"M".to_vec(), points: vec![0, 0] };
        for i in 0..30 {
            long.ops.push(b'L');
            long.points.extend([i + 1, 0]);
        }
        let rlinetos = char_string(&long, 0).iter().filter(|&&b| b == 5).count();
        assert_eq!(rlinetos, 2, "30 lines in 24 and 6");
    }

    #[test]
    fn a_blend() {
        let font = Cff2Font {
            char_strings: Vec::new(),
            global_subrs: Vec::new(),
            fds: Vec::new(),
            fd_of: Vec::new(),
            vstore: -1,
            font_matrix: None,
        };
        let mut r = Runner::new(&font, Sfnt(&[]), None, WORK);
        r.scalars_of = vec![Some(vec![0.5, 0.25])];
        // Two values, 100 and 200, the deltas of 100 (10, 40) and of 200
        // (-20, 8)
        r.stack = vec![7.0, 100.0, 200.0, 10.0, 40.0, -20.0, 8.0, 2.0];
        r.blend().unwrap();
        assert_eq!(r.stack, [7.0, 115.0, 192.0]);
    }

    #[test]
    fn subroutines_and_their_limits() {
        // A global subroutine 0, number -107 with the bias of 107, that moves
        let subr = cat(&[&ints(&[10, 20]), &[21]]);
        let cs = cat(&[&ints(&[-107]), &[29]]);
        let data = cat(&[&cs, &subr]);
        let font = Cff2Font {
            char_strings: vec![(0, cs.len() as i64)],
            global_subrs: vec![(cs.len() as i64, data.len() as i64)],
            fds: vec![Cff2Fd::default()],
            fd_of: vec![0],
            vstore: -1,
            font_matrix: None,
        };
        let g = outline_with(&font, &data, WORK).unwrap();
        assert_eq!((g.ops.as_slice(), g.points.as_slice()), (&b"M"[..], &[10, 20][..]));
        // A subroutine that calls itself
        let font = Cff2Font { global_subrs: vec![(0, cs.len() as i64)], ..font };
        let err = outline_with(&font, &cs, WORK).err().unwrap();
        assert!(err.contains("too deep"), "{err}");
        for (count, bias) in [(0, 107), (1239, 107), (1240, 1131), (33899, 1131), (33900, 32768)] {
            assert_eq!(subr_bias(count), bias, "{count} subroutines");
        }
    }

    /// The work of a whole font is limited, not only that of each glyph: a
    /// glyph of a moveto and 30 lines, 31 operators and 31 points, needs 62
    /// units
    #[test]
    fn the_work_of_the_font() {
        let mut cs = cat(&[&ints(&[0, 0]), &[21]]);
        for _ in 0..30 {
            cs.extend(ints(&[1, 1]));
            cs.push(5);
        }
        let font = font_of(&cs);
        let g = outline_with(&font, &cs, 63).unwrap();
        assert_eq!(g.ops.len(), 31, "63 units of work");
        let err = outline_with(&font, &cs, 50).err().unwrap();
        assert!(err.contains("more work than its size"), "50 units of work: {err}");
    }

    /// The INDEX of the charstrings in one buffer is that of append_index,
    /// and of the size it has
    #[test]
    fn the_index_of_one_buffer() {
        for sizes in [vec![], vec![0], vec![3, 0, 5], vec![200, 60], vec![70000, 1], vec![1 << 24]] {
            let objects: Vec<Vec<u8>> = sizes.iter().map(|&n| (0..n).map(|i| i as u8).collect()).collect();
            let slices: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
            let (buffer, ends) = (
                objects.concat(),
                objects.iter().scan(0, |e, o| {
                    *e += o.len();
                    Some(*e)
                }),
            );
            let ends: Vec<usize> = ends.collect();
            let (mut want, mut got) = (Vec::new(), Vec::new());
            append_index(&mut want, &slices);
            append_index_of(&mut got, &buffer, &ends);
            assert!(got == want, "{sizes:?}");
            assert_eq!(index_size_of(&buffer, &ends), want.len(), "{sizes:?}");
        }
    }

    #[test]
    fn the_bounds_of_the_curves() {
        // A curve from 0,0 to 100,0 whose control points are at 0,100 and
        // 100,100 reaches 75 at its middle, not 100
        let g = Cff2Glyph { ops: b"MC".to_vec(), points: vec![0, 0, 0, 100, 100, 100, 100, 0] };
        assert_eq!(bounds(&g), [0.0, 0.0, 100.0, 75.0]);
    }

    #[test]
    fn real_numbers() {
        for v in [0.001, -0.5, 1.0, 0.0, 1e-5, 123456.75, -2.25e10] {
            let mut d = Vec::new();
            append_real(&mut d, v);
            let (got, next) = read_real(Sfnt(&d), 1).unwrap();
            assert_eq!((got, next), (v, d.len() as i64), "{v}");
        }
        for (v, text) in [(0.001, "0.001"), (1e-5, "1e-05"), (-2.25e10, "-2.25e+10"), (1234567.5, "1234567.5")] {
            assert_eq!(format_g8(v), text);
        }
        assert_eq!(format_g8(12345678.5), "12345678");
        assert_eq!(format_g8(-0.0), "-0");
    }

    #[test]
    fn floats_made_integers_as_go_makes_them() {
        assert_eq!(go_int(f64::NAN), i64::MIN);
        assert_eq!(go_int(1e300), i64::MIN);
        assert_eq!(go_int(-2.5), -2);
        assert_eq!(go_round(-2.5), -2);
        assert_eq!(go_pow10(-3), 0.001);
        assert_eq!(go_pow10(2), 100.0);
    }
}
