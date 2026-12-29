//! The outlines of the glyphs of a font, read from the font file itself: the
//! glyf table of a TrueType font, its quadratic contours drawn exactly as
//! cubic curves, composite glyphs with the transforms of their parts; or the
//! Type 2 charstrings of the CFF table of an OpenType font, with their
//! subroutines, the hints left out. A variable font is one instance of it by
//! then, whose tables are those of any other. What a filter blurs of a text of
//! an SVG is drawn with them.
//!
//! An outline is in the units of the font, y up, filled with the nonzero
//! winding rule; the matrix takes the units to the em, so that the size of the
//! font times the matrix, moved to the glyph's place, draws it.

use crate::cff_subset::{
    CHAR_STRINGS, Entry, FD_ARRAY, FD_SELECT, FONT_MATRIX, Index, PRIVATE, ROS, bias, block, entry_of, fd_of,
    fd_select_length, read_dict, read_index, read_private,
};
use crate::svg_image::Builder;
use crate::svg_path_data::PathOp;
use std::sync::Arc;

/// A font, or a glyph of it, whose tables are damaged
struct Damaged;

type R<T> = Result<T, Damaged>;

impl From<crate::cff_subset::Fail> for Damaged {
    fn from(_: crate::cff_subset::Fail) -> Damaged {
        Damaged
    }
}

/// The outlines of a font, whose bytes are the ones from from to to of data
pub(crate) struct GlyphOutline {
    data: Arc<[u8]>,
    from: usize,
    to: usize,
    /// The units of the font to the em: a b c d e f
    matrix: [f64; 6],
    glyphs: usize,
    kind: Kind,
}

enum Kind {
    TrueType(Glyf),
    Cff(Cff),
}

struct Glyf {
    glyf: usize,
    glyf_length: usize,
    loca: usize,
    long_offsets: bool,
}

struct Cff {
    char_strings: Index,
    global: Index,
    /// The subroutines of each Font DICT, or of the font
    local: Vec<Option<Index>>,
    /// The Font DICT of each glyph, and the FontMatrix of each, of a CID-keyed
    /// font
    fd_of: Option<Vec<usize>>,
    fd_matrix: Vec<[f64; 6]>,
}

/// The default FontMatrix of a CFF font
const THOUSANDTH: [f64; 6] = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];
/// The bound of the points of an outline, in the units of the font: a font's
/// are within 32,768, and a charstring's arithmetic can make larger ones, or
/// ones not finite, which a path cannot have
const MAX_COORDINATE: f64 = 1e6;
/// The most bytes of charstrings a glyph runs, subroutines and all; and the
/// most glyphs and points a TrueType glyph reads, its parts and theirs
const MAX_WORK: usize = 1 << 20;
/// Composite glyphs nested deeper are in a loop, or no font's
const MAX_PARTS_DEPTH: usize = 16;
/// Type 2 nests subroutines 10 deep at most
const MAX_CALLS_DEPTH: usize = 10;

fn u16_at(data: &[u8], at: usize) -> R<usize> {
    let bytes = data.get(at..).and_then(|rest| rest.get(..2)).ok_or(Damaged)?;
    Ok(usize::from(bytes[0]) << 8 | usize::from(bytes[1]))
}

fn u32_at(data: &[u8], at: usize) -> R<usize> {
    let value = u16_at(data, at)? << 16 | u16_at(data, at + 2)?;
    if value > i32::MAX as usize { Err(Damaged) } else { Ok(value) }
}

fn i16_at(data: &[u8], at: usize) -> R<i64> {
    u16_at(data, at).map(|value| i64::from(value as u16 as i16))
}

fn byte_at(data: &[u8], at: usize) -> R<usize> {
    data.get(at).map(|&byte| usize::from(byte)).ok_or(Damaged)
}

fn f2dot14(data: &[u8], at: usize) -> R<f64> {
    Ok(i16_at(data, at)? as f64 / 16384.0)
}

impl GlyphOutline {
    /// The outlines of the bytes from from to to of the data: a TrueType font,
    /// or the CFF table of an OpenType font; None for tables that are damaged
    pub(crate) fn new(data: &Arc<[u8]>, from: usize, to: usize, cff: bool) -> Option<GlyphOutline> {
        let bytes = data.get(from..to)?;
        let (matrix, glyphs, kind) = if cff { read_cff(bytes) } else { read_true_type(bytes) }.ok()?;
        Some(GlyphOutline { data: data.clone(), from, to, matrix, glyphs, kind })
    }

    /// The matrix that takes the units of the glyph to the em: of the font, or
    /// of the glyph's Font DICT in a CID-keyed CFF font
    pub(crate) fn matrix_of(&self, gid: usize) -> [f64; 6] {
        if let Kind::Cff(cff) = &self.kind
            && let Some(&fd) = cff.fd_of.as_ref().and_then(|fd_of| fd_of.get(gid))
        {
            return cff.fd_matrix[fd];
        }
        self.matrix
    }

    /// The outline of the glyph, none for one that draws nothing, as the
    /// space, or None for one that is damaged or is not in the font
    pub(crate) fn outline(&self, gid: usize) -> Option<Vec<PathOp>> {
        if gid >= self.glyphs {
            return None;
        }
        let data = &self.data[self.from..self.to];
        let mut pen = Pen::default();
        match &self.kind {
            Kind::Cff(cff) => {
                let mut run = CharString::new(data, cff, gid, &mut pen);
                run.run(cff.char_strings.objects[gid], cff.char_strings.objects[gid + 1], 0).ok()?;
            }
            Kind::TrueType(glyf) => {
                let mut points = Points::default();
                glyf.points(data, self.glyphs, gid, &mut points, &mut 0, 0).ok()?;
                points.draw(&mut pen);
            }
        }
        (!pen.out_of_range).then_some(pen.path.operations)
    }
}

/// readTrueType: the head, loca and glyf tables
fn read_true_type(data: &[u8]) -> R<([f64; 6], usize, Kind)> {
    let (mut head, mut loca, mut glyf) = (None, None, None);
    for i in 0..u16_at(data, 4)? {
        let entry = 12 + 16 * i;
        let tag = data.get(entry..entry + 4).ok_or(Damaged)?;
        let (offset, length) = (u32_at(data, entry + 8)?, u32_at(data, entry + 12)?);
        if offset + length > data.len() {
            return Err(Damaged);
        }
        match tag {
            b"head" => head = Some(offset),
            b"loca" => loca = Some((offset, length)),
            b"glyf" => glyf = Some((offset, length)),
            _ => {}
        }
    }
    let (Some(head), Some((loca, loca_length)), Some((glyf, glyf_length))) = (head, loca, glyf) else {
        return Err(Damaged);
    };
    let units_per_em = u16_at(data, head + 18)?;
    let long_offsets = u16_at(data, head + 50)? == 1;
    if units_per_em == 0 {
        return Err(Damaged);
    }
    let em = 1.0 / units_per_em as f64;
    let step = if long_offsets { 4 } else { 2 };
    let glyphs = loca_length.saturating_sub(step) / step;
    Ok(([em, 0.0, 0.0, em, 0.0, 0.0], glyphs, Kind::TrueType(Glyf { glyf, glyf_length, loca, long_offsets })))
}

/// The one integer of the operator
fn offset_of(dict: &[Entry], op: u32) -> R<i64> {
    match entry_of(dict, op) {
        Some(Some(v)) if v.len() == 1 => Ok(v[0]),
        _ => Err(Damaged),
    }
}

/// readCFF: the charstrings, the subroutines and the Font DICT of each glyph,
/// and the FontMatrix of the font
fn read_cff(cff: &[u8]) -> R<([f64; 6], usize, Kind)> {
    if cff.len() < 4 || cff[0] != 1 {
        return Err(Damaged); // Not CFF version 1
    }
    let index_at = |at: i64| -> R<Index> { Ok(read_index(cff, usize::try_from(at).map_err(|_| Damaged)?)?) };
    let names = read_index(cff, usize::from(cff[2]))?;
    let top_dicts = read_index(cff, names.end)?;
    if top_dicts.objects.len() != 2 {
        return Err(Damaged);
    }
    let strings = read_index(cff, top_dicts.end)?;
    let global = read_index(cff, strings.end)?;
    let top = read_dict(&cff[top_dicts.objects[0]..top_dicts.objects[1]])?;
    let char_strings = index_at(offset_of(&top, CHAR_STRINGS)?)?;
    let top_matrix = matrix_in(&top)?;
    let glyphs = char_strings.objects.len() - 1;
    let subrs_of = |dict: &[Entry]| -> R<Option<Index>> {
        match entry_of(dict, PRIVATE) {
            Some(Some(p)) if p.len() == 2 => Ok(read_private(cff, p[0], p[1])?.subrs),
            _ => Err(Damaged),
        }
    };
    if entry_of(&top, ROS).is_none() {
        let local = vec![subrs_of(&top)?];
        let kind = Cff { char_strings, global, local, fd_of: None, fd_matrix: Vec::new() };
        return Ok((top_matrix.unwrap_or(THOUSANDTH), glyphs, Kind::Cff(kind)));
    }
    let (mut local, mut fd_matrix) = (Vec::new(), Vec::new());
    for range in index_at(offset_of(&top, FD_ARRAY)?)?.objects.windows(2) {
        let dict = read_dict(&cff[range[0]..range[1]])?;
        local.push(subrs_of(&dict)?);
        // The glyph space of a CIDFont: the FontMatrix of the glyph's Font
        // DICT and then the Top DICT's; a CIDFont whose Top DICT has none
        // has its Font DICTs' taken as the whole ones, as readers do
        fd_matrix.push(match (matrix_in(&dict)?, top_matrix) {
            (None, None) => THOUSANDTH,
            (None, Some(top)) => top,
            (Some(own), Some(top)) => product(&own, &top),
            (Some(own), None) => own,
        });
    }
    let at = offset_of(&top, FD_SELECT)?;
    let select = block(cff, at, fd_select_length(cff, at, glyphs)?)?;
    let fd_of = fd_of(Some(select), glyphs, local.len())?;
    Ok((THOUSANDTH, glyphs, Kind::Cff(Cff { char_strings, global, local, fd_of, fd_matrix })))
}

/// cffMatrixOf: the FontMatrix of the DICT, or None when it has none
fn matrix_in(dict: &[Entry]) -> R<Option<[f64; 6]>> {
    let Some(entry) = dict.iter().find(|entry| entry.op == FONT_MATRIX) else { return Ok(None) };
    let matrix: [f64; 6] = operands(&entry.raw)?.try_into().map_err(|_| Damaged)?;
    if matrix.iter().all(|v| v.abs() <= 1000.0) { Ok(Some(matrix)) } else { Err(Damaged) }
}

/// multiplyMatrices: a, then b
fn product(a: &[f64; 6], b: &[f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// cffOperands: the operands of an entry of a DICT, integers and reals, before
/// its operator
fn operands(raw: &[u8]) -> R<Vec<f64>> {
    let mut values = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let b0 = usize::from(raw[i]);
        let value = match b0 {
            0..=21 => return Ok(values), // The operator
            28 => {
                i += 3;
                i16_at(raw, i - 2)? as f64
            }
            29 => {
                i += 5;
                f64::from((u16_at(raw, i - 4)? << 16 | u16_at(raw, i - 2)?) as u32 as i32)
            }
            30 => {
                let mut text = String::new();
                i += 1;
                'number: while i < raw.len() {
                    let byte = raw[i];
                    i += 1;
                    for nibble in [byte >> 4, byte & 0x0F] {
                        match nibble {
                            0..=9 => text.push(char::from(b'0' + nibble)),
                            0xA => text.push('.'),
                            0xB => text.push('E'),
                            0xC => text.push_str("E-"),
                            0xE => text.push('-'),
                            0xF => break 'number,
                            _ => {}
                        }
                    }
                }
                text.parse().map_err(|_| Damaged)?
            }
            32..=246 => {
                i += 1;
                b0 as f64 - 139.0
            }
            247..=250 => {
                i += 2;
                ((b0 - 247) * 256 + byte_at(raw, i - 1)? + 108) as f64
            }
            251..=254 => {
                i += 2;
                -(((b0 - 251) * 256 + byte_at(raw, i - 1)? + 108) as f64)
            }
            _ => return Err(Damaged),
        };
        values.push(value);
    }
    Ok(values)
}

/// glyphPen: the path of an outline, in whole units of the font, rounded half
/// away from zero. The font's own points are whole units; the control points
/// of a quadratic curve drawn as a cubic one are not, and move by at most half
/// a unit, 0.05% of the em, unseen at any size.
#[derive(Default)]
struct Pen {
    path: Builder,
    start: (f64, f64),
    x: f64,
    y: f64,
    /// A contour is begun and has a segment
    open: bool,
    /// A point past MAX_COORDINATE, or not finite
    out_of_range: bool,
}

impl Pen {
    fn point(&mut self, x: f64, y: f64) -> (f64, f64) {
        if !(x.abs() <= MAX_COORDINATE && y.abs() <= MAX_COORDINATE) {
            self.out_of_range = true; // NaN too
            return (0.0, 0.0);
        }
        let whole = |v: f64| {
            let n = (v.abs() + 0.5).floor();
            if v < 0.0 && n != 0.0 { -n } else { n }
        };
        (whole(x), whole(y))
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.start = (x, y);
        (self.x, self.y) = (x, y);
        self.open = false;
    }

    /// Begins the contour before its first segment, so that a contour of a
    /// moveto alone draws nothing
    fn begin(&mut self) {
        if !self.open {
            let (x, y) = self.point(self.start.0, self.start.1);
            self.path.move_to(x, y);
            self.open = true;
        }
    }

    fn line_to(&mut self, x: f64, y: f64) {
        self.begin();
        let to = self.point(x, y);
        self.path.line_to(to.0, to.1);
        (self.x, self.y) = (x, y);
    }

    fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        self.begin();
        let (first, second, to) = (self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.path.curve_to(first.0, first.1, second.0, second.1, to.0, to.1);
        (self.x, self.y) = (x, y);
    }

    /// The quadratic curve from the current point, exactly as a cubic one
    fn quad_to(&mut self, qx: f64, qy: f64, x: f64, y: f64) {
        const TWO_THIRDS: f64 = 2.0 / 3.0;
        self.curve_to(
            self.x + TWO_THIRDS * (qx - self.x),
            self.y + TWO_THIRDS * (qy - self.y),
            x + TWO_THIRDS * (qx - x),
            y + TWO_THIRDS * (qy - y),
            x,
            y,
        );
    }
}

/// glyphPoints: the points of a TrueType glyph, on the curve or off it, and
/// the last point of each contour
#[derive(Default)]
struct Points {
    points: Vec<(f64, f64, bool)>,
    ends: Vec<usize>,
}

impl Points {
    /// The contours: the points on the curve joined by lines, and by quadratic
    /// curves through the points off it, with a point on the curve halfway
    /// between two off it
    fn draw(&self, pen: &mut Pen) {
        let mut first = 0;
        for &end in &self.ends {
            if end + 1 >= first + 2 {
                contour(&self.points[first..=end], pen);
            }
            first = end + 1;
        }
    }
}

fn contour(points: &[(f64, f64, bool)], pen: &mut Pen) {
    let n = points.len();
    let (first, last) = (points[0], points[n - 1]);
    // The start, the first point after it, and the points after it, the start
    // not again
    let (start, from, steps) = if first.2 {
        ((first.0, first.1), 1, n - 1)
    } else if last.2 {
        ((last.0, last.1), 0, n - 1)
    } else {
        (((first.0 + last.0) / 2.0, (first.1 + last.1) / 2.0), 0, n)
    };
    pen.move_to(start.0, start.1);
    let mut off: Option<(f64, f64)> = None;
    for k in 0..steps {
        let (x, y, on) = points[(from + k) % n];
        match (off, on) {
            (Some((qx, qy)), true) => pen.quad_to(qx, qy, x, y),
            (None, true) => pen.line_to(x, y),
            (Some((qx, qy)), false) => pen.quad_to(qx, qy, (qx + x) / 2.0, (qy + y) / 2.0),
            (None, false) => {}
        }
        off = (!on).then_some((x, y));
    }
    // Back to the start: a curve, or the line that filling draws
    if let Some((qx, qy)) = off {
        pen.quad_to(qx, qy, start.0, start.1);
    }
}

impl Glyf {
    /// trueTypePoints: the points of the glyph, a simple or a composite one,
    /// added to the points. A composite glyph of many parts, each of many
    /// parts, 16 deep, would take time and memory that grow exponentially: the
    /// work of a glyph is bounded, as that of a charstring is.
    fn points(
        &self,
        data: &[u8],
        glyphs: usize,
        gid: usize,
        points: &mut Points,
        work: &mut usize,
        depth: usize,
    ) -> R<()> {
        *work += 1;
        if depth > MAX_PARTS_DEPTH || *work > MAX_WORK {
            return Err(Damaged);
        }
        let (start, end) = if self.long_offsets {
            (u32_at(data, self.loca + 4 * gid)?, u32_at(data, self.loca + 4 * gid + 4)?)
        } else {
            (2 * u16_at(data, self.loca + 2 * gid)?, 2 * u16_at(data, self.loca + 2 * gid + 2)?)
        };
        if start == end {
            return Ok(()); // No outline, as the space
        }
        if start > end || end > self.glyf_length || end - start < 10 {
            return Err(Damaged);
        }
        let glyph = &data[self.glyf + start..self.glyf + end];
        let contours = i16_at(glyph, 0)?;
        if contours >= 0 {
            return simple_points(glyph, contours as usize, points, work);
        }
        self.composite_points(data, glyphs, glyph, points, work, depth)
    }

    fn composite_points(
        &self,
        data: &[u8],
        glyphs: usize,
        glyph: &[u8],
        points: &mut Points,
        work: &mut usize,
        depth: usize,
    ) -> R<()> {
        let mut p = 10;
        loop {
            let (flags, component) = (u16_at(glyph, p)?, u16_at(glyph, p + 2)?);
            p += 4;
            if component >= glyphs {
                return Err(Damaged);
            }
            let xy = flags & 0x0002 != 0; // ARGS_ARE_XY_VALUES
            let (arg1, arg2);
            if flags & 0x0001 != 0 {
                // ARG_1_AND_2_ARE_WORDS
                (arg1, arg2) = if xy {
                    (i16_at(glyph, p)?, i16_at(glyph, p + 2)?)
                } else {
                    (u16_at(glyph, p)? as i64, u16_at(glyph, p + 2)? as i64)
                };
                p += 4;
            } else {
                let (a1, a2) = (byte_at(glyph, p)? as u8, byte_at(glyph, p + 1)? as u8);
                (arg1, arg2) =
                    if xy { (i64::from(a1 as i8), i64::from(a2 as i8)) } else { (i64::from(a1), i64::from(a2)) };
                p += 2;
            }
            let (mut a, mut b, mut c, mut d) = (1.0, 0.0, 0.0, 1.0);
            if flags & 0x0008 != 0 {
                // WE_HAVE_A_SCALE
                a = f2dot14(glyph, p)?;
                d = a;
                p += 2;
            } else if flags & 0x0040 != 0 {
                // WE_HAVE_AN_X_AND_Y_SCALE
                (a, d) = (f2dot14(glyph, p)?, f2dot14(glyph, p + 2)?);
                p += 4;
            } else if flags & 0x0080 != 0 {
                // WE_HAVE_A_TWO_BY_TWO
                (a, b) = (f2dot14(glyph, p)?, f2dot14(glyph, p + 2)?);
                (c, d) = (f2dot14(glyph, p + 4)?, f2dot14(glyph, p + 6)?);
                p += 8;
            }
            let mut part = Points::default();
            self.points(data, glyphs, component, &mut part, work, depth + 1)?;
            for point in &mut part.points {
                let (x, y, _) = *point;
                (point.0, point.1) = (a * x + c * y, b * x + d * y);
            }
            let (dx, dy) = if xy {
                let (dx, dy) = (arg1 as f64, arg2 as f64);
                // SCALED_COMPONENT_OFFSET, and not UNSCALED_COMPONENT_OFFSET
                if flags & 0x0800 != 0 && flags & 0x1000 == 0 { (a * dx + c * dy, b * dx + d * dy) } else { (dx, dy) }
            } else {
                // The point of the part placed on the point of the glyph
                let on = points.points.get(arg1 as usize).ok_or(Damaged)?;
                let of = part.points.get(arg2 as usize).ok_or(Damaged)?;
                (on.0 - of.0, on.1 - of.1)
            };
            let base = points.points.len();
            points.points.extend(part.points.iter().map(|&(x, y, on)| (x + dx, y + dy, on)));
            points.ends.extend(part.ends.iter().map(|end| base + end));
            if flags & 0x0020 == 0 {
                return Ok(()); // No MORE_COMPONENTS
            }
        }
    }
}

fn simple_points(glyph: &[u8], contours: usize, points: &mut Points, work: &mut usize) -> R<()> {
    let mut p = 10;
    let mut ends = Vec::with_capacity(contours);
    let mut n = 0;
    for i in 0..contours {
        let end = u16_at(glyph, p + 2 * i)?;
        if end + 1 < n || ends.last().is_some_and(|&before| end <= before) {
            return Err(Damaged);
        }
        ends.push(end);
        n = end + 1;
    }
    *work += n;
    if *work > MAX_WORK {
        return Err(Damaged);
    }
    p += 2 * contours;
    p += 2 + u16_at(glyph, p)?; // The instructions
    let mut flags: Vec<usize> = Vec::with_capacity(n);
    while flags.len() < n {
        let flag = byte_at(glyph, p)?;
        p += 1;
        flags.push(flag);
        if flag & 0x08 != 0 {
            // REPEAT_FLAG
            let repeat = byte_at(glyph, p)?;
            p += 1;
            if flags.len() + repeat > n {
                return Err(Damaged);
            }
            flags.resize(flags.len() + repeat, flag);
        }
    }
    // Each coordinate: a byte, whose sign is in the flag, the same as the one
    // before, or a word
    let mut read = |short: usize, same: usize| -> R<Vec<f64>> {
        let mut value = 0;
        flags
            .iter()
            .map(|flag| {
                if flag & short != 0 {
                    let by = byte_at(glyph, p)? as i64;
                    value += if flag & same != 0 { by } else { -by };
                    p += 1;
                } else if flag & same == 0 {
                    value += i16_at(glyph, p)?;
                    p += 2;
                }
                Ok(value as f64)
            })
            .collect()
    };
    let (xs, ys) = (read(0x02, 0x10)?, read(0x04, 0x20)?);
    let base = points.points.len();
    points.points.extend(xs.iter().zip(&ys).zip(&flags).map(|((&x, &y), flag)| (x, y, flag & 0x01 != 0)));
    points.ends.extend(ends.iter().map(|end| base + end));
    Ok(())
}

/// charString: the interpreter of the charstring of one glyph (Adobe Technical
/// Note #5177)
struct CharString<'a> {
    data: &'a [u8],
    global: &'a Index,
    local: Option<&'a Index>,
    pen: &'a mut Pen,
    stack: [f64; 48],
    sp: usize,
    storage: [f64; 32],
    stems: usize,
    width_done: bool,
    ended: bool,
    x: f64,
    y: f64,
    work: usize,
}

impl<'a> CharString<'a> {
    fn new(data: &'a [u8], cff: &'a Cff, gid: usize, pen: &'a mut Pen) -> CharString<'a> {
        let fd = cff.fd_of.as_ref().and_then(|fd_of| fd_of.get(gid)).copied().unwrap_or(0);
        CharString {
            data,
            global: &cff.global,
            local: cff.local.get(fd).and_then(Option::as_ref),
            pen,
            stack: [0.0; 48],
            sp: 0,
            storage: [0.0; 32],
            stems: 0,
            width_done: false,
            ended: false,
            x: 0.0,
            y: 0.0,
            work: 0,
        }
    }

    fn push(&mut self, value: f64) -> R<()> {
        *self.stack.get_mut(self.sp).ok_or(Damaged)? = value;
        self.sp += 1;
        Ok(())
    }

    fn pop(&mut self) -> R<f64> {
        self.sp = self.sp.checked_sub(1).ok_or(Damaged)?;
        Ok(self.stack[self.sp])
    }

    /// 1 when the first operator that clears the stack has the width of the
    /// glyph before its operands, which is not drawn, and 0 otherwise
    fn width(&mut self, extra: bool) -> usize {
        let has = !self.width_done && extra;
        self.width_done = true;
        usize::from(has)
    }

    fn move_by(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
        self.pen.move_to(self.x, self.y);
    }

    fn line_by(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
        self.pen.line_to(self.x, self.y);
    }

    fn curve_by(&mut self, d: [f64; 6]) {
        let (x1, y1) = (self.x + d[0], self.y + d[1]);
        let (x2, y2) = (x1 + d[2], y1 + d[3]);
        self.x = x2 + d[4];
        self.y = y2 + d[5];
        self.pen.curve_to(x1, y1, x2, y2, self.x, self.y);
    }

    fn need(&self, count: usize) -> R<()> {
        if self.sp < count { Err(Damaged) } else { Ok(()) }
    }

    fn run(&mut self, from: usize, to: usize, depth: usize) -> R<()> {
        self.work += to - from;
        if depth > MAX_CALLS_DEPTH || self.work > MAX_WORK {
            return Err(Damaged);
        }
        let data = &self.data[..to];
        let mut i = from;
        while i < to && !self.ended {
            let b0 = usize::from(data[i]);
            i += 1;
            match b0 {
                28 => {
                    self.push(i16_at(data, i)? as f64)?;
                    i += 2;
                }
                32..=246 => self.push(b0 as f64 - 139.0)?,
                247..=250 => {
                    self.push(((b0 - 247) * 256 + byte_at(data, i)? + 108) as f64)?;
                    i += 1;
                }
                251..=254 => {
                    self.push(-(((b0 - 251) * 256 + byte_at(data, i)? + 108) as f64))?;
                    i += 1;
                }
                255 => {
                    // A 16.16 fixed number
                    let fixed = (u16_at(data, i)? << 16 | u16_at(data, i + 2)?) as u32 as i32;
                    self.push(f64::from(fixed) / 65536.0)?;
                    i += 4;
                }
                11 => return Ok(()), // return
                _ => self.operator(b0, &mut i, data, depth)?,
            }
        }
        Ok(())
    }

    /// The operator of one byte, or of two, whose next byte is at i
    fn operator(&mut self, b0: usize, i: &mut usize, data: &[u8], depth: usize) -> R<()> {
        let s = self.stack;
        let sp = self.sp;
        let mut k = 0;
        match b0 {
            // hstem, vstem, hstemhm, vstemhm; hintmask and cntrmask, with the
            // vstem hints before them, given with no operator
            1 | 3 | 18 | 23 | 19 | 20 => {
                self.width(sp % 2 == 1);
                self.stems += sp / 2;
                if b0 == 19 || b0 == 20 {
                    *i += self.stems.div_ceil(8);
                    if *i > data.len() {
                        return Err(Damaged);
                    }
                }
            }
            21 => {
                // rmoveto
                k = self.width(sp > 2);
                self.need(k + 2)?;
                self.move_by(s[k], s[k + 1]);
            }
            22 | 4 => {
                // hmoveto, vmoveto
                k = self.width(sp > 1);
                self.need(k + 1)?;
                if b0 == 22 { self.move_by(s[k], 0.0) } else { self.move_by(0.0, s[k]) }
            }
            5 => {
                // rlineto
                while k + 1 < sp {
                    self.line_by(s[k], s[k + 1]);
                    k += 2;
                }
            }
            6 | 7 => {
                // hlineto, vlineto
                for (k, &by) in s[..sp].iter().enumerate() {
                    if (k % 2 == 0) == (b0 == 6) { self.line_by(by, 0.0) } else { self.line_by(0.0, by) }
                }
            }
            8 | 24 => {
                // rrcurveto, rcurveline
                let line = if b0 == 24 { 2 } else { 0 };
                while k + 5 + line < sp {
                    self.curve_by([s[k], s[k + 1], s[k + 2], s[k + 3], s[k + 4], s[k + 5]]);
                    k += 6;
                }
                if b0 == 24 {
                    self.need(k + 2)?;
                    self.line_by(s[k], s[k + 1]);
                }
            }
            25 => {
                // rlinecurve
                while k + 7 < sp {
                    self.line_by(s[k], s[k + 1]);
                    k += 2;
                }
                self.need(k + 6)?;
                self.curve_by([s[k], s[k + 1], s[k + 2], s[k + 3], s[k + 4], s[k + 5]]);
            }
            26 | 27 => {
                // vvcurveto, hhcurveto
                let mut across = 0.0;
                if sp % 2 == 1 {
                    across = s[0];
                    k = 1;
                }
                while k + 3 < sp {
                    self.curve_by(if b0 == 26 {
                        [across, s[k], s[k + 1], s[k + 2], 0.0, s[k + 3]]
                    } else {
                        [s[k], across, s[k + 1], s[k + 2], s[k + 3], 0.0]
                    });
                    across = 0.0;
                    k += 4;
                }
            }
            30 | 31 => {
                // vhcurveto, hvcurveto
                let mut horizontal = b0 == 31;
                while k + 3 < sp {
                    let last = if sp - k == 5 { s[k + 4] } else { 0.0 };
                    self.curve_by(if horizontal {
                        [s[k], 0.0, s[k + 1], s[k + 2], last, s[k + 3]]
                    } else {
                        [0.0, s[k], s[k + 1], s[k + 2], s[k + 3], last]
                    });
                    horizontal = !horizontal;
                    k += 4;
                }
            }
            10 | 29 => {
                // callsubr, callgsubr
                let subrs = if b0 == 29 { self.global } else { self.local.ok_or(Damaged)? };
                let count = subrs.objects.len() - 1;
                // Compared as a number before it is made an integer, as put and get
                let n = self.pop()? + bias(count) as f64;
                if !(n >= 0.0 && n < count as f64) {
                    return Err(Damaged); // NaN too
                }
                let n = n as usize;
                return self.run(subrs.objects[n], subrs.objects[n + 1], depth + 1);
            }
            14 => {
                // endchar, or, with four operands, an accented letter of the
                // seac operator, which is not drawn
                let w = self.width(sp == 1 || sp == 5);
                if sp - w >= 4 {
                    return Err(Damaged);
                }
                self.ended = true;
            }
            12 => {
                let b1 = byte_at(data, *i)?;
                *i += 1;
                return self.escaped(b1);
            }
            _ => return Err(Damaged), // A reserved operator
        }
        self.sp = 0;
        Ok(())
    }

    /// The operators of two bytes: the flex curves and the arithmetic
    fn escaped(&mut self, b1: usize) -> R<()> {
        let s = self.stack;
        match b1 {
            35 => {
                // flex
                self.need(13)?;
                self.curve_by([s[0], s[1], s[2], s[3], s[4], s[5]]);
                self.curve_by([s[6], s[7], s[8], s[9], s[10], s[11]]);
            }
            34 => {
                // hflex
                self.need(7)?;
                let start = self.y;
                self.curve_by([s[0], 0.0, s[1], s[2], s[3], 0.0]);
                self.curve_by([s[4], 0.0, s[5], start - self.y, s[6], 0.0]);
            }
            36 => {
                // hflex1
                self.need(9)?;
                let start = self.y;
                self.curve_by([s[0], s[1], s[2], s[3], s[4], 0.0]);
                self.curve_by([s[5], 0.0, s[6], s[7], s[8], start - (self.y + s[7])]);
            }
            37 => {
                // flex1
                self.need(11)?;
                let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                self.curve_by([s[0], s[1], s[2], s[3], s[4], s[5]]);
                self.curve_by(if dx.abs() > dy.abs() {
                    [s[6], s[7], s[8], s[9], s[10], -dy]
                } else {
                    [s[6], s[7], s[8], s[9], -dx, s[10]]
                });
            }
            3 | 4 | 10 | 11 | 12 | 15 | 24 => {
                // and, or, add, sub, div, eq, mul
                let b = self.pop()?;
                let a = self.pop()?;
                let truth = |v: bool| f64::from(u8::from(v));
                return self.push(match b1 {
                    3 => truth(a != 0.0 && b != 0.0),
                    4 => truth(a != 0.0 || b != 0.0),
                    10 => a + b,
                    11 => a - b,
                    12 if b == 0.0 => return Err(Damaged),
                    12 => a / b,
                    15 => truth(a == b),
                    _ => a * b,
                });
            }
            5 | 9 | 14 | 26 => {
                // not, abs, neg, sqrt
                let a = self.pop()?;
                return self.push(match b1 {
                    5 => f64::from(u8::from(a == 0.0)),
                    9 => a.abs(),
                    14 => -a,
                    _ => a.abs().sqrt(),
                });
            }
            18 => return self.pop().map(|_| ()), // drop
            20 => {
                // put: the value, then the index on top of it, compared as a
                // number before it is made an integer, as index
                let index = self.pop()?;
                let value = self.pop()?;
                if !(index >= 0.0 && index < self.storage.len() as f64) {
                    return Err(Damaged); // NaN too
                }
                self.storage[index as usize] = value;
                return Ok(());
            }
            21 => {
                // get
                let index = self.pop()?;
                if !(index >= 0.0 && index < self.storage.len() as f64) {
                    return Err(Damaged); // NaN too
                }
                return self.push(self.storage[index as usize]);
            }
            22 => {
                // ifelse
                let v2 = self.pop()?;
                let v1 = self.pop()?;
                let s2 = self.pop()?;
                let s1 = self.pop()?;
                return self.push(if v1 <= v2 { s1 } else { s2 });
            }
            23 => return self.push(0.5), // random, the same number in every port
            27 => {
                // dup
                let a = self.pop()?;
                self.push(a)?;
                return self.push(a);
            }
            28 => {
                // exch
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(b)?;
                return self.push(a);
            }
            29 => {
                // index
                let v = self.pop()?;
                if v.is_nan() || self.sp == 0 || v >= self.sp as f64 {
                    return Err(Damaged);
                }
                let index = if v > 0.0 { v as usize } else { 0 };
                return self.push(s[self.sp - 1 - index]);
            }
            30 => {
                // roll
                let j = self.pop()?;
                let n = self.pop()?;
                if !(n >= 1.0 && n <= self.sp as f64 && j.abs() <= 1e9) {
                    return Err(Damaged);
                }
                let n = n as usize;
                let by = (j as i64).rem_euclid(n as i64) as usize;
                self.stack[self.sp - n..self.sp].rotate_right(by);
                return Ok(());
            }
            // dotsection, deprecated, and the reserved ones: no drawing
            _ => {}
        }
        self.sp = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::Font;

    fn read(path: &str) -> Arc<[u8]> {
        std::fs::read(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap().into()
    }

    /// The font and its outlines
    fn open(path: &str) -> (Font, GlyphOutline) {
        let font = Font::new(&[], read(path), 0).unwrap();
        let program = font.program.borrow();
        let outlines = program.outlines().unwrap();
        let (from, to) = (outlines.from, outlines.to);
        let copy = GlyphOutline::new(&outlines.data, from, to, matches!(outlines.kind, Kind::Cff(_))).unwrap();
        drop(program);
        (font, copy)
    }

    fn glyph(font: &Font, c: char) -> usize {
        font.glyph_of(c as u32) as usize
    }

    fn count(path: &[PathOp], cmd: char) -> usize {
        path.iter().filter(|op| op.cmd == cmd).count()
    }

    const PLEX: &str = "fonts/IBMPlexSans/IBMPlexSans-Regular.otf";
    const TRUE_TYPE: &str = "testdata/fonts/SourceSerif4/SourceSerif4-Regular.ttf";

    #[test]
    fn true_type_outlines_are_cubic_curves_and_composites_have_their_parts() {
        let (font, outline) = open(TRUE_TYPE);
        assert!((outline.matrix_of(1)[0] - 1.0 / font.units_per_em).abs() < 1e-12);
        let of = |c| outline.outline(glyph(&font, c)).unwrap();
        // O: two contours of quadratic curves, drawn as cubic ones
        let o = of('O');
        assert!(count(&o, 'M') == 2 && count(&o, 'C') > 8, "{} contours", count(&o, 'M'));
        // Aacute, a composite glyph: the contours of A and of the acute
        let key = |path: &[PathOp]| path.iter().map(|op| (op.cmd, op.x as i64, op.y as i64)).collect::<Vec<_>>();
        let (a, both) = (key(&of('A')), key(&of('\u{C1}')));
        assert!(both.len() > a.len() && (both.starts_with(&a) || both.ends_with(&a)));
        assert!(of(' ').is_empty());
        assert!(outline.outline(1 << 20).is_none());
    }

    #[test]
    fn cff_outlines_have_their_subroutines_and_matrix() {
        let (font, outline) = open(PLEX);
        assert!((outline.matrix_of(1)[0] - 0.001).abs() < 1e-12);
        let o = outline.outline(glyph(&font, 'O')).unwrap();
        let low = o.iter().map(|op| op.y).fold(0.0, f64::min);
        let high = o.iter().map(|op| op.y).fold(0.0, f64::max);
        assert!(count(&o, 'M') == 2 && low < 0.0 && high > 600.0, "{low} to {high}");
        assert!(outline.outline(glyph(&font, ' ')).unwrap().is_empty());
        // Cascadia Mono has 2,048 units to the em, in its FontMatrix
        let (font, outline) = open("fonts/CascadiaMono/CascadiaMono-Regular.otf");
        assert!((outline.matrix_of(1)[0] - 1.0 / 2048.0).abs() < 1e-8);
        assert!(outline.outline(glyph(&font, 'O')).unwrap().iter().any(|op| op.y > 1300.0));
    }

    /// The outlines of the TrueType font with the glyphs given made the bytes
    /// given, written after its glyf table
    fn with_glyphs(base: &GlyphOutline, glyphs: &[(usize, Vec<u8>)]) -> GlyphOutline {
        let Kind::TrueType(glyf) = &base.kind else { panic!("no TrueType font") };
        let mut data = base.data.to_vec();
        // Long offsets, after all the rest
        while !(data.len() - glyf.glyf).is_multiple_of(4) {
            data.push(0);
        }
        let mut offsets: Vec<usize> = (0..=base.glyphs)
            .map(|gid| {
                if glyf.long_offsets {
                    u32_at(&base.data, glyf.loca + 4 * gid).unwrap_or(0)
                } else {
                    2 * u16_at(&base.data, glyf.loca + 2 * gid).unwrap_or(0)
                }
            })
            .collect();
        for (gid, bytes) in glyphs {
            // The glyph after is not one of those given, so its start is kept
            (offsets[*gid], offsets[*gid + 1]) = (data.len() - glyf.glyf, data.len() - glyf.glyf + bytes.len());
            data.extend(bytes);
        }
        let glyf_length = data.len() - glyf.glyf;
        let loca = data.len();
        data.extend(offsets.iter().flat_map(|&offset| (offset as u32).to_be_bytes()));
        let kind = Kind::TrueType(Glyf { glyf: glyf.glyf, glyf_length, loca, long_offsets: true });
        GlyphOutline { from: 0, to: data.len(), data: data.into(), matrix: base.matrix, glyphs: base.glyphs, kind }
    }

    /// A composite glyph of four times the part, each at 0 0
    fn composite(part: usize) -> Vec<u8> {
        let mut glyph = vec![0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0]; // -1 contours, the box
        for more in [true, true, true, false] {
            // ARGS_ARE_XY_VALUES, the arguments bytes, and MORE_COMPONENTS
            glyph.extend([0, 0x02 | if more { 0x20 } else { 0 }, (part >> 8) as u8, part as u8, 0, 0]);
        }
        glyph
    }

    #[test]
    fn a_composite_glyph_of_many_parts_is_refused_quickly() {
        let (font, base) = open(TRUE_TYPE);
        // Every other glyph of the last 40, so that the glyph after each keeps
        // its start, and none is the O
        let first = base.glyphs - 40;
        let mut below = glyph(&font, 'O');
        let mut glyphs = Vec::new();
        for level in 0..16 {
            glyphs.push((first + 2 * level, composite(below)));
            below = first + 2 * level;
        }
        let outline = with_glyphs(&base, &glyphs);
        // Two levels are drawn, as a font may have them
        assert_eq!(outline.outline(first + 2).map(|path| count(&path, 'M')), Some(32));
        let start = std::time::Instant::now();
        assert!(outline.outline(below).is_none());
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    }

    /// The outline of glyph 1 of IBM Plex Sans with its charstring made the
    /// bytes given
    fn with_char_string(char_string: &[u8]) -> Option<Vec<PathOp>> {
        let (_, mut outline) = open(PLEX);
        let mut data = outline.data[outline.from..outline.to].to_vec();
        let start = data.len();
        data.extend(char_string);
        (outline.from, outline.to) = (0, data.len());
        outline.data = data.into();
        let Kind::Cff(cff) = &mut outline.kind else { panic!("no CFF font") };
        (cff.char_strings.objects[1], cff.char_strings.objects[2]) = (start, outline.to);
        outline.outline(1)
    }

    #[test]
    fn a_cff_glyph_of_a_point_far_out_is_refused() {
        // 0 0 rmoveto 0 1 rlineto endchar
        assert!(with_char_string(&[0x8B, 0x8B, 0x15, 0x8B, 0x8C, 0x05, 0x0E]).is_some_and(|path| path.len() == 2));
        // 32767 dup mul dup mul 0 rmoveto 0 1 rlineto endchar
        let far =
            [0x1C, 0x7F, 0xFF, 0x0C, 0x1B, 0x0C, 0x18, 0x0C, 0x1B, 0x0C, 0x18, 0x8B, 0x15, 0x8B, 0x8C, 0x05, 0x0E];
        assert!(with_char_string(&far).is_none());
    }

    #[test]
    fn a_cff_operand_too_large_or_not_an_integer_is_refused() {
        let refused = |name: &str, parts: &[&[u8]]| assert!(with_char_string(&parts.concat()).is_none(), "{name}");
        let end: &[u8] = &[0x8B, 0x8B, 0x15, 0x0E]; // 0 0 rmoveto endchar
        // 2^31 as 32767 1 add 65536 mul, with 65536 as 32767 2 mul 2 add
        let big: &[u8] =
            &[0x1C, 0x7F, 0xFF, 0x8C, 0x0C, 0x0A, 0x1C, 0x7F, 0xFF, 0x8D, 0x0C, 0x18, 0x8D, 0x0C, 0x0A, 0x0C, 0x18];
        refused("roll", &[&[0x8C, 0x8D, 0x8E, 0x8E], big, &[0x0C, 0x1E], end]);
        refused("index", &[&[0x8C], big, &[0x0C, 0x1D], end]);
        refused("index of an empty stack", &[&[0x8A, 0x0C, 0x1D, 0x0E]]); // -1 index endchar
        refused("put", &[&[0x8C], big, &[0x0C, 0x14], end]);
        refused("get", &[big, &[0x0C, 0x15], end]);
        let minus_half: &[u8] = &[0xFF, 0xFF, 0xFF, 0x80, 0x00]; // -0.5 in 16.16
        refused("put -0.5", &[&[0x8C], minus_half, &[0x0C, 0x14], end]);
        refused("get -0.5", &[&[0x8B, 0x8B, 0x15], minus_half, &[0x0C, 0x15, 0x0C, 0x12, 0x0E]]);
        // NaN as 32767, dup mul seven times (inf), dup sub
        let nan = [&[0x1C, 0x7F, 0xFF][..], &[0x0C, 0x1B, 0x0C, 0x18].repeat(7), &[0x0C, 0x1B, 0x0C, 0x0B]].concat();
        refused("callsubr NaN", &[&nan, &[0x0A], end]);
        refused("callgsubr NaN", &[&nan, &[0x1D], end]);
        // The bias of the 256 local subroutines less 0.5: subroutine 0 gives 4
        // numbers
        refused("callsubr -107.5", &[&[0x8B, 0x8B, 0x15, 0xFF, 0xFF, 0x94, 0x80, 0x00, 0x0A, 0x05, 0x0E]]);
    }
}
