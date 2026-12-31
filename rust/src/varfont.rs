//! Instances of variable fonts: a static font made from a variable font at
//! the axis values given by their tags, such as [("wght", 350.0)] for a
//! weight between Light and Regular: a static .ttf from a variable TrueType
//! font, a .ttf with an fvar and a gvar table, and a static .otf from a
//! variable font of CFF2 outlines, a variable .otf, such as Source Serif 4
//! (varcff2.rs). The port of Go's varfont.go, varcff2.go and
//! variablefont.go: the same bytes, for the same font and values.
//!
//! An axis not given keeps its default value, and a value outside an axis's
//! range is taken as the nearest end of it, as in CSS. The outlines, the
//! advance widths, the GPOS kerning and mark positions and the metrics of
//! the MVAR table are those of the instance; the PostScript name names it,
//! as IBMPlexSansRoman_350wght, so that two instances of one font are two
//! fonts in the PDF. Hinting is left out, as viewers draw a PDF's text at
//! any size. An avar table of version 2 is refused.
//!
//! Each offset read is checked: a font cut short or made up is refused with
//! the words "Invalid variable font", never a panic. Offsets are reckoned in
//! i64, so that none overflows in the 32 bits of WebAssembly.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

#[path = "varcff2.rs"]
mod varcff2;
#[path = "varrvrn.rs"]
mod varrvrn;

type R<T> = Result<T, String>;

fn bad<T>(what: &str) -> R<T> {
    Err(format!("Invalid variable font: {what}."))
}

/// A table of a font, or the whole font, read with every offset checked
#[derive(Clone, Copy)]
struct Sfnt<'a>(&'a [u8]);

impl<'a> Sfnt<'a> {
    fn len(self) -> i64 {
        self.0.len() as i64
    }

    fn u8(self, at: i64) -> R<i64> {
        if at < 0 || at >= self.len() {
            return bad("an offset outside its table");
        }
        Ok(self.0[at as usize] as i64)
    }

    fn i8(self, at: i64) -> R<i64> {
        Ok(self.u8(at)? as u8 as i8 as i64)
    }

    fn u16(self, at: i64) -> R<i64> {
        if at < 0 || at > self.len() - 2 {
            return bad("an offset outside its table");
        }
        let at = at as usize;
        Ok((self.0[at] as i64) << 8 | self.0[at + 1] as i64)
    }

    fn i16(self, at: i64) -> R<i64> {
        Ok(self.u16(at)? as u16 as i16 as i64)
    }

    /// The unsigned 32-bit number at the offset; one over 2^31, more than
    /// any font has bytes, is an invalid font, as in Go
    fn u32(self, at: i64) -> R<i64> {
        let v = self.u16(at)? << 16 | self.u16(at + 2)?;
        if v > i32::MAX as i64 {
            return bad("an offset or a count too large");
        }
        Ok(v)
    }

    fn i32(self, at: i64) -> R<i64> {
        Ok((self.u16(at)? << 16 | self.u16(at + 2)?) as u32 as i32 as i64)
    }

    fn f2dot14(self, at: i64) -> R<f64> {
        Ok(self.i16(at)? as f64 / 16384.0)
    }

    fn fixed(self, at: i64) -> R<f64> {
        Ok(self.i32(at)? as f64 / 65536.0)
    }

    fn slice(self, start: i64, end: i64) -> R<Sfnt<'a>> {
        if start < 0 || end < start || end > self.len() {
            return bad("a table or a record outside the font");
        }
        Ok(Sfnt(&self.0[start as usize..end as usize]))
    }
}

fn ot_round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

#[derive(Clone)]
struct Axis {
    tag: [u8; 4],
    min: f64,
    default: f64,
    max: f64,
    /// The user's value, in the axis's range
    value: f64,
    /// In -1..1, after avar
    normalized: f64,
}

impl Axis {
    /// The tag without the spaces that pad it to four letters
    fn name(&self) -> String {
        String::from_utf8_lossy(&self.tag).trim_end_matches(' ').to_string()
    }
}

const ARGS_ARE_WORDS: u16 = 0x0001;
const ARGS_ARE_XY_VALUES: u16 = 0x0002;
const WE_HAVE_A_SCALE: u16 = 0x0008;
const MORE_COMPONENTS: u16 = 0x0020;
const WE_HAVE_AN_X_AND_Y_SCALE: u16 = 0x0040;
const WE_HAVE_A_TWO_BY_TWO: u16 = 0x0080;
const WE_HAVE_INSTRUCTIONS: u16 = 0x0100;
const OVERLAP_COMPOUND: u16 = 0x0400;
const SCALED_COMPONENT_OFFSET: u16 = 0x0800;

/// A glyph of the font: its points, contours and components are ranges of
/// the font's arrays of them
#[derive(Clone, Copy, Default)]
struct Glyph {
    /// -1 for a composite glyph, 0 for a glyph of no outline
    contours: i32,
    ends: (u32, u32),
    points: (u32, u32),
    components: (u32, u32),
    x_min: i32,
}

fn range(r: (u32, u32)) -> std::ops::Range<usize> {
    r.0 as usize..(r.0 + r.1) as usize
}

#[derive(Clone, Copy)]
struct Component {
    flags: u16,
    gid: u16,
    /// The offset, or the numbers of the points matched
    arg1: i32,
    arg2: i32,
    /// The scale or the 2x2 matrix, as read
    transform: [u8; 8],
    transform_len: u8,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

/// What the instances of a font share: its tables, and the contours of its
/// glyphs and their flags, which no instance changes; or the CFF2 table of a
/// variable .otf, read
struct Shape {
    tables: HashMap<[u8; 4], (usize, usize)>,
    glyphs: Vec<Glyph>,
    end_pts: Vec<u16>,
    on_curve: Vec<bool>,
    cff2: Option<varcff2::Cff2Font>,
}

/// What each instance moves: a copy of the font's points, components and
/// metrics
#[derive(Clone, Default)]
struct Points {
    x: Vec<i32>,
    y: Vec<i32>,
    components: Vec<Component>,
    advance: Vec<i64>,
    lsb: Vec<i64>,
}

impl Shape {
    fn table<'a>(&self, file: &'a [u8], tag: &[u8; 4]) -> Option<Sfnt<'a>> {
        self.tables.get(tag).map(|&(start, end)| Sfnt(&file[start..end]))
    }

    fn needed<'a>(&self, file: &'a [u8], tag: &[u8; 4]) -> R<Sfnt<'a>> {
        match self.table(file, tag) {
            Some(t) => Ok(t),
            None => bad(&format!("no {} table", String::from_utf8_lossy(tag))),
        }
    }
}

/// The font read: its tables, axes checked, and glyphs
fn parse_variable_font(file: &[u8]) -> R<(Shape, Points)> {
    let tables = read_tables(file)?;
    let mut shape = Shape { tables, glyphs: Vec::new(), end_pts: Vec::new(), on_curve: Vec::new(), cff2: None };
    if shape.tables.contains_key(b"CFF2") {
        if !shape.tables.contains_key(b"fvar") {
            return Err("The font is not a variable font: it has no fvar table.".into());
        }
        for tag in [b"head", b"hhea", b"hmtx", b"maxp"] {
            shape.needed(file, tag)?;
        }
        read_axes(file, &shape, &[])?; // Checks the axes
        let (points, cff2) = varcff2::read_cff2_metrics(file, &shape)?;
        shape.cff2 = Some(cff2);
        return Ok((shape, points));
    }
    if !shape.tables.contains_key(b"fvar") || !shape.tables.contains_key(b"gvar") {
        return Err("The font is not a variable font: it has no fvar table, or neither a gvar nor a CFF2 table.".into());
    }
    for tag in [b"head", b"hhea", b"hmtx", b"maxp", b"loca", b"glyf"] {
        shape.needed(file, tag)?;
    }
    read_axes(file, &shape, &[])?; // Checks the axes
    let points = read_glyphs(file, &mut shape)?;
    Ok((shape, points))
}

fn read_tables(file: &[u8]) -> R<HashMap<[u8; 4], (usize, usize)>> {
    let f = Sfnt(file);
    let version = f.u32(0).unwrap_or(0);
    if version != 0x00010000 && version != 0x74727565 && version != 0x4F54544F {
        return Err("Not a TrueType or OpenType font.".into());
    }
    let count = f.u16(4)?;
    let mut tables = HashMap::new();
    for i in 0..count {
        let record = 12 + 16 * i;
        let tag: [u8; 4] = f.slice(record, record + 4)?.0.try_into().unwrap();
        let offset = f.u32(record + 8)?;
        let length = f.u32(record + 12)?;
        if length > f.len() - offset {
            return bad(&format!("the {} table outside the font", String::from_utf8_lossy(&tag)));
        }
        f.slice(offset, offset + length)?;
        tables.insert(tag, (offset as usize, (offset + length) as usize));
    }
    Ok(tables)
}

/// The axes of the fvar table, at the values given: each in its range, an
/// axis not given at its default, and normalized (before avar)
fn read_axes(file: &[u8], shape: &Shape, values: &[(&str, f32)]) -> R<Vec<Axis>> {
    let fvar = shape.needed(file, b"fvar")?;
    let axes_offset = fvar.u16(4)?;
    let count = fvar.u16(8)?;
    let size = fvar.u16(10)?;
    if size < 20 || count == 0 {
        return bad("an fvar table with no axes");
    }
    let mut axes = Vec::with_capacity(count as usize);
    for i in 0..count {
        let record = axes_offset + i * size;
        let tag: [u8; 4] = fvar.slice(record, record + 4)?.0.try_into().unwrap();
        let (min, default, max) = (fvar.fixed(record + 4)?, fvar.fixed(record + 8)?, fvar.fixed(record + 12)?);
        let mut axis = Axis { tag, min, default, max, value: default, normalized: 0.0 };
        if min > default || default > max {
            return bad(&format!("the axis {} has its default outside its range", String::from_utf8_lossy(&tag)));
        }
        let name = axis.name();
        if let Some(&(_, v)) = values.iter().rev().find(|(t, _)| *t == name) {
            if v.is_nan() {
                return Err(format!("The value of the axis {} is not a number.", String::from_utf8_lossy(&tag)));
            }
            axis.value = (v as f64).max(min).min(max);
        }
        if axis.value < default {
            axis.normalized = (axis.value - default) / (default - min);
        } else if axis.value > default {
            axis.normalized = (axis.value - default) / (max - default);
        }
        axes.push(axis);
    }
    let names: Vec<String> = axes.iter().map(Axis::name).collect();
    let mut unknown: Vec<&str> = values.iter().map(|(t, _)| *t).filter(|t| !names.iter().any(|n| n == t)).collect();
    if !unknown.is_empty() {
        unknown.sort();
        unknown.dedup();
        return Err(format!("The font has no axis {}: its axes are {}.", unknown.join(", "), names.join(", ")));
    }
    Ok(axes)
}

/// The normalized values mapped by the avar table, then rounded to 2.14,
/// as the deltas are reckoned with them
fn apply_avar(file: &[u8], shape: &Shape, axes: &mut [Axis]) -> R<()> {
    if let Some(avar) = shape.table(file, b"avar") {
        if avar.u16(0)? != 1 {
            return Err(format!("The font's avar table is of version {}: PDFjet reads version 1.", avar.u16(0)?));
        }
        if avar.u16(6)? != axes.len() as i64 {
            return bad("an avar table not of the axes of the fvar table");
        }
        let mut at = 8;
        for axis in axes.iter_mut() {
            let count = avar.u16(at)?;
            let v = axis.normalized;
            let mut mapped = v;
            for j in 0..count {
                let from = avar.f2dot14(at + 2 + 4 * j)?;
                let to = avar.f2dot14(at + 4 + 4 * j)?;
                if v == from {
                    mapped = to;
                    break;
                }
                if v < from {
                    if j > 0 {
                        let from_before = avar.f2dot14(at + 4 * j - 2)?;
                        let to_before = avar.f2dot14(at + 4 * j)?;
                        if from > from_before {
                            mapped = to_before + (v - from_before) * (to - to_before) / (from - from_before);
                        }
                    }
                    break;
                }
            }
            axis.normalized = mapped;
            at += 2 + 4 * count;
        }
    }
    for axis in axes.iter_mut() {
        axis.normalized = ot_round(axis.normalized * 16384.0) as f64 / 16384.0;
    }
    Ok(())
}

fn read_glyphs(file: &[u8], shape: &mut Shape) -> R<Points> {
    let head = shape.needed(file, b"head")?;
    let maxp = shape.needed(file, b"maxp")?;
    let hhea = shape.needed(file, b"hhea")?;
    let hmtx = shape.needed(file, b"hmtx")?;
    let loca = shape.needed(file, b"loca")?;
    let glyf = shape.needed(file, b"glyf")?;
    let num_glyphs = maxp.u16(4)?;
    let long_loca = head.i16(50)? == 1;
    let num_metrics = hhea.u16(34)?;
    if num_metrics == 0 {
        return bad("no horizontal metrics");
    }
    let n = num_glyphs as usize;
    let mut points =
        Points { x: Vec::new(), y: Vec::new(), components: Vec::new(), advance: vec![0; n], lsb: vec![0; n] };
    shape.glyphs = vec![Glyph::default(); n];
    let mut flags = Vec::new();
    for gid in 0..num_glyphs {
        let g = gid as usize;
        if gid < num_metrics {
            points.advance[g] = hmtx.u16(4 * gid)?;
            points.lsb[g] = hmtx.i16(4 * gid + 2)?;
        } else {
            points.advance[g] = points.advance[num_metrics as usize - 1];
            points.lsb[g] = hmtx.i16(4 * num_metrics + 2 * (gid - num_metrics))?;
        }
        let (start, end) = if long_loca {
            (loca.u32(4 * gid)?, loca.u32(4 * gid + 4)?)
        } else {
            (2 * loca.u16(2 * gid)?, 2 * loca.u16(2 * gid + 2)?)
        };
        if start == end {
            continue;
        }
        shape.glyphs[g] = read_glyph(glyf.slice(start, end)?, shape, &mut points, &mut flags)?;
    }
    Ok(points)
}

fn read_glyph(g: Sfnt, shape: &mut Shape, points: &mut Points, flags: &mut Vec<u8>) -> R<Glyph> {
    let mut glyph = Glyph { contours: g.i16(0)? as i32, x_min: g.i16(2)? as i32, ..Glyph::default() };
    if glyph.contours < 0 {
        glyph.contours = -1;
        let first = points.components.len() as u32;
        let mut at = 10;
        loop {
            let flags = g.u16(at)? as u16;
            let mut c = Component {
                flags,
                gid: g.u16(at + 2)? as u16,
                arg1: 0,
                arg2: 0,
                transform: [0; 8],
                transform_len: 0,
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
            };
            at += 4;
            let (arg1, arg2, size) = if flags & ARGS_ARE_WORDS != 0 && flags & ARGS_ARE_XY_VALUES != 0 {
                (g.i16(at)?, g.i16(at + 2)?, 4)
            } else if flags & ARGS_ARE_WORDS != 0 {
                (g.u16(at)?, g.u16(at + 2)?, 4)
            } else if flags & ARGS_ARE_XY_VALUES != 0 {
                (g.i8(at)?, g.i8(at + 1)?, 2)
            } else {
                (g.u8(at)?, g.u8(at + 1)?, 2)
            };
            (c.arg1, c.arg2) = (arg1 as i32, arg2 as i32);
            at += size;
            let size = if flags & WE_HAVE_A_SCALE != 0 {
                c.a = g.f2dot14(at)?;
                c.d = c.a;
                2
            } else if flags & WE_HAVE_AN_X_AND_Y_SCALE != 0 {
                (c.a, c.d) = (g.f2dot14(at)?, g.f2dot14(at + 2)?);
                4
            } else if flags & WE_HAVE_A_TWO_BY_TWO != 0 {
                (c.a, c.b, c.c, c.d) = (g.f2dot14(at)?, g.f2dot14(at + 2)?, g.f2dot14(at + 4)?, g.f2dot14(at + 6)?);
                8
            } else {
                0
            };
            let transform = g.slice(at, at + size)?.0;
            c.transform[..transform.len()].copy_from_slice(transform);
            c.transform_len = size as u8;
            at += size;
            points.components.push(c);
            if flags & MORE_COMPONENTS == 0 {
                break;
            }
        }
        glyph.components = (first, points.components.len() as u32 - first);
        return Ok(glyph);
    }
    let mut n = 0;
    let first_end = shape.end_pts.len() as u32;
    for i in 0..glyph.contours as i64 {
        let end = g.u16(10 + 2 * i)?;
        if i > 0 && end < n {
            return bad("a glyph whose contours end out of order");
        }
        shape.end_pts.push(end as u16);
        n = end + 1;
    }
    glyph.ends = (first_end, glyph.contours as u32);
    let mut at = 12 + 2 * glyph.contours as i64;
    at += g.u16(at - 2)?; // The instructions, left out
    flags.clear();
    while (flags.len() as i64) < n {
        let f = g.u8(at)? as u8;
        at += 1;
        flags.push(f);
        if f & 0x08 != 0 {
            let repeat = g.u8(at)?;
            at += 1;
            for _ in 0..repeat {
                if flags.len() as i64 >= n {
                    break;
                }
                flags.push(f);
            }
        }
    }
    let first = points.x.len() as u32;
    glyph.points = (first, n as u32);
    shape.on_curve.extend(flags.iter().map(|f| f & 0x01 != 0));
    let mut v = 0;
    for &f in flags.iter() {
        if f & 0x02 != 0 && f & 0x10 != 0 {
            v += g.u8(at)?;
            at += 1;
        } else if f & 0x02 != 0 {
            v -= g.u8(at)?;
            at += 1;
        } else if f & 0x10 == 0 {
            v += g.i16(at)?;
            at += 2;
        }
        points.x.push(v as i32);
    }
    v = 0;
    for &f in flags.iter() {
        if f & 0x04 != 0 && f & 0x20 != 0 {
            v += g.u8(at)?;
            at += 1;
        } else if f & 0x04 != 0 {
            v -= g.u8(at)?;
            at += 1;
        } else if f & 0x20 == 0 {
            v += g.i16(at)?;
            at += 2;
        }
        points.y.push(v as i32);
    }
    Ok(glyph)
}

/// Nested components deeper than this are refused: a glyph in a loop of
/// components, or a font made up to exhaust the stack
const MAX_COMPONENT_DEPTH: i32 = 16;

/// The points of all composite glyphs, gathered from their components, at
/// most: 105,386 in Alegreya, the most of the fonts it was checked with
const MAX_COMPOSITE_POINTS: usize = 1 << 21;

/// The deltas a gvar table may apply, per byte of it: 0.43 points a byte
/// in the fonts it was checked with
const GVAR_WORK_PER_BYTE: i64 = 16;

type PointList = Rc<(Vec<f64>, Vec<f64>)>;

/// An instance being made: the font's shape, and its points moved
struct Instancer<'a> {
    file: &'a [u8],
    shape: &'a Shape,
    axes: Vec<Axis>,
    coords: Vec<f64>,
    p: Points,
    pp1x: Vec<i64>,
    pp2x: Vec<i64>,
    bounds: Vec<[i64; 4]>,
    outlined: Vec<bool>,
    bounds_done: Vec<bool>,
    composite: Vec<Option<PointList>>,
    composite_points: usize,
}

impl<'a> Instancer<'a> {
    fn new(file: &'a [u8], shape: &'a Shape, p: Points, values: &[(&str, f32)]) -> R<Self> {
        let mut axes = read_axes(file, shape, values)?;
        apply_avar(file, shape, &mut axes)?;
        let coords = axes.iter().map(|a| a.normalized).collect();
        Ok(Instancer {
            file,
            shape,
            axes,
            coords,
            p,
            pp1x: Vec::new(),
            pp2x: Vec::new(),
            bounds: Vec::new(),
            outlined: Vec::new(),
            bounds_done: Vec::new(),
            composite: Vec::new(),
            composite_points: 0,
        })
    }

    fn table(&self, tag: &[u8; 4]) -> Option<Sfnt<'a>> {
        self.shape.table(self.file, tag)
    }

    /// The cmap of the instance with the glyphs the font's rvrn feature
    /// swaps in at its coordinates; None when it swaps none
    fn rvrn_cmap(&self) -> Option<Vec<u8>> {
        varrvrn::rvrn_cmap(self.table(b"GSUB"), self.table(b"cmap"), self.table(b"maxp"), &self.coords)
    }

    fn instance(mut self) -> R<Vec<u8>> {
        if let Some(cff2) = &self.shape.cff2 {
            return self.cff2_instance(cff2);
        }
        self.move_glyphs()?;
        let mut tables: BTreeMap<[u8; 4], Cow<[u8]>> = BTreeMap::new();
        for (tag, &(start, end)) in &self.shape.tables {
            if !DROP_FROM_INSTANCE.contains(&tag) {
                tables.insert(*tag, Cow::Borrowed(&self.file[start..end]));
            }
        }
        let (glyf, loca) = self.write_glyphs();
        tables.insert(*b"glyf", glyf.into());
        tables.insert(*b"loca", loca.into());
        tables.insert(*b"hmtx", self.write_hmtx().into());
        tables.insert(*b"head", self.write_head()?.into());
        tables.insert(*b"hhea", self.write_hhea()?.into());
        tables.insert(*b"maxp", self.write_maxp().into());
        self.patch_metrics(&mut tables)?;
        if let Some(gpos) = self.table(b"GPOS") {
            tables.insert(*b"GPOS", self.patch_gpos(gpos)?);
        }
        if let Some(name) = self.table(b"name") {
            tables.insert(*b"name", self.write_name(name)?.into());
        }
        if let Some(cmap) = self.rvrn_cmap() {
            tables.insert(*b"cmap", cmap.into());
        }
        Ok(write_sfnt(&tables))
    }

    fn move_glyphs(&mut self) -> R<()> {
        let shape = self.shape;
        let count = shape.glyphs.len();
        let gvar = shape.needed(self.file, b"gvar")?;
        let mut reader = GvarReader::new(gvar, self.axes.len(), count)?;
        (self.pp1x, self.pp2x) = (vec![0; count], vec![0; count]);
        for (gid, glyph) in shape.glyphs.iter().enumerate() {
            let n = if glyph.contours < 0 { glyph.components.1 } else { glyph.points.1 } as usize;
            let pp1x = glyph.x_min as i64 - self.p.lsb[gid];
            let pp2x = pp1x + self.p.advance[gid];
            if !reader.deltas(gid as i64, &self.coords, shape, glyph, &self.p, n + 4)? {
                (self.pp1x[gid], self.pp2x[gid]) = (pp1x, pp2x);
                continue;
            }
            let (dx, dy) = (&reader.dx, &reader.dy);
            if glyph.contours < 0 {
                for (i, c) in self.p.components[range(glyph.components)].iter_mut().enumerate() {
                    if c.flags & ARGS_ARE_XY_VALUES != 0 {
                        c.arg1 = ot_round(c.arg1 as f64 + dx[i]) as i32;
                        c.arg2 = ot_round(c.arg2 as f64 + dy[i]) as i32;
                    }
                }
            } else {
                let r = range(glyph.points);
                for (i, (x, y)) in self.p.x[r.clone()].iter_mut().zip(&mut self.p.y[r]).enumerate() {
                    *x = ot_round(*x as f64 + dx[i]) as i32;
                    *y = ot_round(*y as f64 + dy[i]) as i32;
                }
            }
            self.pp1x[gid] = ot_round(pp1x as f64 + dx[n]);
            self.pp2x[gid] = ot_round(pp2x as f64 + dx[n + 1]);
        }
        self.bounds = vec![[0; 4]; count];
        self.outlined = vec![false; count];
        self.bounds_done = vec![false; count];
        self.composite = vec![None; count];
        for gid in 0..count {
            self.glyph_bounds(gid, 0)?;
        }
        for (gid, glyph) in shape.glyphs.iter().enumerate() {
            self.p.advance[gid] = (self.pp2x[gid] - self.pp1x[gid]).max(0);
            self.p.lsb[gid] = self.bounds[gid][0] - self.pp1x[gid];
            if glyph.contours == 0 {
                self.p.lsb[gid] = -self.pp1x[gid];
            }
        }
        Ok(())
    }

    /// The bounding box of the glyph as written, and whether it has one: of
    /// its points, or of its components' points moved and transformed
    fn glyph_bounds(&mut self, gid: usize, depth: i32) -> R<([i64; 4], bool)> {
        if self.bounds_done[gid] {
            return Ok((self.bounds[gid], self.outlined[gid]));
        }
        if depth > MAX_COMPONENT_DEPTH {
            return bad("composite glyphs nested too deep, or in a loop");
        }
        let glyph = self.shape.glyphs[gid];
        let mut b = [0i64; 4];
        let mut outlined = false;
        if glyph.contours > 0 {
            let r = range(glyph.points);
            let (xs, ys) = (&self.p.x[r.clone()], &self.p.y[r]);
            b = [xs[0] as i64, ys[0] as i64, xs[0] as i64, ys[0] as i64];
            for (&x, &y) in xs.iter().zip(ys) {
                (b[0], b[2]) = (b[0].min(x as i64), b[2].max(x as i64));
                (b[1], b[3]) = (b[1].min(y as i64), b[3].max(y as i64));
            }
            outlined = true;
        } else if glyph.contours < 0 && self.moved_only(glyph) {
            for i in range(glyph.components) {
                let c = self.p.components[i];
                if c.gid as usize >= self.shape.glyphs.len() {
                    return bad("a component that is not a glyph of the font");
                }
                let (cb, ok) = self.glyph_bounds(c.gid as usize, depth + 1)?;
                if !ok {
                    continue;
                }
                let (dx, dy) = (c.arg1 as i64, c.arg2 as i64);
                let cb = [cb[0] + dx, cb[1] + dy, cb[2] + dx, cb[3] + dy];
                if !outlined {
                    (b, outlined) = (cb, true);
                    continue;
                }
                b = [b[0].min(cb[0]), b[1].min(cb[1]), b[2].max(cb[2]), b[3].max(cb[3])];
            }
        } else if glyph.contours < 0 {
            let points = self.glyph_points(gid, depth)?;
            let (xs, ys) = (&points.0, &points.1);
            if !xs.is_empty() {
                let (mut x_min, mut y_min, mut x_max, mut y_max) = (xs[0], ys[0], xs[0], ys[0]);
                for (&x, &y) in xs.iter().zip(ys) {
                    (x_min, x_max) = (x_min.min(x), x_max.max(x));
                    (y_min, y_max) = (y_min.min(y), y_max.max(y));
                }
                b = [ot_round(x_min), ot_round(y_min), ot_round(x_max), ot_round(y_max)];
                outlined = true;
            }
        }
        (self.bounds[gid], self.outlined[gid], self.bounds_done[gid]) = (b, outlined, true);
        Ok((b, outlined))
    }

    /// Whether each component of the composite glyph is only moved, by an
    /// offset: its box is then its component's, moved
    fn moved_only(&self, glyph: Glyph) -> bool {
        self.p.components[range(glyph.components)].iter().all(|c| {
            c.flags & ARGS_ARE_XY_VALUES != 0
                && c.flags & (WE_HAVE_A_SCALE | WE_HAVE_AN_X_AND_Y_SCALE | WE_HAVE_A_TWO_BY_TWO) == 0
        })
    }

    /// The points of the glyph, its components' transformed and moved
    fn glyph_points(&mut self, gid: usize, depth: i32) -> R<PointList> {
        if let Some(points) = &self.composite[gid] {
            return Ok(points.clone());
        }
        if depth > MAX_COMPONENT_DEPTH {
            return bad("composite glyphs nested too deep, or in a loop");
        }
        let glyph = self.shape.glyphs[gid];
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        if glyph.contours >= 0 {
            let r = range(glyph.points);
            xs.extend(self.p.x[r.clone()].iter().map(|&v| v as f64));
            ys.extend(self.p.y[r].iter().map(|&v| v as f64));
        }
        if glyph.contours < 0 {
            for i in range(glyph.components) {
                let c = self.p.components[i];
                if c.gid as usize >= self.shape.glyphs.len() {
                    return bad("a component that is not a glyph of the font");
                }
                let child = self.glyph_points(c.gid as usize, depth + 1)?;
                let (cx, cy) = (&child.0, &child.1);
                self.composite_points += cx.len();
                if self.composite_points > MAX_COMPOSITE_POINTS {
                    return bad("composite glyphs of too many points");
                }
                let (dx, dy);
                if c.flags & ARGS_ARE_XY_VALUES != 0 {
                    let (ox, oy) = (c.arg1 as f64, c.arg2 as f64);
                    if c.flags & SCALED_COMPONENT_OFFSET != 0 {
                        (dx, dy) = (c.a * ox + c.c * oy, c.b * ox + c.d * oy);
                    } else {
                        (dx, dy) = (ox, oy);
                    }
                } else {
                    let (p1, p2) = (c.arg1 as usize, c.arg2 as usize);
                    if p1 >= xs.len() || p2 >= cx.len() {
                        return bad("a component that matches a point it has not");
                    }
                    let (x, y) = (cx[p2], cy[p2]);
                    dx = xs[p1] - (c.a * x + c.c * y);
                    dy = ys[p1] - (c.b * x + c.d * y);
                }
                for (&x, &y) in cx.iter().zip(cy) {
                    xs.push(c.a * x + c.c * y + dx);
                    ys.push(c.b * x + c.d * y + dy);
                }
            }
        }
        let points = Rc::new((xs, ys));
        self.composite[gid] = Some(points.clone());
        Ok(points)
    }

    fn write_glyphs(&self) -> (Vec<u8>, Vec<u8>) {
        let shape = self.shape;
        let mut loca = Vec::with_capacity(4 * (shape.glyphs.len() + 1));
        let mut glyf = Vec::with_capacity(shape.table(self.file, b"glyf").map_or(0, |t| t.0.len()));
        let mut buffers = GlyphBuffers::default();
        for (gid, glyph) in shape.glyphs.iter().enumerate() {
            put_u32(&mut loca, glyf.len() as i64);
            if glyph.contours == 0 {
                continue;
            }
            put_u16(&mut glyf, glyph.contours as i64);
            for v in self.bounds[gid] {
                put_u16(&mut glyf, clamp_i16(v));
            }
            if glyph.contours < 0 {
                for (i, c) in self.p.components[range(glyph.components)].iter().enumerate() {
                    let mut flags = c.flags & !WE_HAVE_INSTRUCTIONS;
                    if i == 0 {
                        flags |= OVERLAP_COMPOUND;
                    }
                    if c.flags & ARGS_ARE_XY_VALUES != 0 {
                        flags |= ARGS_ARE_WORDS;
                    }
                    put_u16(&mut glyf, flags as i64);
                    put_u16(&mut glyf, c.gid as i64);
                    if c.flags & ARGS_ARE_XY_VALUES != 0 {
                        put_u16(&mut glyf, clamp_i16(c.arg1 as i64));
                        put_u16(&mut glyf, clamp_i16(c.arg2 as i64));
                    } else if c.flags & ARGS_ARE_WORDS != 0 {
                        put_u16(&mut glyf, c.arg1 as i64);
                        put_u16(&mut glyf, c.arg2 as i64);
                    } else {
                        glyf.extend([c.arg1 as u8, c.arg2 as u8]);
                    }
                    glyf.extend_from_slice(&c.transform[..c.transform_len as usize]);
                }
            } else {
                buffers.append_simple_glyph(&mut glyf, self, glyph);
            }
            while glyf.len() % 4 != 0 {
                glyf.push(0);
            }
        }
        put_u32(&mut loca, glyf.len() as i64);
        (glyf, loca)
    }

    fn write_hmtx(&self) -> Vec<u8> {
        let mut hmtx = Vec::with_capacity(4 * self.p.advance.len());
        for (&advance, &lsb) in self.p.advance.iter().zip(&self.p.lsb) {
            put_u16(&mut hmtx, advance.min(0xFFFF));
            put_u16(&mut hmtx, clamp_i16(lsb));
        }
        hmtx
    }

    fn write_head(&self) -> R<Vec<u8>> {
        let mut head = self.shape.needed(self.file, b"head")?.0.to_vec();
        if head.len() < 54 {
            return bad("a head table too short");
        }
        let mut b: Option<[i64; 4]> = None;
        for gid in 0..self.p.advance.len() {
            if !self.has_outline(gid) {
                continue;
            }
            let g = self.bounds[gid];
            b = Some(match b {
                None => g,
                Some(b) => [b[0].min(g[0]), b[1].min(g[1]), b[2].max(g[2]), b[3].max(g[3])],
            });
        }
        for (i, v) in b.unwrap_or_default().into_iter().enumerate() {
            set_u16(&mut head, 36 + 2 * i, clamp_i16(v));
        }
        set_u16(&mut head, 50, 1); // Long offsets in loca
        head[8..12].fill(0); // checkSumAdjustment, set by write_sfnt
        Ok(head)
    }

    fn write_hhea(&self) -> R<Vec<u8>> {
        let mut hhea = self.shape.needed(self.file, b"hhea")?.0.to_vec();
        if hhea.len() < 36 {
            return bad("an hhea table too short");
        }
        // As in Go, of ints that wrap, from the bounds of 32 bits: those of a
        // malformed CFF2 font's outlines may lie far past them
        let (mut advance_max, mut min_lsb, mut min_rsb, mut max_extent) =
            (0, i32::MAX as i64, i32::MAX as i64, i32::MIN as i64);
        for gid in 0..self.p.advance.len() {
            let (advance, lsb) = (self.p.advance[gid], self.p.lsb[gid]);
            advance_max = advance_max.max(advance);
            if !self.has_outline(gid) {
                continue;
            }
            let width = self.bounds[gid][2].wrapping_sub(self.bounds[gid][0]);
            min_lsb = min_lsb.min(lsb);
            min_rsb = min_rsb.min(advance.wrapping_sub(lsb).wrapping_sub(width));
            max_extent = max_extent.max(lsb.wrapping_add(width));
        }
        if min_lsb == i32::MAX as i64 {
            (min_lsb, min_rsb, max_extent) = (0, 0, 0);
        }
        set_u16(&mut hhea, 10, advance_max.min(0xFFFF));
        set_u16(&mut hhea, 12, clamp_i16(min_lsb));
        set_u16(&mut hhea, 14, clamp_i16(min_rsb));
        set_u16(&mut hhea, 16, clamp_i16(max_extent));
        set_u16(&mut hhea, 34, self.p.advance.len() as i64);
        Ok(hhea)
    }

    /// Whether the glyph has an outline, whose bounds count in the font's:
    /// a glyph of contours or components, or of CFF2 a glyph drawn
    fn has_outline(&self, gid: usize) -> bool {
        if self.shape.cff2.is_some() { self.outlined[gid] } else { self.shape.glyphs[gid].contours != 0 }
    }

    fn write_maxp(&self) -> Vec<u8> {
        let mut maxp = self.table(b"maxp").map_or(Vec::new(), |t| t.0.to_vec());
        if maxp.len() >= 32 {
            set_u16(&mut maxp, 26, 0); // maxSizeOfInstructions
        }
        maxp
    }

    /// The metrics of the MVAR table, the weight and width classes of OS/2
    /// and the italic angle of post, of the instance
    fn patch_metrics(&self, tables: &mut BTreeMap<[u8; 4], Cow<[u8]>>) -> R<()> {
        if let Some(mvar) = self.table(b"MVAR")
            && mvar.len() >= 12
        {
            let record_size = mvar.u16(6)?;
            let count = mvar.u16(8)?;
            let store_offset = mvar.u16(10)?;
            if record_size >= 8 && store_offset != 0 {
                let mut store = ItemVarStore::new(mvar, store_offset, &self.coords)?;
                for i in 0..count {
                    let record = 12 + i * record_size;
                    let tag: [u8; 4] = mvar.slice(record, record + 4)?.0.try_into().unwrap();
                    let Some(&(_, table, offset)) = MVAR_FIELDS.iter().find(|(t, _, _)| *t == &tag) else {
                        continue;
                    };
                    let Some(t) = tables.get_mut(table) else { continue };
                    if offset + 2 > t.len() {
                        continue;
                    }
                    let delta = store.delta(mvar.u16(record + 4)?, mvar.u16(record + 6)?)?;
                    let s = Sfnt(&t[..]);
                    // The win ascent and descent are unsigned
                    let unsigned = table == b"OS/2" && (offset == 74 || offset == 76);
                    let value = if unsigned { s.u16(offset as i64)? } else { s.i16(offset as i64)? };
                    set_u16(t.to_mut(), offset, clamp_i16(ot_round(value as f64 + delta)));
                }
            }
        }
        for axis in &self.axes {
            match &axis.tag {
                b"wght" => {
                    if let Some(os2) = tables.get_mut(b"OS/2")
                        && os2.len() >= 6
                    {
                        set_u16(os2.to_mut(), 4, ot_round(axis.value).clamp(1, 1000));
                    }
                }
                b"wdth" => {
                    if let Some(os2) = tables.get_mut(b"OS/2")
                        && os2.len() >= 8
                    {
                        set_u16(os2.to_mut(), 6, width_class(axis.value));
                    }
                }
                b"slnt" => {
                    if let Some(post) = tables.get_mut(b"post")
                        && post.len() >= 8
                    {
                        let angle = ot_round(axis.value * 65536.0);
                        set_u16(post.to_mut(), 4, angle >> 16 & 0xFFFF);
                        set_u16(post.to_mut(), 6, angle & 0xFFFF);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The GPOS table with each value and anchor of a VariationIndex device
    /// table moved by its delta, and the device let go
    fn patch_gpos(&self, gpos: Sfnt<'a>) -> R<Cow<'a, [u8]>> {
        let Some(gdef) = self.table(b"GDEF") else { return Ok(Cow::Borrowed(gpos.0)) };
        if gdef.len() < 18 || gdef.u16(0)? != 1 || gdef.u16(2)? < 3 || gdef.u32(14)? == 0 {
            return Ok(Cow::Borrowed(gpos.0));
        }
        let mut p = GposPatcher {
            t: gpos.0.to_vec(),
            store: ItemVarStore::new(gdef, gdef.u32(14)?, &self.coords)?,
            done: std::collections::HashSet::new(),
        };
        let lookups = p.u16(8)?;
        let count = p.u16(lookups)?;
        for i in 0..count {
            let lookup = lookups + p.u16(lookups + 2 + 2 * i)?;
            let lookup_type = p.u16(lookup)?;
            let subtables = p.u16(lookup + 4)?;
            for j in 0..subtables {
                let at = lookup + p.u16(lookup + 6 + 2 * j)?;
                p.subtable(lookup_type, at)?;
            }
        }
        Ok(Cow::Owned(p.t))
    }

    /// The name table with the PostScript name of the instance, and without
    /// the names of languages given by a language tag
    fn write_name(&self, name: Sfnt) -> R<Vec<u8>> {
        let ps_name = self.post_script_name(name)?;
        let mut records: Vec<([i64; 4], Vec<u8>)> = Vec::new();
        let count = name.u16(2)?;
        let storage = name.u16(4)?;
        for i in 0..count {
            let r = 6 + 12 * i;
            let key = [name.u16(r)?, name.u16(r + 2)?, name.u16(r + 4)?, name.u16(r + 6)?];
            if key[3] == 6 || key[2] >= 0x8000 {
                continue;
            }
            let (length, offset) = (name.u16(r + 8)?, name.u16(r + 10)?);
            if storage + offset + length > name.len() {
                continue; // A name outside the table is left out
            }
            records.push((key, name.slice(storage + offset, storage + offset + length)?.0.to_vec()));
        }
        records.push(([1, 0, 0, 6], ps_name.as_bytes().to_vec()));
        records.push(([3, 1, 0x409, 6], ps_name.encode_utf16().flat_map(|c| c.to_be_bytes()).collect()));
        records.sort_by_key(|r| r.0); // Stable
        let mut out = Vec::new();
        put_u16(&mut out, 0);
        put_u16(&mut out, records.len() as i64);
        put_u16(&mut out, 6 + 12 * records.len() as i64);
        let mut texts = Vec::new();
        for (key, text) in &records {
            for v in key {
                put_u16(&mut out, *v);
            }
            put_u16(&mut out, text.len() as i64);
            put_u16(&mut out, texts.len() as i64);
            texts.extend_from_slice(text);
        }
        out.extend_from_slice(&texts);
        Ok(out)
    }

    /// The PostScript name of the instance, as Adobe's Technical Note #5902
    /// makes it: a named instance's own, else the font's prefix (name 25)
    /// and the value and tag of each axis not at its default
    fn post_script_name(&self, name: Sfnt) -> R<String> {
        let fvar = self.table(b"fvar").unwrap();
        let axis_count = self.axes.len() as i64;
        let instances = fvar.u16(12)?;
        let size = fvar.u16(14)?;
        let at = fvar.u16(4)? + fvar.u16(8)? * fvar.u16(10)?;
        if size >= 6 + 4 * axis_count {
            for i in 0..instances {
                let record = at + i * size;
                let mut matched = true;
                for (a, axis) in self.axes.iter().enumerate() {
                    if fvar.fixed(record + 4 + 4 * a as i64)? != axis.value {
                        matched = false;
                        break;
                    }
                }
                if matched {
                    let ps = name_string(name, fvar.u16(record + 4 + 4 * axis_count)?)?;
                    if !ps.is_empty() {
                        return Ok(ps);
                    }
                }
            }
        }
        let mut suffix = String::new();
        for axis in &self.axes {
            if axis.value == axis.default {
                continue;
            }
            let value = (axis.value * 100000.0).round() / 100000.0;
            suffix.push_str(&format!("_{value}{}", axis.name()));
        }
        if suffix.is_empty() {
            let ps = name_string(name, 6)?;
            if !ps.is_empty() {
                return Ok(ps);
            }
        }
        let mut prefix = name_string(name, 25)?;
        if prefix.is_empty() {
            let full = name_string(name, 6)?;
            prefix = full.strip_suffix("-Regular").unwrap_or(&full).to_string();
        }
        if prefix.is_empty() {
            prefix = name_string(name, 1)?;
        }
        Ok((prefix + &suffix).chars().filter(|&c| c > ' ' && c < '\x7f' && !"[](){}<>/%".contains(c)).collect())
    }
}

/// The tables an instance leaves out: those of the variations, and those of
/// hinting, which an instance has not
const DROP_FROM_INSTANCE: [&[u8; 4]; 19] = [
    b"fvar", b"gvar", b"avar", b"HVAR", b"VVAR", b"MVAR", b"STAT", b"cvar", b"fpgm", b"prep", b"cvt ", b"gasp",
    b"hdmx", b"LTSH", b"VDMX", b"vhea", b"vmtx", b"VORG", b"DSIG",
];

/// The fields of the MVAR tags: their table and offset
const MVAR_FIELDS: [(&[u8; 4], &[u8; 4], usize); 22] = [
    (b"hasc", b"OS/2", 68),
    (b"hdsc", b"OS/2", 70),
    (b"hlgp", b"OS/2", 72),
    (b"hcla", b"OS/2", 74),
    (b"hcld", b"OS/2", 76),
    (b"xhgt", b"OS/2", 86),
    (b"cpht", b"OS/2", 88),
    (b"sbxs", b"OS/2", 10),
    (b"sbys", b"OS/2", 12),
    (b"sbxo", b"OS/2", 14),
    (b"sbyo", b"OS/2", 16),
    (b"spxs", b"OS/2", 18),
    (b"spys", b"OS/2", 20),
    (b"spxo", b"OS/2", 22),
    (b"spyo", b"OS/2", 24),
    (b"strs", b"OS/2", 26),
    (b"stro", b"OS/2", 28),
    (b"hcrs", b"hhea", 18),
    (b"hcrn", b"hhea", 20),
    (b"hcof", b"hhea", 22),
    (b"undo", b"post", 8),
    (b"unds", b"post", 10),
];

/// The usWidthClass nearest the width, in percent of the normal one
fn width_class(percent: f64) -> i64 {
    const WIDTHS: [f64; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
    let mut class = 1;
    for (i, w) in WIDTHS.iter().enumerate() {
        if (percent - w).abs() < (percent - WIDTHS[class - 1]).abs() {
            class = i + 1;
        }
    }
    class as i64
}

/// The deltas of the gvar table for one glyph at a time, in buffers used
/// again for each
struct GvarReader<'a> {
    t: Sfnt<'a>,
    axis_count: usize,
    shared_tuples: i64,
    shared_count: i64,
    long: bool,
    data_start: i64,
    /// What is left of the deltas the table may apply: a table made up to
    /// apply many tuples to many points is refused, not worked through
    work: i64,
    dx: Vec<f64>,
    dy: Vec<f64>,
    tx: Vec<f64>,
    ty: Vec<f64>,
    touched: Vec<bool>,
    xs: Vec<i64>,
    ys: Vec<i64>,
    shared: Vec<i64>,
    points: Vec<i64>,
    refs: Vec<usize>,
    peak: Vec<f64>,
    start: Vec<f64>,
    end: Vec<f64>,
}

impl<'a> GvarReader<'a> {
    fn new(t: Sfnt<'a>, axis_count: usize, num_glyphs: usize) -> R<Self> {
        if t.u16(0)? != 1 {
            return bad("a gvar table of an unknown version");
        }
        let count = t.u16(4)? as usize;
        if count != axis_count {
            return bad("a gvar table not of the axes of the fvar table");
        }
        if t.u16(12)? as usize != num_glyphs {
            return bad("a gvar table not of the glyphs of the font");
        }
        Ok(GvarReader {
            t,
            axis_count: count,
            shared_count: t.u16(6)?,
            shared_tuples: t.u32(8)?,
            long: t.u16(14)? & 1 != 0,
            data_start: t.u32(16)?,
            work: GVAR_WORK_PER_BYTE * t.len() + (GVAR_WORK_PER_BYTE << 16),
            dx: Vec::new(),
            dy: Vec::new(),
            tx: Vec::new(),
            ty: Vec::new(),
            touched: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            shared: Vec::new(),
            points: Vec::new(),
            refs: Vec::new(),
            peak: vec![0.0; count],
            start: vec![0.0; count],
            end: vec![0.0; count],
        })
    }

    fn glyph_data(&self, gid: i64) -> R<Option<Sfnt<'a>>> {
        let t = self.t;
        let (start, end) = if self.long {
            (t.u32(20 + 4 * gid)?, t.u32(24 + 4 * gid)?)
        } else {
            (2 * t.u16(20 + 2 * gid)?, 2 * t.u16(22 + 2 * gid)?)
        };
        if start >= end {
            return Ok(None);
        }
        Ok(Some(t.slice(self.data_start + start, self.data_start + end)?))
    }

    /// The deltas of the glyph's n points (its points or components, then
    /// the four phantom points) at the coordinates, in dx and dy: false if
    /// the glyph has none
    fn deltas(&mut self, gid: i64, coords: &[f64], shape: &Shape, glyph: &Glyph, p: &Points, n: usize) -> R<bool> {
        let Some(data) = self.glyph_data(gid)? else { return Ok(false) };
        let mut count = data.u16(0)?;
        let shared_point_numbers = count & 0x8000 != 0;
        count &= 0x0FFF;
        let mut at = data.u16(2)?; // The serialized data
        let mut shared_all = false;
        self.shared.clear();
        if shared_point_numbers {
            (shared_all, at) = read_packed_points(data, at, &mut self.shared)?;
        }
        reset(&mut self.dx, n);
        reset(&mut self.dy, n);
        let mut header = 4;
        for _ in 0..count {
            let size = data.u16(header)?;
            let index = data.u16(header + 2)?;
            header += 4;
            if index & 0x8000 != 0 {
                for a in 0..self.axis_count {
                    self.peak[a] = data.f2dot14(header + 2 * a as i64)?;
                }
                header += 2 * self.axis_count as i64;
            } else {
                let shared = index & 0x0FFF;
                if shared >= self.shared_count {
                    return bad("a tuple that is not one of the shared tuples");
                }
                for a in 0..self.axis_count {
                    let at = self.shared_tuples + 2 * (shared * self.axis_count as i64 + a as i64);
                    self.peak[a] = self.t.f2dot14(at)?;
                }
            }
            let intermediate = index & 0x4000 != 0;
            if intermediate {
                for a in 0..self.axis_count {
                    self.start[a] = data.f2dot14(header + 2 * a as i64)?;
                    self.end[a] = data.f2dot14(header + 2 * (self.axis_count + a) as i64)?;
                }
                header += 4 * self.axis_count as i64;
            }
            let tuple = data.slice(at, at + size)?;
            at += size;
            let scalar = tuple_scalar(coords, &self.peak, &self.start, &self.end, intermediate);
            if scalar == 0.0 {
                continue;
            }
            self.work -= n as i64;
            if self.work < 0 {
                return bad("a gvar table of more deltas than its size can hold");
            }
            let mut q = 0;
            let mut all = shared_all;
            let private = index & 0x2000 != 0;
            if private {
                self.points.clear();
                (all, q) = read_packed_points(tuple, q, &mut self.points)?;
            }
            let points = if private { &self.points } else { &self.shared };
            let delta_count = if all { n } else { points.len() };
            q = read_packed_deltas(tuple, q, delta_count, &mut self.xs)?;
            read_packed_deltas(tuple, q, delta_count, &mut self.ys)?;
            if all {
                for j in 0..n {
                    self.dx[j] += scalar * self.xs[j] as f64;
                    self.dy[j] += scalar * self.ys[j] as f64;
                }
                continue;
            }
            reset(&mut self.tx, n);
            reset(&mut self.ty, n);
            self.touched.clear();
            self.touched.resize(n, false);
            for (j, &point) in points.iter().enumerate() {
                if (point as usize) < n {
                    let point = point as usize;
                    (self.tx[point], self.ty[point]) = (self.xs[j] as f64, self.ys[j] as f64);
                    self.touched[point] = true;
                }
            }
            if glyph.contours > 0 {
                let ends = &shape.end_pts[range(glyph.ends)];
                let r = range(glyph.points);
                let (x, y) = (&p.x[r.clone()], &p.y[r]);
                infer_deltas(&mut self.tx, &mut self.ty, &self.touched, ends, x, y, &mut self.refs);
            }
            for j in 0..n {
                self.dx[j] += scalar * self.tx[j];
                self.dy[j] += scalar * self.ty[j];
            }
        }
        Ok(true)
    }
}

fn reset(buffer: &mut Vec<f64>, n: usize) {
    buffer.clear();
    buffer.resize(n, 0.0);
}

/// The scalar of a tuple's deltas at the coordinates: 1 at its peak, 0
/// outside its region
fn tuple_scalar(coords: &[f64], peak: &[f64], start: &[f64], end: &[f64], intermediate: bool) -> f64 {
    let mut scalar = 1.0;
    for (a, &v) in coords.iter().enumerate() {
        let p = peak[a];
        if p == 0.0 || v == p {
            continue;
        }
        let (mut lower, mut upper) = (p.min(0.0), p.max(0.0));
        if intermediate {
            (lower, upper) = (start[a], end[a]);
            if lower > p || p > upper || (lower < 0.0 && upper > 0.0) {
                continue; // An invalid region: the axis does not limit it
            }
        }
        if v <= lower || v >= upper {
            return 0.0;
        }
        if v < p {
            scalar = scalar * (v - lower) / (p - lower);
        } else {
            scalar = scalar * (upper - v) / (upper - p);
        }
    }
    scalar
}

/// The packed point numbers at the offset, appended to points: whether they
/// are all the points (and none appended), and the offset after them
fn read_packed_points(b: Sfnt, mut at: i64, points: &mut Vec<i64>) -> R<(bool, i64)> {
    let mut count = b.u8(at)?;
    at += 1;
    if count == 0 {
        return Ok((true, at));
    }
    if count & 0x80 != 0 {
        count = (count & 0x7F) << 8 | b.u8(at)?;
        at += 1;
    }
    let mut point = 0;
    let start = points.len() as i64;
    while (points.len() as i64) - start < count {
        let control = b.u8(at)?;
        at += 1;
        let run = (control & 0x7F) + 1;
        for _ in 0..run {
            if (points.len() as i64) - start >= count {
                break;
            }
            if control & 0x80 != 0 {
                point += b.u16(at)?;
                at += 2;
            } else {
                point += b.u8(at)?;
                at += 1;
            }
            points.push(point);
        }
    }
    Ok((false, at))
}

/// The count packed deltas at the offset, in deltas: the offset after them
fn read_packed_deltas(b: Sfnt, mut at: i64, count: usize, deltas: &mut Vec<i64>) -> R<i64> {
    deltas.clear();
    while deltas.len() < count {
        let control = b.u8(at)?;
        at += 1;
        let run = (control & 0x3F) + 1;
        for _ in 0..run {
            if deltas.len() >= count {
                break;
            }
            match control & 0xC0 {
                0x80 => deltas.push(0),
                0x40 => {
                    deltas.push(b.i16(at)?);
                    at += 2;
                }
                0xC0 => {
                    deltas.push(b.i32(at)?);
                    at += 4;
                }
                _ => {
                    deltas.push(b.i8(at)?);
                    at += 1;
                }
            }
        }
    }
    Ok(at)
}

/// The deltas of the points a tuple leaves out, inferred from those of the
/// points before and after them on their contour (IUP)
fn infer_deltas(
    tx: &mut [f64],
    ty: &mut [f64],
    touched: &[bool],
    ends: &[u16],
    x: &[i32],
    y: &[i32],
    refs: &mut Vec<usize>,
) {
    let mut start = 0;
    for &end in ends {
        let end = end as usize;
        refs.clear();
        refs.extend((start..=end).filter(|&i| touched[i]));
        if !refs.is_empty() && refs.len() <= end - start {
            for (r, &reference) in refs.iter().enumerate() {
                let next = refs[(r + 1) % refs.len()];
                let mut i = reference + 1;
                loop {
                    if i > end {
                        i = start;
                    }
                    if i == next {
                        break;
                    }
                    tx[i] = infer_delta(x[i], x[reference], x[next], tx[reference], tx[next]);
                    ty[i] = infer_delta(y[i], y[reference], y[next], ty[reference], ty[next]);
                    i += 1;
                }
            }
        }
        start = end + 1;
    }
}

fn infer_delta(v: i32, mut v1: i32, mut v2: i32, mut d1: f64, mut d2: f64) -> f64 {
    if v1 == v2 {
        return if d1 == d2 { d1 } else { 0.0 };
    }
    if v1 > v2 {
        (v1, v2, d1, d2) = (v2, v1, d2, d1);
    }
    if v <= v1 {
        return d1;
    }
    if v >= v2 {
        return d2;
    }
    d1 + (v - v1) as f64 * (d2 - d1) / (v2 - v1) as f64
}

#[derive(Default)]
struct GlyphBuffers {
    flags: Vec<u8>,
    xs: Vec<u8>,
    ys: Vec<u8>,
}

impl GlyphBuffers {
    /// The simple glyph's contours, flags and coordinates, packed
    fn append_simple_glyph(&mut self, glyf: &mut Vec<u8>, inst: &Instancer, glyph: &Glyph) {
        for &end in &inst.shape.end_pts[range(glyph.ends)] {
            put_u16(glyf, end as i64);
        }
        put_u16(glyf, 0); // No instructions
        let r = range(glyph.points);
        let on_curve = &inst.shape.on_curve[r.clone()];
        let (x, y) = (&inst.p.x[r.clone()], &inst.p.y[r]);
        let n = x.len();
        self.flags.clear();
        self.xs.clear();
        self.ys.clear();
        let (mut last_x, mut last_y) = (0i64, 0i64);
        for i in 0..n {
            let mut f = if on_curve[i] { 0x01u8 } else { 0 };
            if i == 0 {
                f |= 0x40; // OVERLAP_SIMPLE
            }
            let (dx, dy) = (x[i] as i64 - last_x, y[i] as i64 - last_y);
            (last_x, last_y) = (x[i] as i64, y[i] as i64);
            f |= pack_coordinate(dx, 0x02, 0x10, &mut self.xs);
            f |= pack_coordinate(dy, 0x04, 0x20, &mut self.ys);
            self.flags.push(f);
        }
        let mut i = 0;
        while i < n {
            let mut repeat = 0;
            while i + repeat + 1 < n && self.flags[i + repeat + 1] == self.flags[i] && repeat < 255 {
                repeat += 1;
            }
            if repeat > 0 {
                glyf.extend([self.flags[i] | 0x08, repeat as u8]);
            } else {
                glyf.push(self.flags[i]);
            }
            i += repeat + 1;
        }
        glyf.extend_from_slice(&self.xs);
        glyf.extend_from_slice(&self.ys);
    }
}

/// The coordinate's delta packed, a byte or two, and its flags
fn pack_coordinate(d: i64, short: u8, same_or_positive: u8, out: &mut Vec<u8>) -> u8 {
    if d == 0 {
        same_or_positive
    } else if d > -256 && d < 256 {
        out.push(d.unsigned_abs() as u8);
        if d > 0 { short | same_or_positive } else { short }
    } else {
        put_u16(out, clamp_i16(d));
        0
    }
}

fn clamp_i16(v: i64) -> i64 {
    v.clamp(i16::MIN as i64, i16::MAX as i64) & 0xFFFF
}

fn put_u16(b: &mut Vec<u8>, v: i64) {
    b.extend([(v >> 8) as u8, v as u8]);
}

fn put_u32(b: &mut Vec<u8>, v: i64) {
    b.extend((v as u32).to_be_bytes());
}

fn set_u16(b: &mut [u8], at: usize, v: i64) {
    b[at] = (v >> 8) as u8;
    b[at + 1] = v as u8;
}

/// An item variation store, its deltas read once each
struct ItemVarStore<'a> {
    t: Sfnt<'a>,
    /// The offsets of the item variation data
    data: Vec<i64>,
    scalars: Vec<f64>,
    deltas: Vec<Vec<f64>>,
}

impl<'a> ItemVarStore<'a> {
    fn new(t: Sfnt<'a>, at: i64, coords: &[f64]) -> R<Self> {
        if t.u16(at)? != 1 {
            return bad("an item variation store of an unknown format");
        }
        let regions = at + t.u32(at + 2)?;
        let count = t.u16(at + 6)?;
        let mut data = Vec::with_capacity(count as usize);
        for i in 0..count {
            data.push(at + t.u32(at + 8 + 4 * i)?);
        }
        let axis_count = t.u16(regions)? as usize;
        if axis_count != coords.len() {
            return bad("a variation region list not of the axes of the fvar table");
        }
        let region_count = t.u16(regions + 2)?;
        let (mut start, mut peak, mut end) = (vec![0.0; axis_count], vec![0.0; axis_count], vec![0.0; axis_count]);
        let mut scalars = Vec::with_capacity(region_count as usize);
        for r in 0..region_count {
            for a in 0..axis_count {
                let record = regions + 4 + 6 * (r * axis_count as i64 + a as i64);
                (start[a], peak[a], end[a]) = (t.f2dot14(record)?, t.f2dot14(record + 2)?, t.f2dot14(record + 4)?);
            }
            scalars.push(tuple_scalar(coords, &peak, &start, &end, true));
        }
        let deltas = vec![Vec::new(); data.len()];
        Ok(ItemVarStore { t, data, scalars, deltas })
    }

    fn delta(&mut self, outer: i64, inner: i64) -> R<f64> {
        let (o, i) = (outer as usize, inner as usize);
        if o >= self.data.len() {
            return Ok(0.0);
        }
        if self.deltas[o].is_empty() {
            let count = self.t.u16(self.data[o])? as usize;
            self.deltas[o] = vec![f64::NAN; count];
        }
        if i >= self.deltas[o].len() {
            return Ok(0.0);
        }
        if !self.deltas[o][i].is_nan() {
            return Ok(self.deltas[o][i]);
        }
        let d = self.read_delta(o, inner)?;
        self.deltas[o][i] = d;
        Ok(d)
    }

    fn read_delta(&self, outer: usize, inner: i64) -> R<f64> {
        let (t, d) = (self.t, self.data[outer]);
        let item_count = t.u16(d)?;
        let mut word_count = t.u16(d + 2)?;
        let long = word_count & 0x8000 != 0;
        word_count &= 0x7FFF;
        let region_count = t.u16(d + 4)?;
        if inner >= item_count || word_count > region_count {
            return Ok(0.0);
        }
        let (word_size, small_size) = if long { (4, 2) } else { (2, 1) };
        let row_size = word_count * word_size + (region_count - word_count) * small_size;
        let mut at = d + 6 + 2 * region_count + inner * row_size;
        let mut sum = 0.0;
        for k in 0..region_count {
            let v = if k < word_count && long {
                t.i32(at)?
            } else if k < word_count || long {
                t.i16(at)?
            } else {
                t.i8(at)?
            };
            at += if k < word_count { word_size } else { small_size };
            let region = t.u16(d + 6 + 2 * k)? as usize;
            if region >= self.scalars.len() {
                return bad("an item variation of a region that is not in the list");
            }
            sum += self.scalars[region] * v as f64;
        }
        Ok(sum)
    }
}

/// The GPOS table copied and its device tables applied, each subtable,
/// pair set and anchor once
struct GposPatcher<'a> {
    t: Vec<u8>,
    store: ItemVarStore<'a>,
    done: std::collections::HashSet<i64>,
}

/// The offsets in a value record of the values that have a device table,
/// and of their devices
#[derive(Default)]
struct ValueLayout {
    count: usize,
    value: [i64; 4],
    devices: [i64; 4],
}

impl ValueLayout {
    fn new(format: i64) -> Self {
        let mut fields = [0i64; 8];
        let mut offset = 0;
        for (bit, field) in fields.iter_mut().enumerate() {
            if format & (1 << bit) != 0 {
                *field = offset;
                offset += 2;
            }
        }
        let mut layout = ValueLayout::default();
        for bit in 4..8 {
            if format & (1 << bit) != 0 && format & (1 << (bit - 4)) != 0 {
                layout.value[layout.count] = fields[bit - 4];
                layout.devices[layout.count] = fields[bit];
                layout.count += 1;
            }
        }
        layout
    }
}

fn value_record_size(format: i64) -> i64 {
    2 * (format & 0xFF).count_ones() as i64
}

impl GposPatcher<'_> {
    fn u16(&self, at: i64) -> R<i64> {
        Sfnt(&self.t).u16(at)
    }

    fn once(&mut self, at: i64) -> bool {
        self.done.insert(at)
    }

    fn subtable(&mut self, lookup_type: i64, at: i64) -> R<()> {
        if !self.once(at) {
            return Ok(());
        }
        match lookup_type {
            9 => {
                let ext_type = self.u16(at + 2)?;
                if ext_type != 9 {
                    let offset = Sfnt(&self.t).u32(at + 4)?;
                    self.subtable(ext_type, at + offset)?;
                }
            }
            1 => {
                let (format, value_format) = (self.u16(at)?, self.u16(at + 4)?);
                let layout = ValueLayout::new(value_format);
                if layout.count == 0 {
                    return Ok(());
                }
                if format == 1 {
                    self.value(at + 6, &layout, at)?;
                } else if format == 2 {
                    let size = value_record_size(value_format);
                    for i in 0..self.u16(at + 6)? {
                        self.value(at + 8 + i * size, &layout, at)?;
                    }
                }
            }
            2 => self.pairs(at)?,
            3 => {
                for i in 0..self.u16(at + 4)? {
                    for anchor in [self.u16(at + 6 + 4 * i)?, self.u16(at + 8 + 4 * i)?] {
                        if anchor != 0 {
                            self.anchor(at + anchor)?;
                        }
                    }
                }
            }
            4 | 6 => {
                let class_count = self.u16(at + 6)?;
                let marks = at + self.u16(at + 8)?;
                self.mark_array(marks)?;
                let bases = at + self.u16(at + 10)?;
                for i in 0..self.u16(bases)? * class_count {
                    let anchor = self.u16(bases + 2 + 2 * i)?;
                    if anchor != 0 {
                        self.anchor(bases + anchor)?;
                    }
                }
            }
            5 => {
                let class_count = self.u16(at + 6)?;
                let marks = at + self.u16(at + 8)?;
                self.mark_array(marks)?;
                let ligatures = at + self.u16(at + 10)?;
                for i in 0..self.u16(ligatures)? {
                    let attach = ligatures + self.u16(ligatures + 2 + 2 * i)?;
                    if !self.once(attach) {
                        continue;
                    }
                    for k in 0..self.u16(attach)? * class_count {
                        let anchor = self.u16(attach + 2 + 2 * k)?;
                        if anchor != 0 {
                            self.anchor(attach + anchor)?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn pairs(&mut self, at: i64) -> R<()> {
        let (format, format1, format2) = (self.u16(at)?, self.u16(at + 4)?, self.u16(at + 6)?);
        let (size1, size2) = (value_record_size(format1), value_record_size(format2));
        let (layout1, layout2) = (ValueLayout::new(format1), ValueLayout::new(format2));
        if layout1.count == 0 && layout2.count == 0 {
            return Ok(());
        }
        if format == 1 {
            for i in 0..self.u16(at + 8)? {
                // The device offsets of a pair set's records are from the set
                let set = at + self.u16(at + 10 + 2 * i)?;
                if !self.once(set) {
                    continue;
                }
                for j in 0..self.u16(set)? {
                    let record = set + 2 + j * (2 + size1 + size2);
                    self.value(record + 2, &layout1, set)?;
                    self.value(record + 2 + size1, &layout2, set)?;
                }
            }
        } else if format == 2 {
            let records = self.u16(at + 12)? * self.u16(at + 14)?;
            for i in 0..records {
                let record = at + 16 + i * (size1 + size2);
                self.value(record, &layout1, at)?;
                self.value(record + size1, &layout2, at)?;
            }
        }
        Ok(())
    }

    fn mark_array(&mut self, at: i64) -> R<()> {
        if !self.once(at) {
            return Ok(());
        }
        for i in 0..self.u16(at)? {
            let anchor = self.u16(at + 4 + 4 * i)?;
            if anchor != 0 {
                self.anchor(at + anchor)?;
            }
        }
        Ok(())
    }

    fn anchor(&mut self, at: i64) -> R<()> {
        if !self.once(at) || self.u16(at)? != 3 {
            return Ok(());
        }
        for i in 0..2 {
            let device = self.u16(at + 6 + 2 * i)?;
            if device != 0 {
                self.patch(at + 2 + 2 * i, at + 6 + 2 * i, at + device)?;
            }
        }
        Ok(())
    }

    fn value(&mut self, at: i64, layout: &ValueLayout, base: i64) -> R<()> {
        for i in 0..layout.count {
            let device = self.u16(at + layout.devices[i])?;
            if device != 0 {
                self.patch(at + layout.value[i], at + layout.devices[i], base + device)?;
            }
        }
        Ok(())
    }

    /// The value moved by the delta of its VariationIndex table, and the
    /// device offset made null; a device table of hinting is left as it is
    fn patch(&mut self, value: i64, device_offset: i64, device: i64) -> R<()> {
        let len = self.t.len() as i64;
        if device < 0 || device > len - 6 || value > len - 2 || device_offset > len - 2 {
            return bad("a device table outside the GPOS table");
        }
        let (value, device_offset, device) = (value as usize, device_offset as usize, device as usize);
        let t = &self.t;
        if t[device + 4] != 0x80 || t[device + 5] != 0 {
            return Ok(()); // A device table of the hinting
        }
        let outer = (t[device] as i64) << 8 | t[device + 1] as i64;
        let inner = (t[device + 2] as i64) << 8 | t[device + 3] as i64;
        let v = i16::from_be_bytes([t[value], t[value + 1]]) as i64;
        let delta = self.store.delta(outer, inner)?;
        set_u16(&mut self.t, value, clamp_i16(ot_round(v as f64 + delta)));
        set_u16(&mut self.t, device_offset, 0);
        Ok(())
    }
}

/// The name of the ID in the name table: of Windows in English, else of
/// the Mac
fn name_string(name: Sfnt, name_id: i64) -> R<String> {
    let count = name.u16(2)?;
    let storage = name.u16(4)?;
    let mut mac = String::new();
    for i in 0..count {
        let r = 6 + 12 * i;
        if name.u16(r + 6)? != name_id {
            continue;
        }
        let (platform, encoding, language) = (name.u16(r)?, name.u16(r + 2)?, name.u16(r + 4)?);
        let (length, offset) = (name.u16(r + 8)?, name.u16(r + 10)?);
        if storage + offset + length > name.len() {
            continue;
        }
        let text = name.slice(storage + offset, storage + offset + length)?.0;
        if platform == 3 && (encoding == 1 || encoding == 10) && language == 0x409 {
            let units: Vec<u16> = text.as_chunks::<2>().0.iter().map(|&c| u16::from_be_bytes(c)).collect();
            return Ok(String::from_utf16_lossy(&units));
        }
        if platform == 1 && encoding == 0 && language == 0 && mac.is_empty() {
            mac = String::from_utf8_lossy(text).into_owned();
        }
    }
    Ok(mac)
}

/// The font file of the tables, in the order of their tags, with their
/// checksums and head's checkSumAdjustment
fn write_sfnt(tables: &BTreeMap<[u8; 4], Cow<[u8]>>) -> Vec<u8> {
    let n = tables.len();
    let mut entry_selector = 0;
    while 1 << (entry_selector + 1) <= n {
        entry_selector += 1;
    }
    let search_range = 16 << entry_selector;
    let size = 12 + 16 * n + tables.values().map(|t| (t.len() + 3) & !3).sum::<usize>();
    let mut font = Vec::with_capacity(size);
    // 'OTTO' for CFF outlines, as the OpenType specification has it
    put_u32(&mut font, if tables.contains_key(b"CFF ") { 0x4F54544F } else { 0x00010000 });
    put_u16(&mut font, n as i64);
    put_u16(&mut font, search_range as i64);
    put_u16(&mut font, entry_selector as i64);
    put_u16(&mut font, (16 * n - search_range) as i64);
    let mut offset = 12 + 16 * n;
    let mut font_sum = 0u32;
    for (tag, table) in tables {
        let sum = sfnt_checksum(table);
        font_sum = font_sum.wrapping_add(sum);
        font.extend_from_slice(tag);
        put_u32(&mut font, sum as i64);
        put_u32(&mut font, offset as i64);
        put_u32(&mut font, table.len() as i64);
        offset += (table.len() + 3) & !3;
    }
    font_sum = font_sum.wrapping_add(sfnt_checksum(&font));
    let mut head_at = None;
    for (tag, table) in tables {
        if tag == b"head" {
            head_at = Some(font.len());
        }
        font.extend_from_slice(table);
        while font.len() % 4 != 0 {
            font.push(0);
        }
    }
    if let Some(at) = head_at {
        let adjustment = 0xB1B0AFBAu32.wrapping_sub(font_sum);
        font[at + 8..at + 12].copy_from_slice(&adjustment.to_be_bytes());
    }
    font
}

fn sfnt_checksum(b: &[u8]) -> u32 {
    let mut sum = 0u32;
    let (words, rest) = b.as_chunks::<4>();
    for &w in words {
        sum = sum.wrapping_add(u32::from_be_bytes(w));
    }
    let mut last = [0u8; 4];
    last[..rest.len()].copy_from_slice(rest);
    sum.wrapping_add(u32::from_be_bytes(last))
}

/// A static font made from the variable font at the axis values given by
/// their tags, as `[("wght", 350.0)]`: an ordinary .ttf of a variable .ttf,
/// an ordinary .otf of a variable .otf of CFF2 outlines, to embed as any
/// other. Its characters map to the glyphs the font's rvrn feature swaps
/// in at the values, as Fraunces' upright h, m, n and s with WONK 0.
/// Making an instance takes a millisecond or two; a
/// program that uses one many times keeps it, or uses a [`VariableFont`].
pub fn instance_font(font_file: &[u8], axes: &[(&str, f32)]) -> Result<Vec<u8>, String> {
    let (shape, points) = parse_variable_font(font_file)?;
    // Used once: the instance moves the font's own points
    Instancer::new(font_file, &shape, points, axes)?.instance()
}

/// The most bytes of instances a [`VariableFont`] keeps: a dozen of IBM
/// Plex Sans, of about 320 KB each
const VARIABLE_FONT_CACHE_BYTES: usize = 4 << 20;

/// An axis of a variable font: its tag, such as "wght", and its range
#[derive(Clone, Debug, PartialEq)]
pub struct FontAxis {
    pub tag: String,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

/// A variable font read once, a .ttf or a .otf of CFF2 outlines, its
/// instances made the first time each is asked for and kept, up to 4 MB of
/// them, or as many bytes as set_cache_size sets; the one used least
/// recently goes first, and one larger than the size alone is made and not
/// kept. An instance is kept by the values of the axes, in their ranges,
/// so that one kept is the same, byte for byte, as instance_font makes.
pub struct VariableFont {
    file: Box<[u8]>,
    shape: Shape,
    points: Points,
    cache: Mutex<Cache>,
}

struct Cache {
    /// Used least recently first
    entries: Vec<(Vec<u64>, Arc<[u8]>)>,
    bytes: usize,
    /// The most bytes kept
    limit: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Cache { entries: Vec::new(), bytes: 0, limit: VARIABLE_FONT_CACHE_BYTES }
    }
}

impl Cache {
    /// Lets go of the instances used least recently until those kept and
    /// the bytes more fit in the limit
    fn trim(&mut self, more: usize) {
        while !self.entries.is_empty() && self.bytes + more > self.limit {
            let (_, first) = self.entries.remove(0);
            self.bytes -= first.len();
        }
    }
}

impl VariableFont {
    /// The variable font read: its bytes copied
    pub fn new(font_file: &[u8]) -> Result<Self, String> {
        let (shape, points) = parse_variable_font(font_file)?;
        Ok(VariableFont { file: font_file.into(), shape, points, cache: Mutex::new(Cache::default()) })
    }

    /// The font's axes, in the order of its fvar table
    pub fn axes(&self) -> Vec<FontAxis> {
        let axes = read_axes(&self.file, &self.shape, &[]).unwrap_or_default();
        axes.iter()
            .map(|a| FontAxis { tag: a.name(), min: a.min as f32, default: a.default as f32, max: a.max as f32 })
            .collect()
    }

    /// The instance at the axis values: the one kept, or made and kept
    pub fn instance(&self, axes: &[(&str, f32)]) -> Result<Arc<[u8]>, String> {
        let instancer = Instancer::new(&self.file, &self.shape, Points::default(), axes)?;
        let key: Vec<u64> = instancer.axes.iter().map(|a| a.value.to_bits()).collect();
        if let Some(instance) = self.lookup(&key) {
            return Ok(instance);
        }
        let instancer = Instancer { p: self.points.clone(), ..instancer };
        let instance: Arc<[u8]> = instancer.instance()?.into();
        self.keep(key, instance.clone());
        Ok(instance)
    }

    fn lookup(&self, key: &[u64]) -> Option<Arc<[u8]>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let i = cache.entries.iter().position(|(k, _)| k == key)?;
        let entry = cache.entries.remove(i);
        let instance = entry.1.clone();
        cache.entries.push(entry); // Used last
        Some(instance)
    }

    fn keep(&self, key: Vec<u64>, instance: Arc<[u8]>) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if instance.len() > cache.limit {
            return;
        }
        if cache.entries.iter().any(|(k, _)| *k == key) {
            return; // Made meanwhile by another thread
        }
        cache.trim(instance.len());
        cache.bytes += instance.len();
        cache.entries.push((key, instance));
    }

    /// Sets how many bytes of instances the font keeps, 4 MB unless set:
    /// more for a font whose instances are large, such as Noto Sans CJK, of
    /// 18 MB each, or 0 to keep none. The instances used least recently are
    /// let go until those kept fit.
    pub fn set_cache_size(&self, bytes: usize) -> &Self {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.limit = bytes;
        cache.trim(0);
        self
    }

    /// The bytes of the instances kept
    pub fn cached_bytes(&self) -> usize {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).bytes
    }
}
