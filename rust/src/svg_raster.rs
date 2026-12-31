//! What an element draws as pixels, for the filter that blurs it. A PDF has no
//! blur, so what is blurred is a picture; what is not is drawn as it always is.
//!
//! The numbers are those of Go's svgraster.go, each operation in its order, and
//! the pixels the same, byte for byte.

use crate::characters::{is_ignorable, is_joiner_or_rlm};
use crate::font::{Font, FontId};
use crate::glyph_outline::GlyphOutline;
use crate::image::{Deflater, ImageData, image_level};
use crate::otf::is_mark;
use crate::page::{MITER_JOIN, mark_offsets};
use crate::svg_filter::{Kind, LINEARIZED, Plane, from_linear};
use crate::svg_filter_draw::{Bounds, Filtering, nesting};
use crate::svg_gradient::{GradientFill, SPREAD_PAD, SPREAD_REFLECT, Stop, finite_inverse, max, min};
use crate::svg_image::{
    Builder, Clip, IDENTITY, LINE_THROUGH, Matrix, NONE, OVERLINE, SvgPath, SvgText, TextRun, UNDERLINE, dash_phase,
    determinant, largest_scale, multiply, new_path, run_clips, runes_of, stroke_reach,
};
use crate::svg_path_data::{PathOp, new_path_op};
use crate::svg_pattern::{Mean, PatternFill, Tile};
use crate::svg_picture::Picture;
use crate::svg_pixels::{blend_planes, keep, over};
use crate::svg_text_path::{Letter, clusters, cubic_at, distance};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The whole of a channel or of a coverage in the pixels
pub(crate) const ONE: u32 = 65535;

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
    pub(crate) channels: Vec<Vec<u16>>,
}

/// The outlines of the glyphs, in the units of their fonts
type Glyphs = HashMap<(FontId, usize), Rc<Vec<PathOp>>>;

pub(crate) type Point = [f64; 2];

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
    /// What the image has drawn of its filters
    pub(crate) filtering: &'a mut Filtering,
    clips: HashMap<*const RefCell<SvgPath>, Rc<Vec<u16>>>,
    glyphs: Glyphs,
    drawn: HashMap<(*const Plane, bool), Rc<Pixels>>,
    /// The most pixels across and down of the tile of a pattern, of one in
    /// another
    max_tile: Option<usize>,
    /// How many filters it is in the raster of
    nested: u32,
    /// The paints of the patterns
    tiles: Vec<TileUse>,
    /// A picture is drawn in colors, which cannot be read
    pub(crate) unread: bool,
    /// The image has more to draw than MAX_FILTER_WORK
    pub(crate) spent: bool,
}

/// The product of two fractions of ONE
pub(crate) fn times(a: u32, b: u32) -> u32 {
    (a * b + ONE / 2) / ONE
}

/// The fraction, from 0 to 1, as one of ONE
pub(crate) fn fixed(value: f64) -> u32 {
    if value > 0.0 { (min(1.0, value) * f64::from(ONE) + 0.5).floor() as u32 } else { 0 } // Or none
}

/// The color and the alpha of each pixel
enum Paint {
    Solid(u32, i64),
    Gradient(Box<GradientPaint>),
    Picture(Box<PicturePaint>),
    Tile(TilePaint, u32),
}

/// The picture of an image element, as it is read for each pixel
struct PicturePaint {
    alpha: u32,
    samples: Rc<PictureSamples>,
    width: usize,
    height: usize,
    inverse: Matrix,
    /// How many pixels of the picture are read for one, across and down
    columns: usize,
    rows: usize,
    interpolated: bool,
}

/// The red, the green and the blue of each pixel of a picture, and their alpha,
/// or None for one that has none
pub(crate) struct PictureSamples {
    pub(crate) colors: Vec<u8>,
    pub(crate) alpha: Option<Vec<u8>>,
}

/// What a pattern fills with: the pixels of its tile, or the cells of it that
/// are seen, in the pixels of the raster
#[derive(Clone)]
enum TilePaint {
    /// The tile, its width and height, its cell in the pattern, and the matrix
    /// from the pixels to that
    Tile(Rc<Pixels>, usize, usize, [f64; 4], Matrix),
    Cells(Rc<Pixels>, usize),
}

/// A pattern as it fills a shape: its tile, where it is and its matrix
struct TileUse {
    tile: Rc<Tile>,
    cell: [f64; 4],
    matrix: Matrix,
    /// None for a tile so small that its mean is drawn
    paint: Option<TilePaint>,
}

/// The most pixels across and down of a tile drawn here
const MAX_TILE_PIXELS: usize = 1024;
/// The most cells of a pattern that are drawn one by one
const MAX_SHOWN_CELLS: f64 = 9.0;
/// How many pixels of a picture that is made smaller are read for one, across
/// and down
const PICTURE_GRID: f64 = 8.0;
/// How many clip paths, and tiles, are kept, drawn: a plane is as large as all
/// that is drawn
const MAX_CLIP_PLANES: usize = 8;
/// The work of a glyph besides its points and pixels
const GLYPH_COST: i64 = 2000;

/// How many colors a gradient is drawn in here
const GRADIENT_STEPS: usize = 1024;

struct GradientPaint {
    table: Rc<GradientTable>,
    /// The gradient from 0 to 1, without its copies
    coords: Vec<f64>,
    inverse: Matrix,
    radial: bool,
    spread: u8,
}

/// The alpha and the color of each step of a gradient, and before it
pub(crate) struct GradientTable {
    before: (u32, i64),
    steps: Vec<(u32, i64)>,
}

/// The tables of the gradients of an image, by their stops, which are kept with
/// them, and by how they are faded
pub(crate) type GradientTables = HashMap<(*const Stop, u64), (Rc<[Stop]>, Rc<GradientTable>)>;

/// How many of them are kept
const MAX_GRADIENT_TABLES: usize = 256;

impl Paint {
    /// The work of a pixel
    fn cost(&self) -> i64 {
        match self {
            Paint::Solid(..) | Paint::Picture(_) => 4,
            Paint::Gradient(gradient) => 20 + 20 * i64::from(gradient.radial),
            Paint::Tile(..) => 20,
        }
    }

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
            Paint::Picture(picture) => picture.at(px, py),
            Paint::Tile(tile, faded) => {
                let (alpha, color) = match tile {
                    TilePaint::Cells(plane, width) => plane.color_at(py * width + px),
                    TilePaint::Tile(plane, w, h, cell, inverse) => {
                        let (x, y) = from(inverse);
                        let (x, y) = ((x - cell[0]) / cell[2], (y - cell[1]) / cell[3]);
                        let part = |v: f64, size: usize| (((v - v.floor()) * size as f64) as usize).min(size - 1);
                        plane.color_at(part(y, *h) * w + part(x, *w))
                    }
                };
                (times(alpha, *faded), color)
            }
        }
    }
}

impl Pixels {
    /// The alpha and the color of a pixel
    fn color_at(&self, i: usize) -> (u32, i64) {
        let alpha = u64::from(self.channels[0][i]);
        if alpha == 0 {
            return (0, 0);
        }
        let color = self.channels[1..]
            .iter()
            .fold(0, |color, channel| color << 8 | ((u64::from(channel[i]) * 255 + alpha / 2) / alpha).min(255) as i64);
        (alpha as u32, color)
    }
}

impl PicturePaint {
    fn at(&self, px: usize, py: usize) -> (u32, i64) {
        let m = &self.inverse;
        let (w, h) = (self.width as f64, self.height as f64);
        let mut sum = PictureSum { paint: self, colors: [0.0; 3], alpha: 0.0, weight: 0.0 };
        for row in 0..self.rows {
            for column in 0..self.columns {
                let dx = px as f64 + (column as f64 + 0.5) / self.columns as f64;
                let dy = py as f64 + (row as f64 + 0.5) / self.rows as f64;
                let x = (m[0] * dx + m[2] * dy + m[4]) * w;
                let y = (m[1] * dx + m[3] * dy + m[5]) * h;
                if self.columns * self.rows > 1 || !self.interpolated {
                    // Or as it is
                    sum.add(max(0.0, min(w, x)).floor(), max(0.0, min(h, y)).floor(), 1.0);
                    continue;
                }
                let (x, y) = (max(0.0, min(w, x) - 0.5), max(0.0, min(h, y) - 0.5));
                let (left, top) = (x.floor(), y.floor());
                let (x, y) = (x - left, y - top);
                sum.add(left, top, (1.0 - x) * (1.0 - y));
                sum.add(left + 1.0, top, x * (1.0 - y));
                sum.add(left, top + 1.0, (1.0 - x) * y);
                sum.add(left + 1.0, top + 1.0, x * y);
            }
        }
        let (alpha, color) = sum.mean();
        (times(self.alpha, alpha), color)
    }
}

/// Adds up pixels of a picture
struct PictureSum<'a> {
    paint: &'a PicturePaint,
    /// Times their alpha
    colors: [f64; 3],
    alpha: f64,
    weight: f64,
}

impl PictureSum<'_> {
    fn add(&mut self, x: f64, y: f64, weight: f64) {
        let paint = self.paint;
        let at = (y as usize).min(paint.height - 1) * paint.width + (x as usize).min(paint.width - 1);
        self.weight += weight;
        let weight = weight * paint.samples.alpha.as_ref().map_or(255.0, |alpha| f64::from(alpha[at]));
        self.alpha += weight;
        for (sum, &value) in self.colors.iter_mut().zip(&paint.samples.colors[3 * at..]) {
            *sum += weight * f64::from(value);
        }
    }

    /// The alpha and the color of what was added
    fn mean(&self) -> (u32, i64) {
        if self.alpha.is_nan() || self.alpha <= 0.0 {
            return (0, 0);
        }
        let color =
            self.colors.iter().fold(0, |color, v| color << 8 | min(255.0, (v / self.alpha + 0.5).floor()) as i64);
        (fixed(self.alpha / self.weight / 255.0), color)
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
        if t < 0.0 {
            return self.table.before; // Several stops can be at 0, the first of them for what is before it
        }
        self.table.steps[(min(1.0, t) * GRADIENT_STEPS as f64 + 0.5).floor() as usize]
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

impl Pen {
    /// The sum of the dashes, the one a subpath starts in and what is left of it
    fn start(&self, scale: f64) -> (f64, usize, f64) {
        let sum = self.dashes.iter().fold(0.0, |sum, length| sum + length);
        if self.dashes.is_empty() || (sum * scale).is_nan() || sum * scale < 0.5 {
            return (sum, 0, 0.0);
        }
        let (mut index, mut left) = (0, self.phase - (self.phase / sum).floor() * sum);
        while left > self.dashes[index] || left > 0.0 && left == self.dashes[index] {
            left -= self.dashes[index];
            index = (index + 1) % self.dashes.len();
        }
        (sum, index, self.dashes[index] - left)
    }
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
pub(crate) struct Cover {
    pub(crate) cover: Vec<u16>,
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) width: usize,
}

/// Where what is drawn for a while is in the pixels, in place of what the raster
/// has
struct Placing {
    matrix: Matrix,
    scale: f64,
    outer_clips: usize,
    clips: HashMap<*const RefCell<SvgPath>, Rc<Vec<u16>>>,
    tiles: Vec<TileUse>,
    max_tile: Option<usize>,
}

impl<'a> Raster<'a> {
    pub(crate) fn new(
        fonts: &'a [Font],
        filtering: &'a mut Filtering,
        width: usize,
        height: usize,
        matrix: Matrix,
        scale: f64,
    ) -> Raster<'a> {
        Raster {
            fonts,
            width,
            height,
            matrix,
            scale,
            unit: [0.0; 2],
            outer_clips: 0,
            filtering,
            clips: HashMap::new(),
            glyphs: HashMap::new(),
            drawn: HashMap::new(),
            max_tile: None,
            nested: 0,
            tiles: Vec::new(),
            unread: false,
            spent: false,
        }
    }

    /// Counts the work, and tells whether it can be done
    pub(crate) fn spend(&mut self, work: i64) -> bool {
        self.filtering.work = self.filtering.work.saturating_add(work);
        if self.filtering.work > MAX_FILTER_WORK {
            self.spent = true;
        }
        !self.spent
    }

    /// How many pixels it has
    pub(crate) fn size(&self) -> i64 {
        (self.width * self.height) as i64
    }

    /// An empty plane, of its alpha or in colors
    pub(crate) fn new_pixels(&mut self, colored: bool) -> Pixels {
        let count = if colored { 4 } else { 1 };
        let mut size = self.width * self.height;
        if !self.spend(size as i64 * count as i64) {
            size = 0;
        }
        Pixels { channels: vec![vec![0; size]; count] }
    }

    fn placed(&mut self, mut placing: Placing, draw: impl FnOnce(&mut Self)) {
        let mut swap = |raster: &mut Self| {
            std::mem::swap(&mut raster.matrix, &mut placing.matrix);
            std::mem::swap(&mut raster.scale, &mut placing.scale);
            std::mem::swap(&mut raster.outer_clips, &mut placing.outer_clips);
            std::mem::swap(&mut raster.clips, &mut placing.clips);
            std::mem::swap(&mut raster.tiles, &mut placing.tiles);
            std::mem::swap(&mut raster.max_tile, &mut placing.max_tile);
        };
        swap(self);
        draw(self);
        swap(self);
    }

    /// Draws the paths by another matrix, in the same pixels
    pub(crate) fn draw_by(&mut self, plane: &mut Pixels, paths: &[Clip], matrix: Matrix, max_tile: Option<usize>) {
        let placing = Placing {
            matrix,
            scale: determinant(&matrix).abs().sqrt(),
            outer_clips: 0,
            clips: HashMap::new(),
            tiles: Vec::new(),
            max_tile,
        };
        self.placed(placing, |raster| raster.draw(plane, paths));
    }

    /// Draws the paths in the plane, over what is in it
    pub(crate) fn draw(&mut self, plane: &mut Pixels, paths: &[Clip]) {
        for path in paths {
            if self.spent {
                return;
            }
            let path = path.borrow();
            if !path.is_chosen() {
                continue;
            }
            if path.blend.is_empty() || plane.channels.len() < 2 {
                self.draw_unblended(plane, &path);
                continue;
            }
            // Mixed with what is in the plane by its blend mode
            let (mut own, mut mixed) = (self.new_pixels(true), self.new_pixels(true));
            self.draw_unblended(&mut own, &path);
            if self.spent || self.unread {
                continue;
            }
            blend_planes(&mut mixed, &own, plane, path.blend);
            *plane = mixed;
        }
    }

    fn draw_unblended(&mut self, plane: &mut Pixels, path: &SvgPath) {
        if self.spent {
        } else if path.group.is_some() {
            self.draw_group(plane, path);
        } else if let Some(text) = &path.text {
            self.draw_text(plane, &text.borrow(), &path.clips);
        } else if let Some(picture) = &path.picture {
            self.draw_picture(plane, path, picture);
        } else if path.knocks && path.fill_alpha < 1.0 {
            // One group, of the fill and the stroke over it
            let whole = SvgPath { fill_alpha: 1.0, stroke_alpha: 1.0, knocks: false, ..path.clone() };
            let mut group = self.new_pixels(plane.channels.len() > 1);
            self.draw_path(&mut group, &whole);
            if !self.spent {
                fade_into(plane, &group, fixed(path.fill_alpha), None);
            }
        } else {
            self.draw_path(plane, path);
        }
    }

    /// Draws a group, faded by its opacity and its mask, or what its filter
    /// draws of it
    fn draw_group(&mut self, plane: &mut Pixels, path: &SvgPath) {
        let Some(of) = &path.group else { return };
        let group = if path.filter.is_some() {
            let Some(group) = self.draw_filtered(path) else { return };
            group
        } else {
            let mut group = self.new_pixels(plane.channels.len() > 1);
            self.draw(&mut group, &of.paths);
            group
        };
        let mut mask = None;
        if let Some(paths) = &of.mask {
            let mut pixels = self.new_pixels(!of.mask_alpha);
            let paths = self.filtering.mask_of(of, paths);
            // The paths of a mask have its clip paths alone
            let outer = std::mem::take(&mut self.outer_clips);
            self.draw(&mut pixels, &paths);
            self.outer_clips = outer;
            mask = Some(pixels);
        }
        if !self.spent {
            fade_into(plane, &group, fixed(of.opacity), mask.as_ref());
        }
    }

    /// What the filter of the path draws, or None for nothing
    fn draw_filtered(&mut self, path: &SvgPath) -> Option<Pixels> {
        let (element, of) = (path.filter.as_ref()?, path.group.as_ref()?);
        let filter = element.filter.clone();
        let inverse = finite_inverse(&element.matrix).filter(|_| !filter.steps.is_empty())?;
        let bounds = self.filtering.bounds_of(self.fonts, element, &of.paths, &inverse)?;
        let mut region = filter.region_of(element, bounds);
        let to_pixels = multiply(&self.matrix, &element.matrix);
        let all = Bounds([0.0, 0.0, self.width as f64, self.height as f64]);
        if filter.unbounded {
            // Farther than a filter in it can bring it back from
            let to_element = finite_inverse(&to_pixels).unwrap_or(IDENTITY);
            region = Some(all.wider(all.0[2], all.0[3]).around(&to_element));
        }
        let outer = self.outer_clips;
        self.outer_clips = outer.max(path.clips.len()); // They clip what the filter draws
        let group = region.and_then(|region| {
            let m = &to_pixels;
            if m[1] == 0.0 && m[2] == 0.0 && m[0] > 0.0 && m[3] > 0.0 && self.shows(region.around(m)) {
                self.filtered(element, &of.paths, bounds, region)
            } else {
                self.filtered_apart(path, bounds, region)
            }
        });
        self.outer_clips = outer;
        let mut group = group.filter(|_| !self.spent)?;
        for clip in path.clips.iter().skip(outer) {
            let cover = self.clip_cover(clip);
            if self.spent {
                return None;
            }
            keep(&mut group, &cover);
        }
        Some(group)
    }

    /// Whether the box, of its pixels, is in the raster
    fn shows(&self, bx: Bounds) -> bool {
        let b = bx.0;
        b[0] >= -0.01 && b[1] >= -0.01 && b[2] <= self.width as f64 + 0.01 && b[3] <= self.height as f64 + 0.01
    }

    /// What the filter of the path draws, as filtered does, of an element that
    /// is turned, whose filter works along the axes of the element, or that is
    /// not all in the raster, where the filter can move what is outside it:
    /// drawn in a raster of its own, upright, and the pixels taken from there
    fn filtered_apart(&mut self, path: &SvgPath, bounds: Bounds, region: Bounds) -> Option<Pixels> {
        let (element, of) = (path.filter.as_ref()?, path.group.as_ref()?);
        let filter = &element.filter;
        let m = multiply(&self.matrix, &element.matrix);
        let (inverse, to_image) = (finite_inverse(&m)?, finite_inverse(&element.matrix)?);
        if self.scale.is_nan() || self.scale <= 0.0 {
            return None;
        }
        // What is farther out than the raster is large is not seen
        let all = Bounds([0.0, 0.0, self.width as f64, self.height as f64]);
        let mut bx = region.within(all.wider(all.0[2], all.0[3]).around(&inverse));
        let source = self.filtering.extent(self.fonts, &of.paths, &to_image, true);
        let pixel = [1.0 / distance(m[0], m[1]), 1.0 / distance(m[2], m[3])];
        bx = bx.within(filter.drawn_box(element, bounds, source, pixel));
        if bx.is_empty() {
            return None;
        }
        let planes = (4 * (3 + filter.steps.len() as i64 + nesting(&of.paths))) << 8.min(self.nested + 1);
        let place = self.filtering.place_of(element, bx, 1.0 / self.scale, 64 * planes + filter.cost(), planes)?;
        let glyphs = std::mem::take(&mut self.glyphs);
        let mut own = place.raster(self.fonts, self.filtering, path.clips.len());
        (own.nested, own.glyphs, own.max_tile) = (self.nested + 1, glyphs, self.max_tile);
        let whole = if filter.unbounded { bx } else { region };
        let drawn = own.filtered(element, &of.paths, bounds, whole);
        let (width, height, own_matrix) = (own.width, own.height, own.matrix);
        let (spent, unread) = (own.spent, own.unread);
        self.glyphs = std::mem::take(&mut own.glyphs);
        self.spent |= spent;
        self.unread |= unread;
        let drawn = drawn.filter(|_| !self.spent && !self.unread)?;
        let mut plane = self.new_pixels(true);
        let to = finite_inverse(&self.matrix)?;
        if !self.spend(20 * self.size()) {
            return None;
        }
        let to = multiply(&own_matrix, &to);
        for i in 0..plane.channels[0].len() {
            let (dx, dy) = ((i % self.width) as f64 + 0.5, (i / self.width) as f64 + 0.5);
            let x = to[0] * dx + to[2] * dy + to[4] - 0.5;
            let y = to[1] * dx + to[3] * dy + to[5] - 0.5;
            if !(x > -1.0 && y > -1.0 && x < width as f64 && y < height as f64) {
                continue;
            }
            let (left, top) = (x.floor(), y.floor());
            let (x, y) = (x - left, y - top);
            let weights = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
            for (to, channel) in plane.channels.iter_mut().zip(&drawn.channels) {
                let mut value = 0.0;
                for (corner, weight) in weights.iter().enumerate() {
                    let (column, row) = (left as i64 + (corner as i64 & 1), top as i64 + (corner as i64 >> 1));
                    if column >= 0 && row >= 0 && column < width as i64 && row < height as i64 {
                        value += weight * f64::from(channel[row as usize * width + column as usize]);
                    }
                }
                to[i] = (value + 0.5).floor() as u16;
            }
        }
        Some(plane)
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
                let dashes = path.dash_array.as_ref().map_or(Vec::new(), |dashes| dashes.to_vec());
                let pen = Pen {
                    width: path.stroke_width,
                    line_cap: path.line_cap,
                    line_join: path.line_join,
                    miter_limit: path.miter_limit,
                    phase: if dashes.is_empty() { 0.0 } else { dash_phase(path) },
                    dashes,
                };
                // The path goes through the inverse of the pen's matrix, and the
                // stroke back
                let own = path.pen.map(|p| [p[0], p[1], p[2], p[3], 0.0, 0.0]);
                let polygons = match own.and_then(|m| Some((m, finite_inverse(&m)?))) {
                    Some((m, inverse)) => {
                        let (matrix, scale) = (self.matrix, self.scale);
                        self.matrix = multiply(&matrix, &m);
                        self.scale = scale * largest_scale(&m);
                        let polygons = self.strokes(&path.operations, &inverse, &pen);
                        (self.matrix, self.scale) = (matrix, scale);
                        polygons
                    }
                    None => self.strokes(&path.operations, &IDENTITY, &pen),
                };
                self.fill(plane, &polygons, false, &path.clips, &paint);
            }
        }
    }

    /// The paint of a fill or a stroke: its color, its gradient, or the tile of
    /// its pattern, or the mean of what that draws
    fn paint_of(
        &mut self,
        color: i64,
        alpha: f64,
        gradient: Option<&GradientFill>,
        pattern: Option<&PatternFill>,
    ) -> Paint {
        if let Some(pattern) = pattern {
            if let Some(tile) = self.tile_paint(pattern) {
                return Paint::Tile(tile, fixed(alpha));
            }
            let (mean, mean_alpha) = self.mean_of(pattern);
            return Paint::solid(mean, alpha * mean_alpha);
        }
        match gradient {
            Some(gradient) => self.gradient_paint(gradient, alpha),
            None => Paint::solid(color, alpha),
        }
    }

    /// The paint of a pattern: the pixels of its tile, or None for one so small
    /// that its mean is drawn
    fn tile_paint(&mut self, fill: &PatternFill) -> Option<TilePaint> {
        let same = |used: &&TileUse| {
            Rc::ptr_eq(&used.tile, &fill.tile) && used.cell == fill.cell && used.matrix == fill.matrix
        };
        if let Some(used) = self.tiles.iter().find(same) {
            return used.paint.clone();
        }
        if self.tiles.len() == MAX_CLIP_PLANES {
            self.tiles.clear();
        }
        let paint = self.drawn_tile(fill);
        self.tiles.push(TileUse {
            tile: fill.tile.clone(),
            cell: fill.cell,
            matrix: fill.matrix,
            paint: paint.clone(),
        });
        paint
    }

    /// Draws the tile of a pattern
    fn drawn_tile(&mut self, fill: &PatternFill) -> Option<TilePaint> {
        let m = multiply(&self.matrix, &fill.matrix);
        let inverse = finite_inverse(&m)?;
        let (cell, t) = (fill.cell, fill.tile.matrix.get());
        let (across, down) = (cell[2] * distance(m[0], m[1]), cell[3] * distance(m[2], m[3]));
        if !(across >= 2.0 && down >= 2.0 && across < 1e9 && down < 1e9) {
            return None;
        }
        let most = self.max_tile.unwrap_or(MAX_TILE_PIXELS);
        let limit = most as f64;
        if self.max_tile.is_none() && (across > limit || down > limit) {
            // Larger than its pixels here: the cells that are seen, as large as
            // they are. In a tile they would be kept for each level.
            let shown = Bounds([0.0, 0.0, self.width as f64, self.height as f64]).around(&inverse);
            let (x0, y0) = (((shown.0[0] - cell[0]) / cell[2]).floor(), ((shown.0[1] - cell[1]) / cell[3]).floor());
            let (x1, y1) = (((shown.0[2] - cell[0]) / cell[2]).ceil(), ((shown.0[3] - cell[1]) / cell[3]).ceil());
            if (x1 - x0) * (y1 - y0) <= MAX_SHOWN_CELLS {
                let cells = [x0, y0, x1 - x0, y1 - y0];
                return self.drawn_cells(fill, &m, cells, shown.wider(cell[2] / across, cell[3] / down));
            }
        }
        let size = |v: f64| (min(v, limit).ceil() as usize).max(1);
        let (w, h) = (size(across), size(down));
        let (sx, sy) = (w as f64 / (t[0] * cell[2]), h as f64 / (t[3] * cell[3]));
        let matrix = [sx, 0.0, 0.0, sy, -((t[0] * cell[0] + t[4]) * sx), -((t[3] * cell[1] + t[5]) * sy)];
        let mut plane = Pixels { channels: Vec::new() };
        self.part(w, h, matrix, (sx * sy).sqrt(), |part| {
            part.max_tile = Some(64.max(most / 2)); // Of those in it
            plane = part.new_pixels(true);
            part.draw(&mut plane, &fill.tile.paths);
        });
        (!self.spent && !self.unread).then(|| TilePaint::Tile(Rc::new(plane), w, h, cell, inverse))
    }

    /// Draws in a raster of its own, with the glyphs of this one
    fn part(&mut self, width: usize, height: usize, matrix: Matrix, scale: f64, draw: impl FnOnce(&mut Raster)) {
        let glyphs = std::mem::take(&mut self.glyphs);
        let mut part = Raster::new(self.fonts, &mut *self.filtering, width, height, matrix, scale);
        (part.glyphs, part.nested) = (glyphs, self.nested);
        draw(&mut part);
        let (spent, unread) = (part.spent, part.unread);
        self.glyphs = std::mem::take(&mut part.glyphs);
        self.spent |= spent;
        self.unread |= unread;
    }

    /// Draws the cells of the pattern, from the column and the row, that many
    /// across and down, in the box that is shown, in the pixels of the raster
    fn drawn_cells(&mut self, fill: &PatternFill, m: &Matrix, cells: [f64; 4], shown: Bounds) -> Option<TilePaint> {
        let to_tile = finite_inverse(&fill.tile.matrix.get())?;
        let mut plane = self.new_pixels(true);
        let [column, row, columns, rows] = cells;
        let columns = columns as usize;
        for i in 0..columns * rows as usize {
            if self.spent {
                break;
            }
            let x = (column + (i % columns) as f64) * fill.cell[2];
            let y = (row + (i / columns) as f64) * fill.cell[3];
            let matrix = multiply(&multiply(m, &[1.0, 0.0, 0.0, 1.0, x, y]), &to_tile);
            let max_tile = 64.max(self.max_tile.unwrap_or(MAX_TILE_PIXELS) / 2);
            let mut drawn = self.new_pixels(true);
            self.draw_by(&mut drawn, &fill.tile.paths, matrix, Some(max_tile));
            if self.spent || self.unread {
                return None;
            }
            let (left, top) = (fill.cell[0] + x, fill.cell[1] + y);
            let bx = Bounds([left, top, left + fill.cell[2], top + fill.cell[3]]).within(shown);
            if bx.is_empty() {
                continue;
            }
            let cover = self.cover_of(&new_path(bx.operations(&fill.matrix)));
            if self.spent {
                break;
            }
            keep(&mut drawn, &cover);
            over(&mut plane, &drawn);
        }
        (!self.spent).then(|| TilePaint::Cells(Rc::new(plane), self.width))
    }

    /// The mean color of what a tile draws, and its alpha
    fn mean_of(&mut self, fill: &PatternFill) -> (i64, f64) {
        if let Some(mean) = fill.mean.get() {
            self.unread |= mean.unread;
            return (mean.color, mean.alpha);
        }
        let cell = fill.cell;
        let t = fill.tile.matrix.get();
        let size = MEAN_SIZE as f64;
        let (across, down) = (t[0] * cell[2] / size, t[3] * cell[3] / size);
        if !(across > 0.0 && down > 0.0) {
            return (0, 0.0);
        }
        let matrix =
            [1.0 / across, 0.0, 0.0, 1.0 / down, -(t[0] * cell[0] + t[4]) / across, -(t[3] * cell[1] + t[5]) / down];
        let mut plane = Pixels { channels: Vec::new() };
        let (mut spent, mut unread) = (false, false);
        self.part(MEAN_SIZE, MEAN_SIZE, matrix, (matrix[0] * matrix[3]).sqrt(), |part| {
            plane = part.new_pixels(true);
            part.draw(&mut plane, &fill.tile.paths);
            (spent, unread) = (part.spent, part.unread);
        });
        let mut mean = Mean { unread, ..Mean::default() };
        if spent {
            return (0, 0.0);
        }
        let sums: Vec<i64> = plane.channels.iter().map(|channel| channel.iter().map(|&v| i64::from(v)).sum()).collect();
        if sums[0] > 0 {
            mean.color = sums[1..].iter().fold(0, |color, sum| (color << 8) | ((sum * 255 + sums[0] / 2) / sums[0]));
            mean.alpha = sums[0] as f64 / (size * size * f64::from(ONE));
        }
        fill.mean.set(Some(mean));
        (mean.color, mean.alpha)
    }

    /// The paint of a gradient
    fn gradient_paint(&mut self, fill: &GradientFill, alpha: f64) -> Paint {
        let (Some(ramp), Some(inverse)) = (&fill.ramp, finite_inverse(&multiply(&self.matrix, &fill.matrix))) else {
            return Paint::solid(0, 0.0);
        };
        let key = (ramp.stops.as_ptr(), alpha.to_bits());
        let table = match self.filtering.gradient_tables.get(&key) {
            Some((_, table)) => table.clone(),
            None => {
                self.spend(20 * GRADIENT_STEPS as i64);
                let table = Rc::new(gradient_table(&ramp.stops, alpha));
                let tables = &mut self.filtering.gradient_tables;
                if tables.len() >= MAX_GRADIENT_TABLES {
                    tables.clear();
                }
                tables.insert(key, (ramp.stops.clone(), table.clone()));
                table
            }
        };
        let coords = ramp.coords.clone();
        Paint::Gradient(Box::new(GradientPaint { table, coords, inverse, radial: ramp.radial, spread: ramp.spread }))
    }

    /// Draws the picture of an image element. The colors of a JPEG are not read.
    pub(crate) fn draw_picture(&mut self, plane: &mut Pixels, path: &SvgPath, picture: &Picture) {
        let colored = plane.channels.len() > 1;
        let mut paint = Paint::solid(0, path.fill_alpha);
        let data = &picture.data;
        let image = &data.image;
        if colored || image.alpha.is_some() || image.color_key_mask.is_some() {
            let Some(samples) = self.samples_of(data) else {
                self.unread |= colored;
                return;
            };
            let m = multiply(&self.matrix, &picture.matrix);
            let Some(inverse) = finite_inverse(&m) else { return };
            let (width, height) = (image.pixel_width as usize, image.pixel_height as usize);
            // The pixels of the picture in one of these, across and down
            let across = max(inverse[0].abs(), inverse[2].abs()) * width as f64;
            let down = max(inverse[1].abs(), inverse[3].abs()) * height as f64;
            let count = |v: f64| max(1.0, min(PICTURE_GRID, (v - 0.001).ceil())) as usize;
            let (columns, rows) = (count(across), count(down));
            let area = determinant(&m).abs();
            if !self.spend(8 * (columns * rows + 3) as i64 * min(area, self.size() as f64) as i64) {
                return;
            }
            paint = Paint::Picture(Box::new(PicturePaint {
                alpha: fixed(path.fill_alpha),
                samples,
                width,
                height,
                inverse,
                columns,
                rows,
                interpolated: data.interpolated,
            }));
        }
        let polygons = self.polygons(&path.operations, &IDENTITY);
        self.fill(plane, &polygons, false, &path.clips, &paint);
    }

    /// Draws the glyphs of a text, as their outlines, and its lines
    fn draw_text(&mut self, plane: &mut Pixels, text: &SvgText, clips: &[Clip]) {
        let scale = determinant(&text.matrix).abs().sqrt();
        for run in &text.runs {
            if !run_clips(run) || run.invisible {
                continue;
            }
            self.fill_lines(plane, text, run, UNDERLINE | OVERLINE, clips);
            for pass in 0..2 {
                let fills = (pass == 0) != run.stroke_first;
                let (mut color, mut alpha, of, pattern) = if fills {
                    (run.fill, run.fill_alpha, &run.fill_gradient, &run.fill_pattern)
                } else {
                    (run.stroke, run.stroke_alpha, &run.stroke_gradient, &run.stroke_pattern)
                };
                if color == NONE {
                    continue;
                }
                let mut gradient = None;
                if let Some(of) = of {
                    let reach = if fills { 0.0 } else { stroke_reach(run.stroke_width, run.miter_limit) };
                    (color, alpha, gradient) = text.gradient(of, color, alpha, reach, &mut 0);
                }
                let mut own = None;
                if let Some(pattern) = pattern {
                    own = text.pattern(pattern);
                    if own.is_none() {
                        continue;
                    }
                }
                let pen = (!fills).then(|| Pen {
                    width: run.stroke_width * scale,
                    line_cap: 0,
                    line_join: run.line_join,
                    miter_limit: run.miter_limit,
                    dashes: Vec::new(),
                    phase: 0.0,
                });
                let paint = self.paint_of(color, alpha, gradient.as_ref(), own.as_ref());
                self.fill_glyphs(plane, text, run, pen.as_ref(), clips, &paint);
            }
            self.fill_lines(plane, text, run, LINE_THROUGH, clips);
        }
    }

    /// Fills the lines of the kinds that are in another color than the run
    fn fill_lines(&mut self, plane: &mut Pixels, text: &SvgText, run: &TextRun, kinds: u8, clips: &[Clip]) {
        for line in run.lines.iter().filter(|line| !line.own && line.kinds & kinds != 0 && line.fill != NONE) {
            let polygons = self.polygons(&run.lines_of(self.fonts, line, kinds), &text.matrix);
            self.fill(plane, &polygons, false, clips, &Paint::solid(line.fill, line.alpha));
        }
    }

    /// Fills the glyphs of a run and its lines, or strokes them with the pen: each
    /// from its outline by the matrix to the space of the image. A font whose
    /// outlines cannot be read draws nothing here.
    fn fill_glyphs(
        &mut self,
        plane: &mut Pixels,
        text: &SvgText,
        run: &TextRun,
        pen: Option<&Pen>,
        clips: &[Clip],
        paint: &Paint,
    ) {
        let mut draw = |raster: &mut Self, operations: &[PathOp], m: &Matrix| {
            if operations.is_empty() {
                return;
            }
            let polygons = match pen {
                Some(pen) => raster.strokes(operations, m, pen),
                None => raster.polygons(operations, m),
            };
            raster.fill(plane, &polygons, false, clips, paint);
        };
        draw(self, &run.own_lines(self.fonts), &text.matrix);
        let Some(id) = run.font else { return };
        let font = &self.fonts[id];
        let Some(outline) = font.program.borrow().outlines() else { return };
        let letters = match &run.letters {
            Some(letters) => std::borrow::Cow::Borrowed(letters),
            None => {
                let runes = runes_of(run.drawn());
                let clusters = clusters(&runes);
                let mut x = run.px;
                let place = |(i, cluster): (usize, &&[u32])| {
                    let letter = Letter::at(cluster.to_vec(), x, run.py);
                    x = crate::font::f(x + run.advance(font, &clusters, i));
                    letter
                };
                std::borrow::Cow::Owned(clusters.iter().enumerate().map(place).collect::<Vec<Letter>>())
            }
        };
        let size = run.font_size;
        let unit = size / font.units_per_em;
        for letter in letters.iter() {
            let at = multiply(&text.matrix, &letter.matrix());
            let drawn = |c: &&u32| !is_joiner_or_rlm(**c) && **c != 0xFEFF && !is_ignorable(**c);
            let runes: Vec<u32> = letter.text.iter().filter(drawn).copied().collect();
            let gids: Vec<i64> = runes.iter().map(|&c| font.glyph_of(c)).collect();
            let offsets = runes.iter().any(|&c| is_mark(c)).then(|| mark_offsets(font, &runes, &gids));
            let mut along = 0.0;
            for (k, (&c, &gid)) in runes.iter().zip(&gids).enumerate() {
                let (mut dx, mut dy) = (along, 0.0);
                if let Some(offsets) = &offsets {
                    dx += offsets[2 * k] as f64 * unit;
                    dy = -(offsets[2 * k + 1] as f64 * unit);
                }
                let gid = gid.max(0) as usize;
                let m = multiply(&at, &multiply(&[size, 0.0, 0.0, -size, dx, dy], &outline.matrix_of(gid)));
                self.spend(GLYPH_COST);
                let operations = self.glyph(id, &outline, gid);
                draw(self, &operations, &m);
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
    pub(crate) fn polygons(&mut self, operations: &[PathOp], m: &Matrix) -> Vec<Vec<Point>> {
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
        let start = pen.start(self.scale); // Once, for all the subpaths
        for subpath in self.flatten(operations, m) {
            for line in self.dashed(pen, start, subpath) {
                if !self.spend(16 * line.points.len() as i64) {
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
        if !self.spend(64 * points.len() as i64) {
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
    fn dashed(&mut self, pen: &Pen, (sum, first, rest): (f64, usize, f64), subpath: Subpath) -> Vec<Subpath> {
        if pen.dashes.is_empty() || (sum * self.scale).is_nan() || sum * self.scale < 0.5 {
            return vec![subpath];
        }
        let Subpath { mut points, mut corner, closed } = subpath;
        if closed {
            points.push(points[0]);
            corner.push(true);
        }
        let mut dasher = Dasher { dashes: &pen.dashes, sum, index: first, left: rest, drawn: Vec::new() };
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
    pub(crate) fn coverage(&mut self, polygons: &[Vec<Point>], even_odd: bool) -> Option<Cover> {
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
                work += (to - from) as i64;
            }
        }
        if edges.is_empty() {
            return None;
        }
        let column = |x: f64| max(0.0, min(self.width as f64, x)) as usize;
        let (x0, x1) = (column(left.floor()), column(right.ceil()));
        let (y0, y1) = (top / ROWS, bottom.div_ceil(ROWS));
        if x0 >= x1 || !self.spend(work + ((x1 - x0) * (y1 - y0)) as i64) {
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
                if !self.spend(32 * active.len() as i64) {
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
            if !self.spend(covered.cover.len() as i64) {
                return;
            }
            for (y, row) in covered.cover.chunks_exact_mut(covered.width).enumerate() {
                let inside = &inside[(covered.top + y) * self.width + covered.left..][..covered.width];
                for (value, &by) in row.iter_mut().zip(inside) {
                    *value = times((*value).into(), by.into()) as u16;
                }
            }
        }
        if !self.spend(paint.cost() * covered.cover.len() as i64) {
            return;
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
        if self.clips.len() >= MAX_CLIP_PLANES {
            self.clips.clear();
        }
        let inside = Rc::new(self.cover_of(&clip.borrow()));
        self.clips.insert(Rc::as_ptr(clip), inside.clone());
        inside
    }

    fn cover_of(&mut self, path: &SvgPath) -> Vec<u16> {
        let mut plane = self.new_pixels(false);
        let paint = Paint::solid(0, 1.0);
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
        plane.channels.swap_remove(0)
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
    pub(crate) fn blur(&mut self, channel: &mut [u16], across: f64, down: f64) {
        if channel.is_empty() {
            return;
        }
        let (width, height) = (self.width, self.height);
        self.blur_lines(channel, &boxes(across, width), [height, width], [width, 1]);
        self.blur_lines(channel, &boxes(down, height), [width, 1], [height, width]);
    }

    /// Blurs so many lines of the channel, each a step after the one before, of
    /// so many pixels, each a stride after the one before
    fn blur_lines(
        &mut self,
        channel: &mut [u16],
        boxes: &[[usize; 2]],
        [count, step]: [usize; 2],
        [size, stride]: [usize; 2],
    ) {
        if boxes.is_empty() || !self.spend((boxes.len() * (channel.len() + count * boxes[0][0])) as i64) {
            return;
        }
        // What a box spreads past the ends comes back in the next one
        let (before, after) = boxes.iter().fold((0, 0), |(before, after), bx| (before + bx[1], after + bx[0]));
        let mut line = vec![0; before + size + after];
        let mut next = line.clone();
        for i in 0..count {
            line.fill(0);
            for (to, &value) in line[before..][..size].iter_mut().zip(channel[i * step..].iter().step_by(stride)) {
                *to = value;
            }
            for &bx in boxes {
                box_blur(&mut next, &line, bx);
                std::mem::swap(&mut line, &mut next);
            }
            for (to, &value) in channel[i * step..].iter_mut().step_by(stride).zip(&line[before..][..size]) {
                *to = value;
            }
        }
    }

    /// Sets each pixel to the most of those so many pixels around it, or, to
    /// shrink what is drawn, to the least
    pub(crate) fn spread(&mut self, channel: &mut [u16], across: f64, down: f64, shrink: bool) {
        let mut line = vec![0; self.width.max(self.height)];
        if !self.spend(4 * channel.len() as i64) {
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

/// Draws the group over what is in the plane, faded by the opacity and by the
/// mask, its luminosity on black or, of one with its alpha alone, that
fn fade_into(plane: &mut Pixels, group: &Pixels, opacity: u32, mask: Option<&Pixels>) {
    for (i, &alpha) in group.channels[0].iter().enumerate() {
        if alpha == 0 {
            continue;
        }
        let mut fade = opacity;
        if let Some(mask) = mask {
            let channel = |k: usize| u32::from(mask.channels[k][i]);
            let by = if mask.channels.len() == 1 {
                channel(0)
            } else {
                (30 * channel(1) + 59 * channel(2) + 11 * channel(3) + 50) / 100
            };
            fade = times(fade, by);
        }
        let rest = ONE - times(alpha.into(), fade);
        for (channel, over) in plane.channels.iter_mut().zip(&group.channels) {
            channel[i] = ONE.min(times(channel[i].into(), rest) + times(over[i].into(), fade)) as u16;
        }
    }
}

/// The steps of a gradient
fn gradient_table(stops: &[Stop], alpha: f64) -> GradientTable {
    let mut steps = Vec::with_capacity(GRADIENT_STEPS + 1);
    let mut next = 0; // The first stop after the step
    for i in 0..=GRADIENT_STEPS {
        let t = i as f64 / GRADIENT_STEPS as f64;
        while next < stops.len() && stops[next].offset <= t {
            next += 1;
        }
        let (a, b) = (&stops[next.saturating_sub(1)], &stops[next.min(stops.len() - 1)]);
        let part = if b.offset > a.offset { (t - a.offset) / (b.offset - a.offset) } else { 0.0 };
        let mix = |from: f64, to: f64| from + part * (to - from);
        let color = [16, 8, 0].iter().fold(0, |color, shift| {
            let value = mix((a.color >> shift & 0xFF) as f64, (b.color >> shift & 0xFF) as f64);
            color << 8 | (value + 0.5).floor() as i64
        });
        steps.push((fixed(alpha * mix(a.opacity, b.opacity)), color));
    }
    GradientTable { before: (fixed(alpha * stops[0].opacity), stops[0].color & 0xFFFFFF), steps }
}

/// Copies the plane moved by whole pixels
pub(crate) fn shift(to: &mut Pixels, from: &Pixels, width: usize, height: usize, dx: f64, dy: f64) {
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
pub(crate) fn convert(plane: &mut Pixels, linear: bool) {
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
fn box_blur(to: &mut [u16], from: &[u16], [before, after]: [usize; 2]) {
    let size = (before + after + 1) as u64;
    let mut sum: u64 = from.iter().take(after.min(to.len())).map(|&v| u64::from(v)).sum();
    let count = to.len();
    for (i, to) in to.iter_mut().enumerate() {
        if i + after < count {
            sum += u64::from(from[i + after]);
        }
        if i > before {
            sum -= u64::from(from[i - before - 1]);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg_image::SvgImage;

    #[test]
    fn dashes_too_short_to_be_seen_are_a_line_in_each_subpath() {
        let image = SvgImage::new("<svg/>").unwrap();
        let mut filtering = Filtering::new(&image, &[], &[], 0);
        let mut raster = Raster::new(&[], &mut filtering, 100, 100, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 1.0);
        let pen = Pen { width: 1.0, line_cap: 0, line_join: 0, miter_limit: 4.0, dashes: vec![0.1, 0.1], phase: 0.0 };
        let start = pen.start(raster.scale);
        for _ in 0..5 {
            let line = Subpath { points: vec![[0.0, 5.0], [50.0, 5.0]], corner: vec![true, true], closed: false };
            assert_eq!(raster.dashed(&pen, start, line).len(), 1);
        }
    }
}
