//! What an element draws as pixels, for the filter that blurs it. A PDF has no
//! blur, so what is blurred is a picture; what is not is drawn as it always is.
//!
//! The numbers are those of Go's svgraster.go, each operation in its order, and
//! the pixels the same, byte for byte.

use crate::characters::{is_ignorable, is_joiner_or_rlm};
use crate::font::{Font, FontId};
use crate::glyph_outline::GlyphOutline;
use crate::image::{Deflater, ImageData, image_level};
use crate::page::MITER_JOIN;
use crate::svg_filter::{Kind, LINEARIZED, Plane, from_linear};
use crate::svg_filter_draw::Bounds;
use crate::svg_gradient::{GradientFill, SPREAD_PAD, SPREAD_REFLECT, finite_inverse, max, min};
use crate::svg_image::{
    Builder, Clip, IDENTITY, Matrix, NONE, SvgPath, SvgText, TextRun, dash_phase, multiply, run_clips, runes_of,
    stroke_reach,
};
use crate::svg_path_data::{PathOp, new_path_op};
use crate::svg_pattern::{Mean, PatternFill};
use crate::svg_picture::Picture;
use crate::svg_recolor::Recolorings;
use crate::svg_text_path::{Letter, clusters, cubic_at, distance};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The whole of a channel or of a coverage in the pixels
const ONE: u32 = 65535;

/// The most that is done for the filters of an image, about the pixels of all
/// their planes and the edges that cross the rows of these: natively some
/// seconds, and in WebAssembly a tenth of it, as of the operations
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_FILTER_WORK: i64 = 1000000000;
#[cfg(target_arch = "wasm32")]
pub(crate) const MAX_FILTER_WORK: i64 = 100000000;

/// The pixels of what a filter blurs: their alpha, or their alpha and, times
/// it, their red, green and blue
pub(crate) struct Pixels {
    channels: Vec<Vec<u16>>,
}

/// The outlines of the glyphs, in the units of their fonts
type Glyphs = HashMap<(FontId, usize), Rc<Vec<PathOp>>>;

type Point = [f64; 2];

/// The pixels an element is drawn as, for one layer of its filter
pub(crate) struct Raster<'a> {
    pub(crate) fonts: &'a [Font],
    pub(crate) width: usize,
    pub(crate) height: usize,
    /// From the space of the image to the pixels
    pub(crate) matrix: Matrix,
    /// Of a length by it, on average
    pub(crate) scale: f64,
    /// Pixels in a unit of the space of the filter
    pub(crate) unit: [f64; 2],
    /// The clip paths the element is in, which clip what the filter draws
    pub(crate) outer_clips: usize,
    /// What has been done for the filters of the image
    pub(crate) work: i64,
    /// What the filters of the image recolored
    pub(crate) recolorings: Recolorings,
    clips: HashMap<*const RefCell<SvgPath>, Rc<Vec<u16>>>,
    glyphs: Glyphs,
    drawn: HashMap<(*const Plane, bool), Rc<Pixels>>,
    /// A picture is drawn in colors, which are not read
    pub(crate) unread: bool,
    /// The image has more to draw than MAX_FILTER_WORK
    pub(crate) spent: bool,
}

/// The product of two fractions of ONE
fn times(a: u32, b: u32) -> u32 {
    (a * b + ONE / 2) / ONE
}

/// The fraction, from 0 to 1, as one of ONE
fn fixed(value: f64) -> u32 {
    (max(0.0, min(1.0, value)) * f64::from(ONE) + 0.5).floor() as u32
}

/// The color and the alpha of each pixel
enum Paint {
    Solid(u32, i64),
    Gradient(Box<GradientPaint>),
    Picture { alpha: u32, samples: Vec<u8>, width: usize, height: usize, inverse: Matrix },
}

/// How many colors a gradient is drawn in here
const GRADIENT_STEPS: usize = 1024;

struct GradientPaint {
    alphas: Vec<u32>,
    colors: Vec<i64>,
    /// The gradient from 0 to 1, without its copies
    coords: Vec<f64>,
    inverse: Matrix,
    radial: bool,
    spread: u8,
}

impl Paint {
    fn solid(color: i64, alpha: f64) -> Self {
        Paint::Solid(fixed(alpha), color)
    }

    /// The alpha and the color, not times the alpha, of a pixel
    fn at(&self, px: usize, py: usize) -> (u32, i64) {
        let from = |inverse: &Matrix| {
            let (dx, dy) = (px as f64 + 0.5, py as f64 + 0.5);
            (inverse[0] * dx + inverse[2] * dy + inverse[4], inverse[1] * dx + inverse[3] * dy + inverse[5])
        };
        match self {
            &Paint::Solid(alpha, color) => (alpha, color),
            Paint::Gradient(gradient) => {
                let (x, y) = from(&gradient.inverse);
                gradient.at(x, y)
            }
            Paint::Picture { alpha, samples, width, height, inverse } => {
                let (x, y) = from(inverse);
                let part = |v: f64, size: usize| max(0.0, min((size - 1) as f64, (v * size as f64).floor())) as usize;
                let (column, row) = (part(x, *width), part(y, *height));
                (times(*alpha, u32::from(samples[row * width + column]) * 257), 0)
            }
        }
    }
}

impl GradientPaint {
    fn at(&self, x: f64, y: f64) -> (u32, i64) {
        let c = &self.coords;
        let mut t = if self.radial {
            let Some(t) = radial_at(c, x, y) else { return (0, 0) };
            t
        } else {
            let (dx, dy) = (c[2] - c[0], c[3] - c[1]);
            ((x - c[0]) * dx + (y - c[1]) * dy) / (dx * dx + dy * dy)
        };
        if !t.is_finite() {
            return (0, 0);
        }
        if self.spread != SPREAD_PAD {
            t -= (t / 2.0).floor() * 2.0;
            if t > 1.0 {
                if self.spread == SPREAD_REFLECT { t = 2.0 - t } else { t -= 1.0 }
            }
        }
        let i = (max(0.0, min(1.0, t)) * GRADIENT_STEPS as f64 + 0.5).floor() as usize;
        (self.alphas[i], self.colors[i])
    }
}

/// Where the point is in a radial gradient, from the first of its circles, 0,
/// to the last, 1: the farthest circle it is on, or None for none
fn radial_at(c: &[f64], x: f64, y: f64) -> Option<f64> {
    let (dx, dy, dr) = (c[3] - c[0], c[4] - c[1], c[5] - c[2]);
    let (px, py, r) = (x - c[0], y - c[1], c[2]);
    // |p - t d| = r + t dr
    let qa = dx * dx + dy * dy - dr * dr;
    let qb = px * dx + py * dy + r * dr;
    let qc = px * px + py * py - r * r;
    if qa == 0.0 {
        if qb == 0.0 {
            return None;
        }
        let t = qc / (2.0 * qb);
        return (r + t * dr >= 0.0).then_some(t);
    }
    let root = qb * qb - qa * qc;
    if root < 0.0 {
        return None;
    }
    let root = root.sqrt();
    let (mut low, mut high) = ((qb - root) / qa, (qb + root) / qa);
    if low > high {
        (low, high) = (high, low);
    }
    if r + high * dr >= 0.0 {
        return Some(high);
    }
    (r + low * dr >= 0.0).then_some(low)
}

/// How many pixels across and down the mean of a tile is taken of
const MEAN_SIZE: usize = 32;

/// A subpath as points
struct Subpath {
    points: Vec<Point>,
    /// The point is one of the path, not one between those of a curve
    corner: Vec<bool>,
    closed: bool,
}

/// What a path is stroked with, in the space of the image
struct Pen {
    width: f64,
    line_cap: i64,
    line_join: i64,
    miter_limit: f64,
    dashes: Vec<f64>,
    phase: f64,
}

const ROUND: i64 = 1;
const SQUARE_CAP: i64 = 2;

/// How many rows of a pixel its coverage is measured in
const ROWS: usize = 4;
/// The farthest point of what is drawn here, in pixels
const MAX_COORDINATE: f64 = 1e9;

/// A side of a polygon, from its top to its bottom
#[derive(Clone, Copy)]
struct Edge {
    /// The rows it crosses, the last not
    from: usize,
    to: usize,
    x: f64,
    step: f64,
    winding: i64,
}

/// How much of each pixel something covers, in the box of pixels it is in
struct Cover {
    cover: Vec<u16>,
    left: usize,
    top: usize,
    width: usize,
}

impl<'a> Raster<'a> {
    pub(crate) fn new(fonts: &'a [Font], width: usize, height: usize, matrix: Matrix, scale: f64) -> Raster<'a> {
        Raster {
            fonts,
            width,
            height,
            matrix,
            scale,
            unit: [0.0; 2],
            outer_clips: 0,
            work: 0,
            recolorings: Recolorings::default(),
            clips: HashMap::new(),
            glyphs: HashMap::new(),
            drawn: HashMap::new(),
            unread: false,
            spent: false,
        }
    }

    /// Counts the work, and tells whether it can be done
    fn spend(&mut self, work: usize) -> bool {
        self.work = self.work.saturating_add(work as i64);
        if self.work > MAX_FILTER_WORK {
            self.spent = true;
        }
        !self.spent
    }

    /// An empty plane, of its alpha or in colors
    fn new_pixels(&mut self, colored: bool) -> Pixels {
        let count = if colored { 4 } else { 1 };
        let mut size = self.width * self.height;
        if !self.spend(size * count) {
            size = 0;
        }
        Pixels { channels: vec![vec![0; size]; count] }
    }

    /// Draws the paths in the plane, over what is in it
    fn draw(&mut self, plane: &mut Pixels, paths: &[Clip]) {
        for path in paths {
            if self.spent {
                return;
            }
            let path = path.borrow();
            if !path.is_chosen() {
                continue;
            }
            if path.group.is_some() {
                self.draw_group(plane, &path);
            } else if let Some(text) = &path.text {
                self.draw_text(plane, &text.borrow(), &path.clips);
            } else if let Some(picture) = &path.picture {
                self.draw_picture(plane, &path, picture);
            } else {
                self.draw_path(plane, &path);
            }
        }
    }

    /// Draws a group, faded by its opacity and its mask. A filter in what a
    /// filter blurs is left out.
    fn draw_group(&mut self, plane: &mut Pixels, path: &SvgPath) {
        let Some(of) = &path.group else { return };
        let mut group = self.new_pixels(plane.channels.len() > 1);
        let steps = path.filter.as_ref().map_or(&[][..], |filter| &filter.recolor);
        let paths = self.recolorings.paths(steps, &of.paths, &mut self.work);
        self.draw(&mut group, &paths);
        let mut mask = None;
        if let Some(paths) = &of.mask {
            let mut pixels = self.new_pixels(!of.mask_alpha);
            // The paths of a mask have its clip paths alone
            let outer = std::mem::take(&mut self.outer_clips);
            self.draw(&mut pixels, paths);
            self.outer_clips = outer;
            mask = Some(pixels);
        }
        if self.spent {
            return;
        }
        let opacity = fixed(of.opacity);
        for i in 0..group.channels[0].len() {
            let alpha = u32::from(group.channels[0][i]);
            if alpha == 0 {
                continue;
            }
            let mut fade = opacity;
            if let Some(mask) = &mask {
                let channel = |k: usize| u32::from(mask.channels[k][i]);
                let by = if of.mask_alpha {
                    channel(0)
                } else {
                    // The luminosity, on black
                    (30 * channel(1) + 59 * channel(2) + 11 * channel(3) + 50) / 100
                };
                fade = times(fade, by);
            }
            let rest = ONE - times(alpha, fade);
            for (channel, over) in plane.channels.iter_mut().zip(&group.channels) {
                channel[i] = ONE.min(times(channel[i].into(), rest) + times(over[i].into(), fade)) as u16;
            }
        }
    }

    /// Draws the fill and the stroke of a path
    fn draw_path(&mut self, plane: &mut Pixels, path: &SvgPath) {
        for pass in 0..2 {
            if (pass == 0) != path.stroke_first {
                if path.fill == NONE {
                    continue;
                }
                let gradient = path.gradient.as_ref();
                let paint = self.paint_of(path.fill, path.fill_alpha, gradient, path.pattern.as_ref());
                let polygons = self.polygons(&path.operations, &IDENTITY);
                self.fill(plane, &polygons, path.even_odd, &path.clips, &paint);
            } else if path.stroke != NONE {
                let gradient = path.stroke_gradient.as_ref();
                let paint = self.paint_of(path.stroke, path.stroke_alpha, gradient, path.stroke_pattern.as_ref());
                let dashes = path.dash_array.clone().unwrap_or_default();
                let pen = Pen {
                    width: path.stroke_width,
                    line_cap: path.line_cap,
                    line_join: path.line_join,
                    miter_limit: path.miter_limit,
                    phase: if dashes.is_empty() { 0.0 } else { dash_phase(path) },
                    dashes,
                };
                let polygons = self.strokes(&path.operations, &IDENTITY, &pen);
                self.fill(plane, &polygons, false, &path.clips, &paint);
            }
        }
    }

    /// The paint of a fill or a stroke: its color, its gradient, or the mean of
    /// what its pattern draws
    fn paint_of(
        &mut self,
        color: i64,
        alpha: f64,
        gradient: Option<&GradientFill>,
        pattern: Option<&PatternFill>,
    ) -> Paint {
        if let Some(pattern) = pattern {
            let (mean, mean_alpha) = self.mean_of(pattern);
            return Paint::solid(mean, alpha * mean_alpha);
        }
        match gradient {
            Some(gradient) => self.gradient_paint(gradient, alpha),
            None => Paint::solid(color, alpha),
        }
    }

    /// The mean color of what a tile draws, and its alpha
    fn mean_of(&mut self, fill: &PatternFill) -> (i64, f64) {
        if let Some(mean) = fill.mean.get() {
            self.unread |= mean.unread;
            return (mean.color, mean.alpha);
        }
        fill.mean.set(Some(Mean::default()));
        let cell = fill.cell;
        let t = fill.tile.matrix.get();
        let size = MEAN_SIZE as f64;
        let (across, down) = (t[0] * cell[2] / size, t[3] * cell[3] / size);
        if !(across > 0.0 && down > 0.0) {
            return (0, 0.0);
        }
        let matrix =
            [1.0 / across, 0.0, 0.0, 1.0 / down, -(t[0] * cell[0] + t[4]) / across, -(t[3] * cell[1] + t[5]) / down];
        let mut part = Raster::new(self.fonts, MEAN_SIZE, MEAN_SIZE, matrix, (matrix[0] * matrix[3]).sqrt());
        part.work = self.work;
        part.glyphs = std::mem::take(&mut self.glyphs);
        part.recolorings = std::mem::take(&mut self.recolorings);
        let mut plane = part.new_pixels(true);
        part.draw(&mut plane, &fill.tile.paths);
        self.work = part.work;
        self.glyphs = part.glyphs;
        self.recolorings = part.recolorings;
        self.spent |= part.spent;
        self.unread |= part.unread;
        let mut mean = Mean { unread: part.unread, ..Mean::default() };
        fill.mean.set(Some(mean));
        if part.spent {
            return (0, 0.0);
        }
        let sums: Vec<i64> = plane.channels.iter().map(|channel| channel.iter().map(|&v| i64::from(v)).sum()).collect();
        if sums[0] > 0 {
            mean.color = sums[1..].iter().fold(0, |color, sum| (color << 8) | ((sum * 255 + sums[0] / 2) / sums[0]));
            mean.alpha = sums[0] as f64 / (size * size * f64::from(ONE));
            fill.mean.set(Some(mean));
        }
        (mean.color, mean.alpha)
    }

    /// The paint of a gradient
    fn gradient_paint(&self, fill: &GradientFill, alpha: f64) -> Paint {
        let (Some(ramp), Some(inverse)) = (&fill.ramp, finite_inverse(&multiply(&self.matrix, &fill.matrix))) else {
            return Paint::solid(0, 0.0);
        };
        let stops = &ramp.stops;
        let mut paint = GradientPaint {
            alphas: Vec::with_capacity(GRADIENT_STEPS + 1),
            colors: Vec::with_capacity(GRADIENT_STEPS + 1),
            coords: ramp.coords.clone(),
            inverse,
            radial: ramp.radial,
            spread: ramp.spread,
        };
        let mut next = 0; // The first stop after the step
        for i in 0..=GRADIENT_STEPS {
            let t = i as f64 / GRADIENT_STEPS as f64;
            while next < stops.len() && stops[next].offset <= t {
                next += 1;
            }
            let (a, b) = (&stops[next.saturating_sub(1)], &stops[next.min(stops.len() - 1)]);
            let part = if b.offset > a.offset { (t - a.offset) / (b.offset - a.offset) } else { 0.0 };
            let mix = |from: f64, to: f64| from + part * (to - from);
            paint.alphas.push(fixed(alpha * mix(a.opacity, b.opacity)));
            paint.colors.push([16, 8, 0].iter().fold(0, |color, shift| {
                let value = mix((a.color >> shift & 0xFF) as f64, (b.color >> shift & 0xFF) as f64);
                color << 8 | (value + 0.5).floor() as i64
            }));
        }
        Paint::Gradient(Box::new(paint))
    }

    /// Draws the picture of an image element. Its colors are not read, only its
    /// alpha.
    fn draw_picture(&mut self, plane: &mut Pixels, path: &SvgPath, picture: &Picture) {
        if plane.channels.len() > 1 {
            self.unread = true;
            return;
        }
        let mut paint = Paint::solid(0, path.fill_alpha);
        let image = &picture.data.image;
        if let Some(alpha) = &image.alpha {
            let (width, height) = (image.pixel_width as usize, image.pixel_height as usize);
            if !self.spend(width * height) {
                return;
            }
            let samples = crate::inflate::zlib_inflate(alpha, width * height, &String::new);
            let (Ok(samples), Some(inverse)) = (samples, finite_inverse(&multiply(&self.matrix, &picture.matrix)))
            else {
                return;
            };
            if samples.len() != width * height || samples.is_empty() {
                return;
            }
            paint = Paint::Picture { alpha: fixed(path.fill_alpha), samples, width, height, inverse };
        }
        let polygons = self.polygons(&path.operations, &IDENTITY);
        self.fill(plane, &polygons, false, &path.clips, &paint);
    }

    /// Draws the glyphs of a text, as their outlines
    fn draw_text(&mut self, plane: &mut Pixels, text: &SvgText, clips: &[Clip]) {
        let m = &text.matrix;
        let scale = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
        for run in &text.runs {
            if !run_clips(run) {
                continue;
            }
            for pass in 0..2 {
                if (pass == 0) != run.stroke_first {
                    if run.fill == NONE {
                        continue;
                    }
                    let (mut color, mut alpha, mut gradient) = (run.fill, run.fill_alpha, None);
                    if let Some(of) = &run.fill_gradient {
                        (color, alpha, gradient) = text.gradient(self.fonts, of, color, alpha, 0.0, &mut 0);
                    }
                    let paint = self.paint_of(color, alpha, gradient.as_ref(), run.fill_pattern.as_ref());
                    self.fill_glyphs(plane, text, run, None, clips, &paint);
                } else if run.stroke != NONE {
                    let pen = Pen {
                        width: run.stroke_width * scale,
                        line_cap: 0,
                        line_join: run.line_join,
                        miter_limit: run.miter_limit,
                        dashes: Vec::new(),
                        phase: 0.0,
                    };
                    let (mut color, mut alpha, mut gradient) = (run.stroke, run.stroke_alpha, None);
                    if let Some(of) = &run.stroke_gradient {
                        let reach = stroke_reach(run.stroke_width, run.miter_limit);
                        (color, alpha, gradient) = text.gradient(self.fonts, of, color, alpha, reach, &mut 0);
                    }
                    let paint = self.paint_of(color, alpha, gradient.as_ref(), run.stroke_pattern.as_ref());
                    self.fill_glyphs(plane, text, run, Some(&pen), clips, &paint);
                }
            }
        }
    }

    /// Fills the glyphs of a run, or strokes them with the pen: each from its
    /// outline by the matrix to the space of the image. A font whose outlines
    /// cannot be read draws nothing here.
    fn fill_glyphs(
        &mut self,
        plane: &mut Pixels,
        text: &SvgText,
        run: &TextRun,
        pen: Option<&Pen>,
        clips: &[Clip],
        paint: &Paint,
    ) {
        let Some(id) = run.font else { return };
        let font = &self.fonts[id];
        let Some(outline) = font.program.borrow().outlines() else { return };
        let letters = if run.curve.is_some() {
            std::borrow::Cow::Borrowed(&run.letters)
        } else {
            let runes = runes_of(&run.text);
            let clusters = clusters(&runes);
            let mut x = run.px;
            let letters: Vec<Letter> = clusters
                .iter()
                .enumerate()
                .map(|(i, cluster)| {
                    let letter = Letter { text: cluster.to_vec(), x, y: run.py, cos: 1.0, sin: 0.0, width: 0.0 };
                    x = crate::font::f(x + run.advance(font, &clusters, i));
                    letter
                })
                .collect();
            std::borrow::Cow::Owned(letters)
        };
        let size = run.font_size;
        for letter in letters.iter() {
            let at = multiply(&text.matrix, &[letter.cos, letter.sin, -letter.sin, letter.cos, letter.x, letter.y]);
            let mut along = 0.0;
            for &c in &letter.text {
                if is_joiner_or_rlm(c) || c == 0xFEFF || is_ignorable(c) {
                    continue;
                }
                let gid = font.glyph_of(c).max(0) as usize;
                let m = multiply(&at, &multiply(&[size, 0.0, 0.0, -size, along, 0.0], &outline.matrix_of(gid)));
                let operations = self.glyph(id, &outline, gid);
                if !operations.is_empty() {
                    let polygons = match pen {
                        Some(pen) => self.strokes(&operations, &m, pen),
                        None => self.polygons(&operations, &m),
                    };
                    self.fill(plane, &polygons, false, clips, paint);
                }
                along += font.advance_width_of(c) as f64 * size / font.units_per_em;
            }
        }
    }

    /// The outline of the glyph, in the units of its font, its contours closed:
    /// they are written to be filled, which closes them, and a stroke has their
    /// last line only when they are closed here
    fn glyph(&mut self, font: FontId, outline: &GlyphOutline, gid: usize) -> Rc<Vec<PathOp>> {
        let closed = || {
            let mut operations = Vec::new();
            for op in outline.outline(gid).unwrap_or_default() {
                if op.cmd == 'M' && !operations.is_empty() {
                    operations.push(new_path_op('Z', 0.0, 0.0));
                }
                operations.push(op);
            }
            if !operations.is_empty() {
                operations.push(new_path_op('Z', 0.0, 0.0));
            }
            Rc::new(operations)
        };
        self.glyphs.entry((font, gid)).or_insert_with(closed).clone()
    }

    /// The subpaths of the operations as points, the matrix taking them to the
    /// space of the image
    fn flatten(&mut self, operations: &[PathOp], m: &Matrix) -> Vec<Subpath> {
        let mut subpaths: Vec<Subpath> = Vec::new();
        let mut open = false;
        let mut last = [0.0; 2];
        let at = |x: f64, y: f64| [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
        for op in operations {
            let to = at(op.x, op.y);
            match op.cmd {
                'M' => {
                    open = false;
                    last = to;
                }
                'L' => {
                    self.add_point(&mut subpaths, &mut open, last, to, true);
                    last = to;
                }
                'C' => {
                    let (p1, p2) = (at(op.x1, op.y1), at(op.x2, op.y2));
                    // How far the curve is from its chords, in pixels
                    let mut bend = 0.0;
                    for k in 0..2 {
                        bend = max(bend, (last[k] - 2.0 * p1[k] + p2[k]).abs());
                        bend = max(bend, (p1[k] - 2.0 * p2[k] + to[k]).abs());
                    }
                    if bend.is_nan() || bend > MAX_COORDINATE {
                        bend = 0.0; // Not finite too: it is left out, in coverage
                    }
                    let steps = max(1.0, min(64.0, (bend * self.scale * 8.0).sqrt().ceil())) as usize;
                    let x = [last[0], p1[0], p2[0], to[0]];
                    let y = [last[1], p1[1], p2[1], to[1]];
                    for i in 1..steps {
                        let t = i as f64 / steps as f64;
                        let point = [cubic_at(&x, t).0, cubic_at(&y, t).0];
                        self.add_point(&mut subpaths, &mut open, last, point, false);
                    }
                    self.add_point(&mut subpaths, &mut open, last, to, true);
                    last = to;
                }
                'Z' if open => {
                    if let Some(subpath) = subpaths.last_mut() {
                        subpath.closed = true;
                        last = subpath.points[0];
                    }
                    open = false;
                }
                _ => {}
            }
        }
        subpaths
    }

    /// Adds a point to the subpath that is open, or to a new one from the last
    /// point
    fn add_point(&mut self, subpaths: &mut Vec<Subpath>, open: &mut bool, last: Point, point: Point, corner: bool) {
        if !*open {
            subpaths.push(Subpath { points: vec![last], corner: vec![true], closed: false });
            *open = true;
        }
        if self.spend(1)
            && let Some(subpath) = subpaths.last_mut()
        {
            subpath.points.push(point);
            subpath.corner.push(corner);
        }
    }

    /// The polygons that a fill of the operations is, in pixels
    fn polygons(&mut self, operations: &[PathOp], m: &Matrix) -> Vec<Vec<Point>> {
        let subpaths = self.flatten(operations, m);
        subpaths.into_iter().map(|subpath| self.to_pixels(subpath.points)).collect()
    }

    /// Takes the points from the space of the image to the pixels
    fn to_pixels(&self, mut points: Vec<Point>) -> Vec<Point> {
        let m = &self.matrix;
        for p in &mut points {
            *p = [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]];
        }
        points
    }

    /// The polygons that a stroke of the operations is, all of them the same
    /// way round: a rectangle for each line, and its joins and its caps
    fn strokes(&mut self, operations: &[PathOp], m: &Matrix, pen: &Pen) -> Vec<Vec<Point>> {
        let mut polygons = Vec::new();
        let half = pen.width / 2.0;
        if !half.is_finite() || half <= 0.0 {
            return polygons;
        }
        for subpath in self.flatten(operations, m) {
            for line in self.dashed(pen, subpath) {
                if !self.spend(16 * line.points.len()) {
                    return polygons;
                }
                self.stroke_line(&mut polygons, pen, half, line);
            }
        }
        polygons
    }

    fn stroke_line(&mut self, polygons: &mut Vec<Vec<Point>>, pen: &Pen, half: f64, line: Subpath) {
        // The points that are not where the one before is
        let mut points = vec![line.points[0]];
        let mut corner = vec![line.corner[0]];
        for (&point, &is_corner) in line.points.iter().zip(&line.corner).skip(1) {
            if point != points[points.len() - 1] {
                points.push(point);
                corner.push(is_corner);
            }
        }
        if line.closed && points.len() > 1 && points[points.len() - 1] == points[0] {
            points.pop();
        }
        if points.len() < 2 {
            if pen.line_cap == ROUND {
                self.round(polygons, points[0], half);
            } else if pen.line_cap == SQUARE_CAP {
                let corner = |along, side| from(points[0], [1.0, 0.0], along, side);
                self.add_polygon(
                    polygons,
                    vec![corner(-half, -half), corner(half, -half), corner(half, half), corner(-half, half)],
                );
            }
            return;
        }
        let count = points.len() - usize::from(!line.closed);
        let (mut first, mut before) = ([0.0; 2], [0.0; 2]);
        for i in 0..count {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            let length = distance(q[0] - p[0], q[1] - p[1]);
            let d = [(q[0] - p[0]) / length, (q[1] - p[1]) / length];
            let (mut start, mut end) = (0.0, 0.0);
            if !line.closed && pen.line_cap == SQUARE_CAP {
                if i == 0 {
                    start = -half;
                }
                if i == count - 1 {
                    end = half;
                }
            }
            self.add_polygon(
                polygons,
                vec![from(p, d, start, -half), from(q, d, end, -half), from(q, d, end, half), from(p, d, start, half)],
            );
            if i == 0 {
                first = d;
            } else {
                self.join(polygons, pen, half, p, before, d, corner[i]);
            }
            before = d;
        }
        if line.closed {
            self.join(polygons, pen, half, points[0], before, first, true);
        } else if pen.line_cap == ROUND {
            self.round(polygons, points[0], half);
            self.round(polygons, points[points.len() - 1], half);
        }
    }

    /// Adds the polygon of the points, in pixels, the same way round as the
    /// others
    fn add_polygon(&mut self, polygons: &mut Vec<Vec<Point>>, points: Vec<Point>) {
        if !self.spend(64 * points.len()) {
            return; // For its edges too
        }
        let mut points = self.to_pixels(points);
        let mut area = 0.0;
        for (i, p) in points.iter().enumerate() {
            let q = points[(i + 1) % points.len()];
            area += p[0] * q[1] - q[0] * p[1];
        }
        if area < 0.0 {
            points.reverse();
        }
        polygons.push(points);
    }

    /// Adds a circle around the point
    fn round(&mut self, polygons: &mut Vec<Vec<Point>>, p: Point, half: f64) {
        let mut b = Builder::default();
        b.ellipse(p[0], p[1], half, half);
        for subpath in self.flatten(&b.operations, &IDENTITY) {
            self.add_polygon(polygons, subpath.points);
        }
    }

    /// Adds the join at the point between two lines, by their directions
    #[allow(clippy::too_many_arguments)]
    fn join(
        &mut self,
        polygons: &mut Vec<Vec<Point>>,
        pen: &Pen,
        half: f64,
        p: Point,
        a: Point,
        b: Point,
        corner: bool,
    ) {
        let turn = a[0] * b[1] - a[1] * b[0];
        let cos = a[0] * b[0] + a[1] * b[1];
        if turn == 0.0 && cos > 0.0 {
            return;
        }
        if corner && pen.line_join == ROUND {
            self.round(polygons, p, half);
            return;
        }
        let side = if turn > 0.0 { -half } else { half }; // The outside of the turn
        let (first, second) = (from(p, a, 0.0, side), from(p, b, 0.0, side));
        // The length of the miter to the width is 1 / sin(angle / 2)
        let square = (1.0 + cos) / 2.0;
        if corner && pen.line_join == MITER_JOIN && square > 0.0 && 1.0 / square <= pen.miter_limit * pen.miter_limit {
            let reach = half * turn.abs() / (1.0 + cos);
            self.add_polygon(polygons, vec![p, first, from(first, a, reach, 0.0), second]);
            return;
        }
        self.add_polygon(polygons, vec![p, first, second]);
    }

    /// The dashes of the subpath, or the subpath itself without dashes, or with
    /// ones too short to be seen
    fn dashed(&mut self, pen: &Pen, subpath: Subpath) -> Vec<Subpath> {
        let sum = pen.dashes.iter().fold(0.0, |sum, length| sum + length);
        if pen.dashes.is_empty() || (sum * self.scale).is_nan() || sum * self.scale < 0.5 {
            return vec![subpath];
        }
        let Subpath { mut points, mut corner, closed } = subpath;
        if closed {
            points.push(points[0]);
            corner.push(true);
        }
        let mut dasher = Dasher { dashes: &pen.dashes, sum, index: 0, left: 0.0, drawn: Vec::new() };
        dasher.start(pen.phase - (pen.phase / sum).floor() * sum);
        dasher.begin(points[0]);
        let mut near = Bounds([0.0, 0.0, self.width as f64, self.height as f64]);
        if let Some(inverse) = finite_inverse(&self.matrix) {
            let reach = pen.width * max(1.0, pen.miter_limit);
            near = near.around(&inverse).wider(reach, reach);
        }
        for i in 1..points.len() {
            let (p, q) = (points[i - 1], points[i]);
            let on = |t: f64| [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])];
            let length = distance(q[0] - p[0], q[1] - p[1]);
            // The part of the line that is near the pixels
            let (t0, t1) = near.along(p, q);
            if t0.is_nan() || t1.is_nan() || t0 >= t1 {
                dasher.skip(length, self);
                dasher.begin(q);
                continue;
            }
            let mut at = t0 * length;
            if t0 > 0.0 {
                dasher.skip(at, self);
                dasher.begin(on(t0));
            }
            let end = t1 * length;
            while end - at > dasher.left && self.spend(256) {
                at += dasher.left;
                let cut = on(at / length);
                dasher.add(cut, true);
                dasher.next();
                dasher.begin(cut);
            }
            dasher.left -= end - at;
            if t1 < 1.0 {
                dasher.add(on(t1), true);
                dasher.skip(length - end, self);
                dasher.begin(q);
            } else {
                dasher.add(q, corner[i]);
            }
        }
        dasher.drawn
    }

    /// How much of each pixel the polygons cover, or None for none
    fn coverage(&mut self, polygons: &[Vec<Point>], even_odd: bool) -> Option<Cover> {
        if self.spent {
            return None;
        }
        let mut edges: Vec<Edge> = Vec::new();
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut top, mut bottom) = (self.height * ROWS, 0);
        let mut work = 0;
        for polygon in polygons {
            for (i, &p) in polygon.iter().enumerate() {
                if !(p[0].abs() <= MAX_COORDINATE && p[1].abs() <= MAX_COORDINATE) {
                    return None; // As a path that a PDF cannot hold is not drawn
                }
                let (mut p, mut q, mut winding) = (p, polygon[(i + 1) % polygon.len()], 1);
                if p[1] > q[1] {
                    (p, q, winding) = (q, p, -1);
                }
                (left, right) = (min(left, min(p[0], q[0])), max(right, max(p[0], q[0])));
                // The rows whose middle it crosses
                let (from, to) = (row_of(p[1], self.height), row_of(q[1], self.height));
                if from >= to {
                    continue;
                }
                let step = (q[0] - p[0]) / (q[1] - p[1]);
                let x = p[0] + ((from as f64 + 0.5) / ROWS as f64 - p[1]) * step;
                edges.push(Edge { from, to, x, step: step / ROWS as f64, winding });
                (top, bottom) = (top.min(from), bottom.max(to));
                work += to - from;
            }
        }
        if edges.is_empty() {
            return None;
        }
        let column = |x: f64| max(0.0, min(self.width as f64, x)) as usize;
        let (x0, x1) = (column(left.floor()), column(right.ceil()));
        let (y0, y1) = (top / ROWS, bottom.div_ceil(ROWS));
        if x0 >= x1 || !self.spend(work + (x1 - x0) * (y1 - y0)) {
            return None;
        }
        let width = x1 - x0;
        edges = in_order(&edges, top, bottom);
        let mut sums = vec![0i32; width * (y1 - y0)];
        let mut active: Vec<Edge> = Vec::new();
        let mut next = 0;
        for row in top..bottom {
            active.retain_mut(|edge| {
                edge.x += edge.step;
                edge.to > row
            });
            while next < edges.len() && edges[next].from == row {
                active.push(edges[next]);
                next += 1;
            }
            // Nearly in order already, or else sorted, which comes to the same
            // order
            let mut moves = 0;
            for i in 1..active.len() {
                if moves > 8 * active.len() {
                    break;
                }
                let mut k = i;
                while k > 0 && active[k].x < active[k - 1].x {
                    active.swap(k, k - 1);
                    k -= 1;
                    moves += 1;
                }
            }
            if moves > 8 * active.len() {
                if !self.spend(32 * active.len()) {
                    return None;
                }
                // 0 added, as -0 is no less than 0
                active.sort_by(|a, b| (a.x + 0.0).total_cmp(&(b.x + 0.0)));
            }
            let line = &mut sums[(row / ROWS - y0) * width..][..width];
            let mut winding = 0;
            for pair in active.windows(2) {
                winding += pair[0].winding;
                if winding != 0 && (!even_odd || winding & 1 != 0) {
                    cover_line(line, pair[0].x - x0 as f64, pair[1].x - x0 as f64);
                }
            }
        }
        let cover = sums.iter().map(|&sum| sum.min(ONE as i32) as u16).collect();
        Some(Cover { cover, left: x0, top: y0, width })
    }

    /// Fills the polygons with the paint, inside the clip paths
    fn fill(&mut self, plane: &mut Pixels, polygons: &[Vec<Point>], even_odd: bool, clips: &[Clip], paint: &Paint) {
        let Some(mut covered) = self.coverage(polygons, even_odd) else { return };
        for clip in clips.iter().skip(self.outer_clips) {
            let inside = self.clip_cover(clip);
            if !self.spend(covered.cover.len()) {
                return;
            }
            for (y, row) in covered.cover.chunks_exact_mut(covered.width).enumerate() {
                let inside = &inside[(covered.top + y) * self.width + covered.left..][..covered.width];
                for (value, &by) in row.iter_mut().zip(inside) {
                    *value = times((*value).into(), by.into()) as u16;
                }
            }
        }
        let [alphas, colors @ ..] = plane.channels.as_mut_slice() else { return };
        for (row, line) in covered.cover.chunks_exact(covered.width).enumerate() {
            let y = covered.top + row;
            for (column, &value) in line.iter().enumerate() {
                if value == 0 {
                    continue;
                }
                let x = covered.left + column;
                let (alpha, rgb) = paint.at(x, y);
                let alpha = times(alpha, value.into());
                let at = y * self.width + x;
                let rest = ONE - alpha;
                alphas[at] = (times(alphas[at].into(), rest) + alpha) as u16;
                for (channel, shift) in colors.iter_mut().zip([16, 8, 0]) {
                    let value = (rgb >> shift & 0xFF) as u32 * 257;
                    channel[at] = ONE.min(times(channel[at].into(), rest) + times(value, alpha)) as u16;
                }
            }
        }
    }

    /// How much of each pixel is inside the clip path, read once
    fn clip_cover(&mut self, clip: &Clip) -> Rc<Vec<u16>> {
        if let Some(inside) = self.clips.get(&Rc::as_ptr(clip)) {
            return inside.clone();
        }
        let mut plane = self.new_pixels(false);
        let paint = Paint::solid(0, 1.0);
        let path = clip.borrow();
        if path.parts.is_empty() {
            let polygons = self.polygons(&path.operations, &IDENTITY);
            self.fill(&mut plane, &polygons, path.even_odd, &[], &paint);
        }
        for part in &path.parts {
            let part = part.borrow();
            let Some(text) = part.text.as_ref().map(|text| text.borrow()) else { continue };
            for run in text.runs.iter().filter(|run| run_clips(run)) {
                self.fill_glyphs(&mut plane, &text, run, None, &[], &paint);
            }
        }
        let inside = Rc::new(plane.channels.swap_remove(0));
        self.clips.insert(Rc::as_ptr(clip), inside.clone());
        inside
    }

    /// The pixels of the plane, drawn once
    pub(crate) fn drawn_plane(&mut self, plane: &Rc<Plane>, paths: &[Clip], colored: bool) -> Rc<Pixels> {
        let key = (Rc::as_ptr(plane), colored);
        if let Some(drawn) = self.drawn.get(&key) {
            return drawn.clone();
        }
        let mut result = self.new_pixels(colored);
        let a = plane.a.as_ref().map(|a| self.drawn_plane(a, paths, colored));
        let b = plane.b.as_ref().map(|b| self.drawn_plane(b, paths, false));
        if !self.spent {
            self.make_plane(&mut result, plane, a.as_deref(), b.as_deref(), paths);
        }
        let result = Rc::new(result);
        self.drawn.insert(key, result.clone());
        result
    }

    fn make_plane(
        &mut self,
        result: &mut Pixels,
        plane: &Plane,
        a: Option<&Pixels>,
        b: Option<&Pixels>,
        paths: &[Clip],
    ) {
        // How far, in pixels: the pixels are upright in the space of the filter
        let (dx, dy) = (plane.x * self.unit[0], plane.y * self.unit[1]);
        match (plane.kind, a, b) {
            (Kind::Source, ..) => self.draw(result, paths),
            (Kind::Flood, ..) => result.channels[0].fill(ONE as u16),
            (Kind::Offset, Some(a), _) => shift(result, a, self.width, self.height, dx, dy),
            (Kind::Blur, Some(a), _) => {
                for (to, from) in result.channels.iter_mut().zip(&a.channels) {
                    to.copy_from_slice(from);
                }
                let converted = plane.linear && result.channels.len() > 1;
                if converted {
                    convert(result, true);
                }
                for channel in &mut result.channels {
                    self.blur(channel, dx, dy);
                }
                if converted {
                    convert(result, false);
                }
            }
            (Kind::Spread, Some(a), _) => {
                for (to, from) in result.channels.iter_mut().zip(&a.channels) {
                    to.copy_from_slice(from);
                    self.spread(to, dx, dy, plane.k[0] != 0.0);
                }
            }
            (Kind::Scale, Some(a), _) => {
                let (k, c) = (plane.k[0], plane.k[1] * f64::from(ONE));
                let [alphas, colors @ ..] = result.channels.as_mut_slice() else { return };
                for (to, &value) in alphas.iter_mut().zip(&a.channels[0]) {
                    *to = max(0.0, min(f64::from(ONE), (f64::from(value) * k + c + 0.5).floor())) as u16;
                }
                for (to, from) in colors.iter_mut().zip(&a.channels[1..]) {
                    // The color, times the new alpha
                    for (i, &value) in from.iter().enumerate() {
                        let alpha = u64::from(a.channels[0][i]);
                        let scaled = u64::from(value) * u64::from(alphas[i]) + alpha / 2;
                        if let Some(value) = scaled.checked_div(alpha) {
                            to[i] = value.min(ONE.into()) as u16;
                        }
                    }
                }
            }
            (Kind::In | Kind::Out, Some(a), Some(b)) => {
                for (to, from) in result.channels.iter_mut().zip(&a.channels) {
                    for ((to, &value), &by) in to.iter_mut().zip(from).zip(&b.channels[0]) {
                        let by = if plane.kind == Kind::Out { ONE - u32::from(by) } else { by.into() };
                        *to = times(value.into(), by) as u16;
                    }
                }
            }
            (Kind::Arithmetic, Some(a), Some(b)) => {
                let k = plane.k;
                let of = |v: u16| f64::from(v) / f64::from(ONE);
                for ((to, &va), &vb) in result.channels[0].iter_mut().zip(&a.channels[0]).zip(&b.channels[0]) {
                    let (va, vb) = (of(va), of(vb));
                    *to = fixed(k[0] * va * vb + k[1] * va + k[2] * vb + k[3]) as u16;
                }
            }
            _ => {}
        }
    }

    /// Blurs the channel by a standard deviation of so many pixels across and
    /// down: the mean of a box of pixels around each, three times, as SVG says
    /// a blur is near enough (Filter Effects, 9.12)
    fn blur(&mut self, channel: &mut [u16], across: f64, down: f64) {
        let (width, height) = (self.width, self.height);
        let mut line = vec![0; width.max(height)];
        for bx in boxes(across, width) {
            if !self.spend(channel.len()) {
                return;
            }
            for row in channel.chunks_exact_mut(width) {
                box_blur(&mut line[..width], row, 1, bx);
                row.copy_from_slice(&line[..width]);
            }
        }
        for bx in boxes(down, height) {
            if !self.spend(channel.len()) {
                return;
            }
            for x in 0..width {
                box_blur(&mut line[..height], &channel[x..], width, bx);
                for (to, &value) in channel[x..].iter_mut().step_by(width).zip(&line[..height]) {
                    *to = value;
                }
            }
        }
    }

    /// Sets each pixel to the most of those so many pixels around it, or, to
    /// shrink what is drawn, to the least
    fn spread(&mut self, channel: &mut [u16], across: f64, down: f64, shrink: bool) {
        let mut line = vec![0; self.width.max(self.height)];
        if !self.spend(4 * channel.len()) {
            return;
        }
        let mut one = |offset: usize, stride: usize, size: usize, radius: f64| {
            let reach = (min(radius, size as f64) + 0.5).floor() as usize;
            if reach > 0 {
                extreme(&mut line[..size], &channel[offset..], stride, reach, shrink);
                for (to, &value) in channel[offset..].iter_mut().step_by(stride).zip(&line[..size]) {
                    *to = value;
                }
            }
        };
        for y in 0..self.height {
            one(y * self.width, 1, self.width, across);
        }
        for x in 0..self.width {
            one(x, self.width, self.height, down);
        }
    }

    /// The plane as a picture: its alpha the soft mask of one color or of its
    /// own, or None when there is nothing in it
    pub(crate) fn picture(&self, plane: &Pixels, color: i64) -> Option<ImageData> {
        let alpha: Vec<u8> = plane.channels[0].iter().map(|&v| ((u32::from(v) + 128) / 257) as u8).collect();
        if alpha.iter().all(|&a| a == 0) {
            return None;
        }
        let level = image_level(self.width, self.height);
        let mut data = ImageData {
            kind: "png",
            pixel_width: self.width as u32,
            pixel_height: self.height as u32,
            physical_width: 0.0,
            physical_height: 0.0,
            orientation: 0,
            stream: Vec::new(),
            alpha: Some(deflated(&alpha, level)),
            color_space: "DeviceRGB",
            bits_per_component: 8,
            color_key_mask: None,
            decode_colors: 0,
            palette: None,
        };
        if plane.channels.len() == 1 {
            // A palette of the color alone
            data.palette = Some(vec![(color >> 16) as u8, (color >> 8) as u8, color as u8]);
            data.bits_per_component = 1;
            data.stream = deflated(&vec![0; self.width.div_ceil(8) * self.height], level);
            return Some(data);
        }
        let mut pixels = vec![0u8; 3 * alpha.len()];
        for (i, &a) in plane.channels[0].iter().enumerate() {
            if alpha[i] == 0 {
                continue;
            }
            for k in 0..3 {
                let value = (u64::from(plane.channels[k + 1][i]) * 255 + u64::from(a) / 2) / u64::from(a);
                pixels[3 * i + k] = value.min(255) as u8;
            }
        }
        data.stream = deflated(&pixels, level);
        Some(data)
    }
}

/// The bytes compressed, as those of a PNG are
pub(crate) fn deflated(data: &[u8], level: u32) -> Vec<u8> {
    let mut deflater = Deflater::new(level);
    deflater.push(data);
    deflater.finish()
}

/// The point that far along the direction and to the side of it
fn from(p: Point, d: Point, along: f64, side: f64) -> Point {
    [p[0] + d[0] * along - d[1] * side, p[1] + d[1] * along + d[0] * side]
}

/// The edges by their first rows, from top to bottom, those of one row in their
/// order
fn in_order(edges: &[Edge], top: usize, bottom: usize) -> Vec<Edge> {
    let mut starts = vec![0; bottom - top + 1];
    for edge in edges {
        starts[edge.from - top + 1] += 1;
    }
    for i in 1..starts.len() {
        starts[i] += starts[i - 1];
    }
    let mut ordered = edges.to_vec();
    for &edge in edges {
        let at = &mut starts[edge.from - top];
        ordered[*at] = edge;
        *at += 1;
    }
    ordered
}

/// Where the dashes of a line are, as it is gone along: the dash or the gap it
/// is in, by its index, and what is left of it
struct Dasher<'a> {
    dashes: &'a [f64],
    sum: f64,
    index: usize,
    left: f64,
    drawn: Vec<Subpath>,
}

impl Dasher<'_> {
    /// Goes to the phase of the dashes
    fn start(&mut self, mut phase: f64) {
        while phase >= self.dashes[self.index] {
            phase -= self.dashes[self.index];
            self.index = (self.index + 1) % self.dashes.len();
        }
        self.left = self.dashes[self.index] - phase;
    }

    fn next(&mut self) {
        self.index = (self.index + 1) % self.dashes.len();
        self.left = self.dashes[self.index];
    }

    /// A dash from the point, unless it is in a gap
    fn begin(&mut self, p: Point) {
        if self.index.is_multiple_of(2) {
            self.drawn.push(Subpath { points: vec![p], corner: vec![true], closed: false });
        }
    }

    /// The dash to the point, unless it is in a gap
    fn add(&mut self, p: Point, corner: bool) {
        if self.index.is_multiple_of(2)
            && let Some(dash) = self.drawn.last_mut()
        {
            dash.points.push(p);
            dash.corner.push(corner);
        }
    }

    /// Goes that far along a line without its dashes
    fn skip(&mut self, mut distance: f64, raster: &mut Raster) {
        distance -= (distance / self.sum).floor() * self.sum;
        while distance > self.left && raster.spend(1) {
            distance -= self.left;
            self.next();
        }
        self.left -= distance;
    }
}

/// The first row whose middle is at y or below it
fn row_of(y: f64, height: usize) -> usize {
    max(0.0, min((height * ROWS) as f64, (y * ROWS as f64 - 0.5).ceil())) as usize
}

/// Adds what a row of pixels has from one x to another, in 256ths of a pixel,
/// each a part of the ROWS rows that are together one
fn cover_line(line: &mut [i32], from: f64, to: f64) {
    const PART: i32 = (ONE as i32 + 1) / ROWS as i32 / 256;
    let limit = line.len() as f64;
    let part = |x: f64| (max(0.0, min(limit, x)) * 256.0 + 0.5).floor() as usize;
    let (a, b) = (part(from), part(to));
    if a >= b {
        return;
    }
    let (first, last) = (a >> 8, b >> 8);
    if first == last {
        line[first] += (b - a) as i32 * PART;
        return;
    }
    line[first] += (256 - (a & 0xFF)) as i32 * PART;
    for value in &mut line[first + 1..last] {
        *value += 256 * PART;
    }
    if b & 0xFF != 0 {
        line[last] += (b & 0xFF) as i32 * PART;
    }
}

/// Copies the plane moved by whole pixels
fn shift(to: &mut Pixels, from: &Pixels, width: usize, height: usize, dx: f64, dy: f64) {
    let whole = |v: f64| (max(-1e6, min(1e6, v)) + 0.5).floor() as i64;
    let (move_x, move_y) = (whole(dx), whole(dy));
    let (w, h) = (width as i64, height as i64);
    let (first, last) = (0.max(move_x), w.min(w + move_x));
    if first >= last {
        return;
    }
    let count = (last - first) as usize;
    for (to, from) in to.channels.iter_mut().zip(&from.channels) {
        for y in 0.max(move_y)..h.min(h + move_y) {
            let target = (y * w + first) as usize;
            let source = ((y - move_y) * w + first - move_x) as usize;
            to[target..][..count].copy_from_slice(&from[source..][..count]);
        }
    }
}

/// Takes the colors of the plane from sRGB to linear RGB, or back
fn convert(plane: &mut Pixels, linear: bool) {
    let one = u64::from(ONE);
    let [alphas, colors @ ..] = plane.channels.as_mut_slice() else { return };
    for (i, &alpha) in alphas.iter().enumerate() {
        if alpha == 0 {
            continue;
        }
        let a = u64::from(alpha);
        for channel in colors.iter_mut() {
            let mut value = one.min((u64::from(channel[i]) * one + a / 2) / a); // Not times the alpha
            if linear {
                value = LINEARIZED[((value + 128) / 257) as usize].into();
            } else {
                value = u64::from(from_linear(value as u32)) * 257;
            }
            channel[i] = ((value * a + one / 2) / one) as u16;
        }
    }
}

/// The three boxes of a blur, how many pixels before each and after it, or none
/// for a blur of nothing
fn boxes(deviation: f64, size: usize) -> Vec<[usize; 2]> {
    // 3 * sqrt(2 * pi) / 4
    let d = min(deviation * 1.8799712059732503 + 0.5, (2 * size + 1) as f64).floor() as usize;
    if d < 2 {
        return Vec::new();
    }
    let half = d / 2;
    if d % 2 == 1 {
        return vec![[half, half]; 3];
    }
    vec![[half, half - 1], [half - 1, half], [half, half]]
}

/// Sets each pixel to the mean of those in the box around it, those past the
/// ends being none
fn box_blur(to: &mut [u16], from: &[u16], stride: usize, [before, after]: [usize; 2]) {
    let size = (before + after + 1) as u64;
    let mut sum: u64 = from.iter().step_by(stride).take(after.min(to.len())).map(|&v| u64::from(v)).sum();
    let count = to.len();
    for (i, to) in to.iter_mut().enumerate() {
        if i + after < count {
            sum += u64::from(from[(i + after) * stride]);
        }
        if i > before {
            sum -= u64::from(from[(i - before - 1) * stride]);
        }
        *to = ((sum + size / 2) / size) as u16;
    }
}

/// Sets each pixel to the most, or the least, of those within reach of it.
/// Those that can still be it are kept in order in a queue.
fn extreme(to: &mut [u16], from: &[u16], stride: usize, reach: usize, least: bool) {
    let count = to.len();
    let flip = |v: u16| if least { ONE as u16 - v } else { v };
    let mut queue: std::collections::VecDeque<(usize, u16)> = std::collections::VecDeque::with_capacity(count);
    // Each place is i - reach: past the ends there is nothing
    for i in 0..count + 2 * reach {
        let value = flip(if i >= reach && i - reach < count { from[(i - reach) * stride] } else { 0 });
        while queue.back().is_some_and(|last| last.1 <= value) {
            queue.pop_back();
        }
        queue.push_back((i, value));
        if queue.front().is_some_and(|first| first.0 + 2 * reach < i) {
            queue.pop_front();
        }
        if i >= 2 * reach
            && let Some(&(_, value)) = queue.front()
        {
            to[i - 2 * reach] = flip(value);
        }
    }
}
