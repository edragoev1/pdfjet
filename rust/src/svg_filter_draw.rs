//! What the filters of an SVG image draw: the element, its shape in one color,
//! or a picture of what is blurred, each at its place under or over the others.
//!
//! The numbers are those of Go's svgfilterdraw.go, each operation in its order.

use crate::fastfloat::is_writable;
use crate::font::{Font, FontId, f};
use crate::page::{MITER_JOIN, PageRef};
use crate::page_form::matrix_of;
use crate::svg::{Drawn, append_operations, clip_to, draw_paths, draw_picture, form_box};
use crate::svg_blend::{BlendMode, group_space};
use crate::svg_filter::{Filter, Input, Kind, Layer, Plane, Step};
use crate::svg_gradient::{bounds, finite_inverse, fraction, max, min};
use crate::svg_image::{
    Builder, Clip, Group, Matrix, NONE, SVG_MITER_LIMIT, SvgImage, SvgPath, clip_operations, multiply, new_path,
    run_clips, transform_all, viewport_length,
};
use crate::svg_path_data::{PathOp, new_path_op};
use crate::svg_picture::{Picture, PictureData};
use crate::svg_pixels::PixelStep;
use crate::svg_raster::{GradientTables, MAX_FILTER_WORK, PictureSamples, Raster};
use crate::svg_recolor::{Recolorings, Steps, ids_of, recolored, to_linear};
use crate::svg_text_path::distance;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// The most pixels of what one filter blurs: a larger one has larger pixels
const MAX_PIXELS: i64 = 2000000;
/// A pixel is an eighth of the blur, in points, but not less than the first nor
/// more than the second: a blur is smooth, and needs no more
const MIN_PIXEL: f64 = 0.2;
const MAX_PIXEL: f64 = 1.0;
/// The farthest that a filter blurs, or that what it blurs is outside the image,
/// in points
const MAX_REACH: f64 = 2000.0;

/// The filter of an element, and the user space of the element: its matrix to
/// the space of the image and its viewport
#[derive(Clone)]
pub(crate) struct ElementFilter {
    pub(crate) filter: Rc<Filter>,
    pub(crate) matrix: Matrix,
    pub(crate) viewport: [f64; 2],
    /// What it does not paint, but is in its bounding box
    pub(crate) unpainted: Vec<Clip>,
    /// A number of its own, and of its copies until one of them is moved
    id: u64,
    /// What the filters it is in do to the colors it draws
    pub(crate) recolor: Steps,
    parts: Parts,
}

/// What the filter draws, once it is drawn, for the fonts it was drawn with, by
/// what the filters it is in do to its colors. Copies of an image, and of its
/// element in new colors, share it, until one of them is scaled.
type Parts = Rc<RefCell<HashMap<Vec<u64>, (Rc<FilterKey>, Rc<Vec<FilterPart>>)>>>;

/// What a filter draws depends on, but for the size of the image: the fonts of
/// its text, and, of an image with a switch, which one drawing it is
pub(crate) struct FilterKey {
    fonts: Vec<Option<(Arc<[u8]>, bool)>>,
    drawing: Option<u64>,
}

impl PartialEq for FilterKey {
    fn eq(&self, other: &FilterKey) -> bool {
        let same = |a: &Option<(Arc<[u8]>, bool)>, b: &Option<(Arc<[u8]>, bool)>| match (a, b) {
            (Some(a), Some(b)) => a.1 == b.1 && (Arc::ptr_eq(&a.0, &b.0) || a.0 == b.0),
            (None, None) => true,
            _ => false,
        };
        self.drawing == other.drawing
            && self.fonts.len() == other.fonts.len()
            && self.fonts.iter().zip(&other.fonts).all(|(a, b)| same(a, b))
    }
}

/// What an image has drawn of its filters: the key, the work of them, the
/// pictures, one for all that are the same, and what they gave other colors
pub(crate) struct Filtering {
    key: Rc<FilterKey>,
    pub(crate) work: i64,
    pictures: HashMap<Vec<u8>, Rc<PictureData>>,
    recolorings: Recolorings,
    /// What the filters draw, by their numbers, in the user space of each
    extents: HashMap<u64, Bounds>,
    pub(crate) gradient_tables: GradientTables,
    /// The pixels of the pictures, by their numbers, or None for those that
    /// cannot be read
    pub(crate) samples: HashMap<u64, (Rc<PictureData>, Option<Rc<PictureSamples>>)>,
    /// Takes the colors of the masks that are in linear RGB to it
    to_linear: Option<Steps>,
    /// How much the image was scaled, and whether its size has units
    pub(crate) factor: f64,
    pub(crate) has_units: bool,
}

/// What a layer of a filter draws: the element, or its shape in one color,
/// moved, or a picture of what is blurred
#[derive(Clone)]
#[cfg_attr(test, derive(Debug))]
pub(crate) struct FilterPart {
    pub(crate) graphic: bool,
    /// What is done to the colors of the element, one after the other
    pub(crate) recolor: Steps,
    pub(crate) color: i64,
    pub(crate) alpha: f64,
    pub(crate) dx: f64,
    pub(crate) dy: f64,
    /// Kind::In or Kind::Out, by the shape of the element, or None
    pub(crate) cut: Option<Kind>,
    /// The box of the filter, when it cuts the element
    pub(crate) region: Option<Vec<PathOp>>,
    pub(crate) picture: Option<Picture>,
    /// How it is mixed with the parts under it, or ""
    pub(crate) blend: BlendMode,
}

/// A layer that needs a picture, once it is drawn
enum Blurred {
    Drawn,
    Nothing,
    /// The image has more to draw than MAX_FILTER_WORK
    Spent,
}

impl ElementFilter {
    pub(crate) fn new(filter: Rc<Filter>, matrix: Matrix, viewport: [f64; 2], unpainted: Vec<Clip>) -> ElementFilter {
        let (recolor, parts) = (Vec::new(), Parts::default());
        ElementFilter { filter, matrix, viewport, unpainted, id: next_id(), recolor, parts }
    }

    /// Forgets what it drew, as what it draws was changed
    pub(crate) fn forget(&mut self) {
        self.parts = Parts::default();
        self.id = next_id();
    }

    /// Whether a step of it blends its layers
    pub(crate) fn blends(&self) -> bool {
        self.filter.blends
    }

    /// What it drew
    #[cfg(test)]
    pub(crate) fn drawn_parts(&self) -> Vec<FilterPart> {
        self.parts.borrow().values().flat_map(|(_, parts)| parts.to_vec()).collect()
    }

    /// Moves the user space of the element by the matrix
    pub(crate) fn transform(&mut self, m: &Matrix) {
        self.matrix = multiply(m, &self.matrix);
        self.forget();
    }
}

fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Filtering {
    /// For a drawing of the image in the fonts, after the work given
    pub(crate) fn new(image: &SvgImage, fonts: &[Font], used: &[Option<FontId>], work: i64) -> Filtering {
        // An image with no filter needs no key
        let fonts_of = |id: &Option<FontId>| id.map(|id| (fonts[id].program.borrow().font.clone(), fonts[id].kerns()));
        let used = if image.has_filters() { used } else { &[] };
        let drawing = image.has_switches().then(next_id);
        let key = Rc::new(FilterKey { fonts: used.iter().map(fonts_of).collect(), drawing });
        Filtering {
            key,
            work,
            pictures: HashMap::new(),
            recolorings: Recolorings::new(image.recolored.clone()),
            extents: HashMap::new(),
            gradient_tables: HashMap::new(),
            samples: HashMap::new(),
            to_linear: None,
            factor: image.factor(),
            has_units: image.has_units(),
        }
    }

    /// What the mask of the group draws, in linear RGB, whose luminance is the
    /// mask then, when it says so
    pub(crate) fn mask_of<'p>(&mut self, group: &Group, mask: &'p [Clip]) -> Cow<'p, [Clip]> {
        if !group.mask_linear {
            return Cow::Borrowed(mask);
        }
        let steps = self.to_linear.get_or_insert_with(to_linear).clone();
        self.recolorings.paths(&steps, mask, &mut self.work)
    }

    /// The box of the paths taken by the matrix, with their strokes or without
    pub(crate) fn extent(&mut self, fonts: &[Font], paths: &[Clip], m: &Matrix, strokes: bool) -> Bounds {
        let mut result = Bounds::NONE;
        for path in paths {
            let path = path.borrow();
            if !path.is_chosen() || path.outside && !strokes {
                continue;
            }
            if let Some(group) = &path.group {
                result = result.with(match &path.filter {
                    Some(element) if strokes => self.filtered_extent(fonts, element, &group.paths, m),
                    _ => self.extent(fonts, &group.paths, m, strokes),
                });
                continue;
            }
            self.work += 1 + path.operations.len() as i64;
            let mut width = 0.0;
            if path.stroke != NONE {
                width = path.stroke_width / 2.0;
                if path.line_join == MITER_JOIN {
                    width *= max(1.0, path.miter_limit);
                }
            }
            let mut operations;
            if let Some(text) = &path.text {
                let text = text.borrow();
                operations = Vec::new();
                width = 0.0;
                for run in text.runs.iter().filter(|run| run_clips(run)) {
                    let Some(font) = run.font.map(|id| &fonts[id]) else { continue };
                    for (x, y) in run.corners(font.get_ascent(run.font_size), font.get_descent(run.font_size)) {
                        operations.push(new_path_op('L', x, y));
                    }
                    if run.stroke != NONE {
                        width = max(width, run.stroke_width * SVG_MITER_LIMIT / 2.0);
                    }
                }
                transform_all(&text.matrix, &mut operations);
                width *= distance(text.matrix[0], text.matrix[1]);
            } else {
                operations = path.operations.clone();
            }
            transform_all(m, &mut operations);
            if let Some((x0, y0, x1, y1)) = bounds(&operations) {
                let mut own = Bounds([x0, y0, x1, y1]);
                if strokes && width > 0.0 {
                    own = own.wider(width * distance(m[0], m[2]), width * distance(m[1], m[3]));
                }
                result = result.with(own);
            }
        }
        result
    }

    /// The bounding box of the element, in its user space, or None for one of
    /// nothing whose filter needs one
    pub(crate) fn bounds_of(
        &mut self,
        fonts: &[Font],
        element: &ElementFilter,
        paths: &[Clip],
        inverse: &Matrix,
    ) -> Option<Bounds> {
        let painted = self.extent(fonts, paths, inverse, false);
        let bx = painted.with(self.extent(fonts, &element.unpainted, inverse, false));
        if bx.0[0] > bx.0[2] {
            return element.filter.user_space.then_some(Bounds([0.0; 4]));
        }
        Some(bx)
    }

    /// The box, taken by the matrix, of what the filter of an element draws
    fn filtered_extent(&mut self, fonts: &[Font], element: &ElementFilter, paths: &[Clip], m: &Matrix) -> Bounds {
        let region = match self.extents.get(&element.id) {
            Some(&region) => region,
            None => {
                // Once, as filters can be in filters
                let region = self.drawn_region(fonts, element, paths).unwrap_or(Bounds::NONE);
                self.extents.insert(element.id, region);
                region
            }
        };
        if region.is_empty() { Bounds::NONE } else { region.around(&multiply(m, &element.matrix)) }
    }

    /// The box of what the filter draws, in the user space of the element
    fn drawn_region(&mut self, fonts: &[Font], element: &ElementFilter, paths: &[Clip]) -> Option<Bounds> {
        let filter = &element.filter;
        let inverse = finite_inverse(&element.matrix).filter(|_| !filter.steps.is_empty())?;
        let bx = self.bounds_of(fonts, element, paths, &inverse)?;
        let region = filter.region_of(element, bx)?;
        if filter.unbounded {
            let source = self.extent(fonts, paths, &inverse, true);
            return Some(filter.list_box(element, bx, source));
        }
        Some(region)
    }

    /// Where the pixels are of the box, in the user space of the filter of the
    /// path, or None for one of no size. The pixel is in points, and larger once
    /// there is much to draw, of a cost for each pixel, or many channels are
    /// kept, so that an image of many is drawn still.
    pub(crate) fn place_of(
        &self,
        element: &ElementFilter,
        bx: Bounds,
        mut pixel: f64,
        cost: i64,
        channels: i64,
    ) -> Option<RasterPlace> {
        let m = &element.matrix;
        let bx = bx.0;
        let (across, down) = (distance(m[0], m[1]), distance(m[2], m[3]));
        let (w, h) = ((bx[2] - bx[0]) * across, (bx[3] - bx[1]) * down);
        let left = MAX_FILTER_WORK / 10 * 9 - self.work;
        let most = 1024.max(MAX_PIXELS.min(left / cost).min(MAX_LIVE_PIXELS / channels.max(1))) as f64;
        pixel = max(pixel, (w * h / most).sqrt());
        pixel = max(pixel, max(w, h) / most);
        let inverse = finite_inverse(m).filter(|_| w > 0.0 && h > 0.0 && !pixel.is_infinite())?;
        let unit = [across / pixel, down / pixel];
        Some(RasterPlace {
            unit,
            scale: 1.0 / pixel,
            width: (w / pixel).ceil() as usize,
            height: (h / pixel).ceil() as usize,
            matrix: multiply(&[unit[0], 0.0, 0.0, unit[1], -bx[0] * unit[0], -bx[1] * unit[1]], &inverse),
        })
    }
}

/// The most pixels of channels that are kept at a time, in WebAssembly, whose
/// memory is smaller, fewer
#[cfg(not(target_arch = "wasm32"))]
const MAX_LIVE_PIXELS: i64 = 64000000;
#[cfg(target_arch = "wasm32")]
const MAX_LIVE_PIXELS: i64 = 16000000;

/// Where the pixels of a filter are, and how many
pub(crate) struct RasterPlace {
    unit: [f64; 2],
    scale: f64,
    width: usize,
    height: usize,
    matrix: Matrix,
}

impl RasterPlace {
    pub(crate) fn raster<'a>(&self, fonts: &'a [Font], filtering: &'a mut Filtering, outer_clips: usize) -> Raster<'a> {
        let mut raster = Raster::new(fonts, filtering, self.width, self.height, self.matrix, self.scale);
        (raster.unit, raster.outer_clips) = (self.unit, outer_clips);
        raster
    }

    /// The matrix from the unit square to the pixels in the box, in the space of
    /// the image
    fn picture_matrix(&self, m: &Matrix, bx: Bounds) -> Matrix {
        let (w, h) = (self.width as f64 / self.unit[0], self.height as f64 / self.unit[1]);
        multiply(m, &[w, 0.0, 0.0, h, bx.0[0], bx.0[1]])
    }
}

/// How many groups are in one another in the paths, each of which has pixels of
/// its own as it is drawn
pub(crate) fn nesting(paths: &[Clip]) -> i64 {
    let deep = |path: &Clip| {
        path.borrow()
            .group
            .as_ref()
            .map_or(0, |group| 1 + nesting(&group.paths).max(group.mask.as_ref().map_or(0, |mask| nesting(mask))))
    };
    paths.iter().map(deep).max().unwrap_or(0)
}

impl Filter {
    /// The region of the filter for an element of the bounding box, in its user
    /// space, or None for one of no size
    pub(crate) fn region_of(&self, element: &ElementFilter, bx: Bounds) -> Option<Bounds> {
        if self.unbounded {
            return Some(Bounds::ALL);
        }
        let bx = bx.0;
        let (width, height) = (bx[2] - bx[0], bx[3] - bx[1]);
        let [x, y, w, h] = if self.user_space {
            let [vw, vh] = element.viewport;
            [
                viewport_length(Some(&self.x), vw, -0.1 * vw, self.font_size),
                viewport_length(Some(&self.y), vh, -0.1 * vh, self.font_size),
                viewport_length(Some(&self.w), vw, 1.2 * vw, self.font_size),
                viewport_length(Some(&self.h), vh, 1.2 * vh, self.font_size),
            ]
        } else {
            if !(width > 0.0 && height > 0.0) {
                return None;
            }
            [
                bx[0] + width * fraction(&self.x, -0.1),
                bx[1] + height * fraction(&self.y, -0.1),
                width * fraction(&self.w, 1.2),
                height * fraction(&self.h, 1.2),
            ]
        };
        (w > 0.0 && h > 0.0).then_some(Bounds([x, y, x + w, y + h]))
    }

    /// The work of the steps for each pixel that is more than that of others
    pub(crate) fn cost(&self) -> i64 {
        let of = |step: &Step| match &*step.pixels {
            PixelStep { convolve: Some(c), .. } => 4 * c.kernel.len() as i64,
            PixelStep { noise: Some(noise), .. } => 80 * noise.octaves,
            PixelStep { light: Some(_), .. } => 60,
            _ => 0,
        };
        self.steps.iter().map(of).sum()
    }

    /// The box that what the filter draws is in, or an endless one
    pub(crate) fn drawn_box(&self, element: &ElementFilter, bx: Bounds, source: Bounds, pixel: [f64; 2]) -> Bounds {
        if self.unbounded || self.exact {
            return self.list_box(element, bx, source);
        }
        match self.reach(bx.0[2] - bx.0[0], bx.0[3] - bx.0[1]) {
            Some((x, y)) if !source.is_empty() => source.wider(x + pixel[0], y + pixel[1]),
            _ => Bounds::ALL,
        }
    }

    /// How far the steps bring the element itself
    fn source_reach(&self, width: f64, height: f64) -> (f64, f64) {
        let (scale_x, scale_y) = if self.in_box { (width, height) } else { (1.0, 1.0) };
        let (mut x, mut y) = (0.0, 0.0);
        for step in self.steps.iter().filter(|step| step.moves_source()) {
            let (mut dx, mut dy) = (0.0, 0.0);
            if !matches!(step.inputs[0], Input::Step(_)) && step.reach(scale_x, scale_y, &mut dx, &mut dy).is_some() {
                (x, y) = (max(x, dx), max(y, dy));
            }
        }
        (x, y)
    }

    /// The box of all that the steps of a list of filters draw: each filter in
    /// its region, and each function around what it is of
    fn list_box(&self, element: &ElementFilter, bx: Bounds, source: Bounds) -> Bounds {
        let (mut all, mut last) = (source, source);
        for step in &self.steps {
            if let Some(own) = &step.region {
                last = own.region_of(element, bx).unwrap_or(Bounds::NONE);
            } else {
                let (mut x, mut y) = (0.0, 0.0);
                if step.reach(1.0, 1.0, &mut x, &mut y).is_some() && !last.is_empty() {
                    last = last.wider(x + 1.0, y + 1.0);
                }
            }
            all = all.with(last);
        }
        all
    }
}

/// A rectangle, from its left and top to its right and bottom
#[derive(Clone, Copy)]
pub(crate) struct Bounds(pub(crate) [f64; 4]);

impl Bounds {
    /// The box of nothing
    pub(crate) const NONE: Bounds = Bounds([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]);
    /// An endless box
    pub(crate) const ALL: Bounds = Bounds([f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY]);

    /// Whether the other is in the box
    pub(crate) fn contains(self, other: Bounds) -> bool {
        let (a, b) = (self.0, other.0);
        other.is_empty() || b[0] >= a[0] && b[1] >= a[1] && b[2] <= a[2] && b[3] <= a[3]
    }

    pub(crate) fn is_empty(&self) -> bool {
        !(self.0[0] < self.0[2] && self.0[1] < self.0[3])
    }

    /// The box around both
    pub(crate) fn with(self, other: Bounds) -> Bounds {
        let (a, b) = (self.0, other.0);
        Bounds([min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3])])
    }

    /// What is in both
    pub(crate) fn within(self, other: Bounds) -> Bounds {
        let (a, b) = (self.0, other.0);
        Bounds([max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3])])
    }

    /// The box that much wider on each side
    pub(crate) fn wider(self, x: f64, y: f64) -> Bounds {
        let b = self.0;
        Bounds([b[0] - x, b[1] - y, b[2] + x, b[3] + y])
    }

    fn moved(self, x: f64, y: f64) -> Bounds {
        let b = self.0;
        Bounds([b[0] + x, b[1] + y, b[2] + x, b[3] + y])
    }

    /// The box around the box taken by the matrix
    pub(crate) fn around(self, m: &Matrix) -> Bounds {
        let b = self.0;
        let mut result = Bounds::NONE;
        for x in [b[0], b[2]] {
            for y in [b[1], b[3]] {
                let (px, py) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
                result = result.with(Bounds([px, py, px, py]));
            }
        }
        result
    }

    /// The part of the line from p to q that is in the box, from 0 to 1, or
    /// from 1 to 0 for none
    pub(crate) fn along(self, p: [f64; 2], q: [f64; 2]) -> (f64, f64) {
        let (mut t0, mut t1) = (0.0, 1.0);
        for k in 0..2 {
            let change = q[k] - p[k];
            if change == 0.0 {
                if p[k] < self.0[k] || p[k] > self.0[k + 2] {
                    return (1.0, 0.0);
                }
                continue;
            }
            let (a, b) = ((self.0[k] - p[k]) / change, (self.0[k + 2] - p[k]) / change);
            (t0, t1) = (max(t0, min(a, b)), min(t1, max(a, b)));
        }
        (t0, t1)
    }

    /// The box as a path, taken by the matrix
    pub(crate) fn operations(self, m: &Matrix) -> Vec<PathOp> {
        let bx = self.0;
        let mut b = Builder::default();
        for (i, (cx, cy)) in [(bx[0], bx[1]), (bx[2], bx[1]), (bx[2], bx[3]), (bx[0], bx[3])].into_iter().enumerate() {
            let (x, y) = (m[0] * cx + m[2] * cy + m[4], m[1] * cx + m[3] * cy + m[5]);
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        b.close_path();
        b.operations
    }
}

/// Whether there is a text in the paths
fn has_text(paths: &[Clip]) -> bool {
    paths
        .iter()
        .map(|path| path.borrow())
        .filter(|path| path.is_chosen())
        .any(|path| path.text.is_some() || path.group.as_ref().is_some_and(|group| has_text(&group.paths)))
}

/// Whether nothing of what the paths draw is see-through
fn are_opaque(paths: &[Clip]) -> bool {
    paths.iter().map(|path| path.borrow()).filter(|path| path.is_chosen()).all(|path| {
        if let Some(group) = &path.group {
            path.filter.is_none() && group.mask.is_none() && group.opacity >= 1.0 && are_opaque(&group.paths)
        } else if let Some(text) = &path.text {
            text.borrow().runs.iter().all(|run| {
                (run.fill == NONE || run.fill_alpha >= 1.0 && run.fill_pattern.is_none())
                    && (run.stroke == NONE || run.stroke_alpha >= 1.0 && run.stroke_pattern.is_none())
                    && [&run.fill_gradient, &run.stroke_gradient]
                        .into_iter()
                        .flatten()
                        .all(|gradient| gradient.is_opaque())
            })
        } else if let Some(picture) = &path.picture {
            let image = &picture.data.image;
            path.fill_alpha >= 1.0 && image.alpha.is_none() && image.color_key_mask.is_none()
        } else {
            let fill = path.gradient.as_ref().is_some_and(|gradient| gradient.mask.is_some());
            let stroke = path.stroke_gradient.as_ref().is_some_and(|gradient| gradient.mask.is_some());
            (path.fill == NONE || path.fill_alpha >= 1.0 && path.pattern.is_none() && !fill)
                && (path.stroke == NONE || path.stroke_alpha >= 1.0 && path.stroke_pattern.is_none() && !stroke)
        }
    })
}

/// Whether all that the paths draw is in one color, which is then in found, or
/// NONE when nothing is drawn; found is the color so far
fn is_one_color(paths: &[Clip], found: &mut i64) -> bool {
    let same = |color: i64, only: bool, found: &mut i64| {
        if color == NONE {
            return true;
        }
        if !only || *found != NONE && *found != color {
            return false;
        }
        *found = color;
        true
    };
    paths.iter().map(|path| path.borrow()).filter(|path| path.is_chosen()).all(|path| {
        if path.filter.is_some() {
            false
        } else if let Some(group) = &path.group {
            is_one_color(&group.paths, found)
        } else if let Some(text) = &path.text {
            text.borrow().runs.iter().all(|run| {
                same(run.fill, run.fill_gradient.is_none() && run.fill_pattern.is_none(), found)
                    && same(run.stroke, run.stroke_gradient.is_none() && run.stroke_pattern.is_none(), found)
            })
        } else if path.picture.is_some() {
            false
        } else {
            same(path.fill, path.gradient.is_none() && path.pattern.is_none(), found)
                && same(path.stroke, path.stroke_gradient.is_none() && path.stroke_pattern.is_none(), found)
        }
    })
}

/// The plane as the shape of the element moved, by how much across and down, and
/// faded, by which alpha, which needs no picture, or None for another
fn sharp(plane: &Plane, opaque: bool) -> Option<(f64, f64, f64)> {
    match (plane.kind, &plane.a) {
        (Kind::Source, _) => Some((0.0, 0.0, 1.0)),
        (Kind::Offset, Some(a)) => {
            let (dx, dy, alpha) = sharp(a, opaque)?;
            Some((dx + plane.x, dy + plane.y, alpha))
        }
        (Kind::Scale, Some(a)) if plane.k[1] == 0.0 && plane.k[0] >= 0.0 && (plane.k[0] <= 1.0 || opaque) => {
            let (dx, dy, alpha) = sharp(a, opaque)?;
            Some((dx, dy, min(1.0, alpha * plane.k[0])))
        }
        _ => None,
    }
}

/// The boxes of the planes that a layer is made of, each found once however
/// many are made of it
struct Extents {
    source: Bounds,
    region: Bounds,
    boxes: HashMap<*const Plane, Bounds>,
    /// Around all of them
    all: Bounds,
    /// The smallest blur, in points
    least: f64,
    /// The points in a unit
    across: f64,
    down: f64,
}

impl Extents {
    /// The box of what is drawn in the plane
    fn of(&mut self, plane: &Rc<Plane>) -> Bounds {
        if let Some(&found) = self.boxes.get(&Rc::as_ptr(plane)) {
            return found;
        }
        let zero = Bounds([0.0; 4]);
        let a = plane.a.as_ref().map_or(zero, |a| self.of(a));
        let b = plane.b.as_ref().map_or(zero, |b| self.of(b));
        let result = match plane.kind {
            Kind::Source => self.source,
            Kind::Flood => self.region,
            Kind::Offset => a.moved(plane.x, plane.y),
            Kind::Blur => {
                for deviation in [plane.x * self.across, plane.y * self.down] {
                    if deviation > 0.0 {
                        self.least = min(self.least, deviation);
                    }
                }
                a.wider(3.0 * plane.x, 3.0 * plane.y)
            }
            Kind::Spread if plane.k[0] == 0.0 => a.wider(plane.x, plane.y),
            Kind::Scale if plane.k[1] > 0.0 => self.region,
            Kind::In => a.within(b),
            Kind::Arithmetic if plane.k[3] > 0.0 => self.region,
            Kind::Arithmetic => a.with(b),
            _ => a,
        };
        if !result.is_empty() {
            self.all = self.all.with(result);
        }
        self.boxes.insert(Rc::as_ptr(plane), result);
        result
    }
}

/// What is drawn of a filter, or None to draw the element as it is
fn filter_parts(
    fonts: &[Font],
    image: &SvgImage,
    path: &SvgPath,
    in_tile: bool,
    filtering: &mut Filtering,
) -> Option<Vec<FilterPart>> {
    let (element, group) = (path.filter.as_ref()?, path.group.as_ref()?);
    let inverse = finite_inverse(&element.matrix)?;
    let filter = &element.filter;
    if filter.steps.is_empty() {
        return Some(Vec::new()); // A filter of nothing draws nothing
    }
    let Some(bx) = filtering.bounds_of(fonts, element, &group.paths, &inverse) else {
        return Some(Vec::new()); // Nothing is drawn
    };
    let (width, height) = (bx.0[2] - bx.0[0], bx.0[3] - bx.0[1]);
    let source = filtering.extent(fonts, &group.paths, &inverse, true);
    let mut visible = Bounds([-MAX_REACH, -MAX_REACH, 14400.0, 14400.0]);
    if !in_tile && image.width() > 0.0 && image.height() > 0.0 {
        visible = Bounds([0.0, 0.0, image.width(), image.height()]).wider(MAX_REACH, MAX_REACH);
    }
    let Some(whole) = filter.region_of(element, bx) else {
        return Some(Vec::new()); // One of no size draws nothing
    };
    let region = whole.within(visible.around(&inverse));
    let opaque = are_opaque(&group.paths);
    let place = Place { source, bounds: bx, region, whole, size: [width, height], in_tile };
    let layers = filter.layers(width, height, opaque);
    // A text stays one, though its shadow is then mixed with it in sRGB
    if (!layers.exact || layers.mixes && !has_text(&group.paths))
        && let Some(part) = pixel_layer(fonts, image, path, &place, filtering)
    {
        return Some(part.into_iter().collect());
    }
    if !layers.ok {
        return None;
    }
    let layers = layers.drawn;
    let m = element.matrix;
    let (across, down) = (distance(m[0], m[1]), distance(m[2], m[3])); // Points in a unit
    let mut covered = false; // By the element itself, drawn after the layer
    let mut parts = Vec::with_capacity(layers.len());
    for layer in layers.iter().rev() {
        let mut part = FilterPart { graphic: layer.graphic, blend: layer.blend, ..FilterPart::plain() };
        if layer.graphic {
            part.recolor = [&layer.recolor[..], &element.recolor].concat();
        } else {
            part.color = recolored(&element.recolor, layer.color);
        }
        let mut plane = &layer.plane;
        if let (Kind::In | Kind::Out, Some(a), Some(b)) = (plane.kind, &plane.a, &plane.b)
            && sharp(b, opaque) == Some((0.0, 0.0, 1.0))
        {
            part.cut = Some(plane.kind);
            plane = a;
            if part.cut == Some(Kind::Out) && covered && opaque {
                part.cut = None;
            }
        }
        let Some((dx, dy, alpha)) = sharp(plane, opaque) else {
            match blur_layer(fonts, &place, path, layer, plane, filtering, &mut part) {
                Blurred::Spent => return Some(Vec::new()),
                Blurred::Nothing => {}
                Blurred::Drawn => parts.push(part),
            }
            continue;
        };
        if alpha == 0.0 {
            continue;
        }
        part.alpha = alpha;
        part.dx = m[0] * dx + m[2] * dy;
        part.dy = m[1] * dx + m[3] * dy;
        let moved = source.moved(dx, dy).0;
        let inside = region.wider(0.01 / across, 0.01 / down).0;
        if moved[0] < inside[0] || moved[1] < inside[1] || moved[2] > inside[2] || moved[3] > inside[3] {
            part.region = Some(region.operations(&m));
        }
        let whole = dx == 0.0 && dy == 0.0 && alpha == 1.0 && part.cut.is_none() && part.blend.is_empty();
        covered = covered || part.graphic && whole;
        parts.push(part);
    }
    parts.reverse();
    if let Some(first) = parts.first_mut() {
        first.blend = ""; // There is nothing under it
    }
    Some(parts)
}

/// Where a filter draws, in the user space of the element: the box of the element
/// with its strokes, its bounding box, and the region of the filter, what of it
/// can be seen and all of it
struct Place {
    source: Bounds,
    bounds: Bounds,
    region: Bounds,
    whole: Bounds,
    size: [f64; 2],
    in_tile: bool,
}

/// Draws all of the filter as a picture, for one whose layers are not what it
/// is, or returns None when it cannot, as with a JPEG, which is not decoded.
/// There is no part of a filter that draws nothing, or of an image with more to
/// draw than MAX_FILTER_WORK.
fn pixel_layer(
    fonts: &[Font],
    image: &SvgImage,
    path: &SvgPath,
    place: &Place,
    filtering: &mut Filtering,
) -> Option<Option<FilterPart>> {
    let (element, group) = (path.filter.as_ref()?, path.group.as_ref()?);
    let (m, filter) = (&element.matrix, &element.filter);
    let pixel = [1.0 / distance(m[0], m[1]), 1.0 / distance(m[2], m[3])];
    let mut bx = place.region.within(filter.drawn_box(element, place.bounds, place.source, pixel));
    // The part of the element outside the region that a step moves or blurs into it
    let (x, y) = filter.source_reach(place.size[0], place.size[1]);
    if x > 0.0 || y > 0.0 {
        let around = bx.wider(x + pixel[0], y + pixel[1]).within(place.source);
        if !bx.is_empty() && !around.is_empty() {
            bx = bx.with(around);
        }
    }
    let (w, h) = (image.width(), image.height());
    if !place.in_tile && w > 0.0 && h > 0.0 {
        // What is farther out of the image than it is large is not seen
        bx = bx.within(Bounds([0.0, 0.0, w, h]).wider(w, h).around(&finite_inverse(m)?));
    }
    if bx.is_empty() {
        return Some(None);
    }
    let planes = 4 * (3 + filter.steps.len() as i64 + nesting(&group.paths));
    let pixels = filtering.place_of(element, bx, FILTER_PIXEL, 64 * planes + filter.cost(), planes)?;
    let mut raster = pixels.raster(fonts, filtering, path.clips.len());
    let whole = if filter.unbounded { bx } else { place.whole };
    let plane = raster.filtered(element, &group.paths, place.bounds, whole);
    if raster.spent {
        return Some(None);
    }
    if raster.unread {
        return None;
    }
    let Some(data) = plane.and_then(|plane| raster.picture(&plane, 0)) else { return Some(None) };
    let picture = Picture { data: PictureData::new(data), matrix: pixels.picture_matrix(m, bx) };
    Some(Some(FilterPart { graphic: false, picture: Some(picture), ..FilterPart::plain() }))
}

/// A pixel of a filter that is drawn as pixels, in points
const FILTER_PIXEL: f64 = 0.25;

/// Draws a layer that needs a picture, as the part
fn blur_layer(
    fonts: &[Font],
    place: &Place,
    path: &SvgPath,
    layer: &Layer,
    plane: &Rc<Plane>,
    filtering: &mut Filtering,
    part: &mut FilterPart,
) -> Blurred {
    let (Some(element), Some(group)) = (&path.filter, &path.group) else { return Blurred::Nothing };
    let (m, region) = (&element.matrix, place.region);
    let (across, down) = (distance(m[0], m[1]), distance(m[2], m[3]));
    let mut extents = Extents {
        source: place.source,
        region,
        boxes: HashMap::new(),
        all: Bounds::NONE,
        least: f64::INFINITY,
        across,
        down,
    };
    let drawn = extents.of(plane).within(region);
    filtering.work += 64 * extents.boxes.len() as i64; // Though nothing may be drawn
    if drawn.is_empty() {
        return Blurred::Nothing;
    }
    let mut bx = extents.all.within(region);
    if !region.contains(place.source) {
        // What is outside the region and is blurred or moved into it is drawn too
        let (x, y) = element.filter.source_reach(place.size[0], place.size[1]);
        if x > 0.0 || y > 0.0 {
            bx = extents.all.within(region.wider(x + 1.0 / across, y + 1.0 / down));
            part.region = Some(region.operations(m));
        }
    }
    if bx.is_empty() {
        return Blurred::Nothing;
    }
    let mut pixel = extents.least / 8.0;
    if pixel == f64::INFINITY {
        pixel = 0.25; // It is not blurred, but grown or put together
    }
    pixel = max(MIN_PIXEL, min(MAX_PIXEL, pixel));
    let mut colored = layer.graphic;
    let paths = filtering.recolorings.paths(&part.recolor, &group.paths, &mut filtering.work);
    if colored {
        let mut one = NONE;
        if is_one_color(&paths, &mut one) {
            part.color = one;
            colored = false;
        }
    }
    // Coarser once there is much of it, so that an image of many is drawn still
    let mut cost = 64 * extents.boxes.len() as i64;
    let mut channels = extents.boxes.len() as i64 + 2 + nesting(&group.paths);
    if colored {
        cost *= 4;
        channels *= 4;
    }
    let Some(pixels) = filtering.place_of(element, bx, pixel, cost, channels) else { return Blurred::Nothing };
    let mut raster = pixels.raster(fonts, filtering, path.clips.len());
    let drawn = raster.drawn_plane(plane, &paths, colored);
    if raster.spent {
        return Blurred::Spent;
    }
    if raster.unread {
        // A picture blurred in its own colors is drawn as it is
        part.graphic = true;
        part.region = Some(region.operations(m));
        return Blurred::Drawn;
    }
    let Some(image) = raster.picture(&drawn, part.color) else { return Blurred::Nothing };
    // One for all that are the same, as those of the pins of a map
    let data = match (&image.palette, &image.alpha) {
        (Some(palette), Some(alpha)) => {
            let key = [&image.pixel_width.to_be_bytes(), &image.pixel_height.to_be_bytes(), &palette[..], alpha];
            filtering.pictures.entry(key.concat()).or_insert_with(|| PictureData::new(image)).clone()
        }
        _ => PictureData::new(image),
    };
    part.graphic = false;
    part.picture = Some(Picture { data, matrix: pixels.picture_matrix(m, bx) });
    Blurred::Drawn
}

impl FilterPart {
    /// The element as it is
    fn plain() -> FilterPart {
        FilterPart {
            graphic: true,
            recolor: Vec::new(),
            color: 0,
            alpha: 1.0,
            dx: 0.0,
            dy: 0.0,
            cut: None,
            region: None,
            picture: None,
            blend: "",
        }
    }

    fn is_plain(&self) -> bool {
        self.graphic
            && self.dx == 0.0
            && self.dy == 0.0
            && self.alpha == 1.0
            && self.cut.is_none()
            && self.region.is_none()
            && self.blend.is_empty()
    }
}

/// The work of a part of a filter that is drawn, for the forms and the masks
/// that are written for it
const PART_COST: i64 = 8000;

const TOO_MANY_FILTERS: &str = "The shadows and the blurs of the SVG are too many to draw.";

/// drawFilter: an element with a filter, its layers from the bottom. What is
/// blurred is drawn once however many pages have the image.
pub(crate) fn draw_filter(p: &mut PageRef, image: &SvgImage, path: &SvgPath, drawn: &mut Drawn) {
    let (Some(element), Some(group)) = (&path.filter, &path.group) else { return };
    let filtering = &mut drawn.filtering;
    if filtering.work > MAX_FILTER_WORK {
        return; // It failed: what is left is not worked through
    }
    let steps = ids_of(&element.recolor);
    let kept = element.parts.borrow().get(&steps).filter(|(key, _)| *key == filtering.key).map(|(_, p)| p.clone());
    let made = kept.is_none();
    let parts = kept.unwrap_or_else(|| {
        let parts = filter_parts(p.fonts, image, path, drawn.in_tile, filtering);
        let plain = || vec![FilterPart { recolor: element.recolor.clone(), ..FilterPart::plain() }];
        Rc::new(parts.unwrap_or_else(plain))
    });
    for part in parts.iter().filter(|part| part.graphic) {
        // Counted, and made once for this drawing
        filtering.recolorings.paths(&part.recolor, &group.paths, &mut filtering.work);
    }
    if made {
        filtering.work += parts.len() as i64 * (PART_COST + 20 * clip_operations(&path.clips));
    }
    if filtering.work > MAX_FILTER_WORK {
        p.core.fail(TOO_MANY_FILTERS);
        return;
    }
    if made {
        element.parts.borrow_mut().insert(steps, (filtering.key.clone(), parts.clone()));
    }
    let (mut uses, mut dx, mut dy) = (0, 0.0, 0.0);
    let mut own = false; // The element is drawn in its own colors, or its shape is
    for part in parts.iter() {
        uses += usize::from(part.picture.is_none()) + usize::from(part.cut.is_some());
        own |= part.cut.is_some() || part.picture.is_none() && part.recolor.is_empty();
        (dx, dy) = (max(dx, part.dx.abs()), max(dy, part.dy.abs()));
    }
    let plain = parts.iter().find(|part| part.is_plain());
    if uses == 1 && plain.is_some() && !path.isolated {
        uses = 0; // Drawn as it is, with no form
    }
    let draw = |p: &mut PageRef, drawn: &mut Drawn, recolor: &Steps| {
        let filtering = &mut drawn.filtering;
        let paths = filtering.recolorings.paths(recolor, &group.paths, &mut filtering.work);
        draw_paths(p, image, &paths, drawn);
    };
    // The element is drawn once, in a form for all parts, as each filter in it
    // would double what is drawn otherwise, and once in each of its new colors
    let mut forms: HashMap<Vec<u64>, i64> = HashMap::new();
    let mut form_of = |p: &mut PageRef, drawn: &mut Drawn, recolor: &Steps, bx: [f64; 4]| {
        let key = ids_of(recolor);
        if let Some(&form) = forms.get(&key) {
            return form;
        }
        // Without the clip paths of the element, which stay where they are when it
        // is moved, and what is moved into the image from outside it
        let (outer, reach) = (drawn.outer_clips, drawn.reach);
        drawn.outer_clips = path.clips.len();
        drawn.reach = [f(reach[0] + f(dx.ceil())), f(reach[1] + f(dy.ceil()))];
        p.begin_form();
        draw(p, drawn, recolor);
        let form = p.end_form(bx, group_space(path.isolated));
        (drawn.outer_clips, drawn.reach) = (outer, reach);
        forms.insert(key, form);
        form
    };
    let mut bx = form_box(p, image, drawn);
    let mut shape = None; // The form of the element in its own colors
    if uses > 0 {
        // As far as what is moved into the image is outside it
        let (right, up) = (f(dx.ceil()), f(dy.ceil()));
        bx = bx.map(|b| [f(b[0] - right), f(b[1] - up), f(b[2] + right), f(b[3] + up)]);
        let Some(whole) = bx.filter(|b| b.iter().all(|&v| is_writable(v))) else {
            if let Some(part) = plain {
                draw(p, drawn, &part.recolor); // A shadow too far away to be written
            }
            return;
        };
        if own {
            shape = Some(form_of(p, drawn, &Vec::new(), whole));
        }
    }
    for part in parts.iter() {
        let Some(bx) = bx.filter(|_| uses > 0) else {
            if part.is_plain() {
                draw(p, drawn, &part.recolor);
            } else {
                draw_filter_part(p, image, path, part, Forms { group: None, shape: None, bx }, drawn);
            }
            continue;
        };
        let of_part = part.graphic && !part.recolor.is_empty();
        let group = if of_part { Some(form_of(p, drawn, &part.recolor, bx)) } else { shape };
        if !part.is_plain() {
            draw_filter_part(p, image, path, part, Forms { group, shape, bx: Some(bx) }, drawn);
        } else if let Some(form) = group {
            let clipped = path.clips.len() > drawn.outer_clips && image.clips_are_writable(&path.clips, p.height());
            if clipped {
                p.save_graphics_state();
                clip_to(p, image, &path.clips, drawn);
            }
            p.draw_form(form);
            if clipped {
                p.restore_graphics_state();
            }
        }
    }
}

/// The forms a part of a filter is drawn with, and the box of these
#[derive(Clone, Copy)]
struct Forms {
    /// The element, in the colors of the part
    group: Option<i64>,
    /// What cuts the part: the element in its own colors
    shape: Option<i64>,
    bx: Option<[f64; 4]>,
}

/// drawFilterPart: a part of a filter that is not the element as it is
fn draw_filter_part(p: &mut PageRef, image: &SvgImage, path: &SvgPath, part: &FilterPart, forms: Forms, drawn: &Drawn) {
    let Forms { group, shape, bx } = forms;
    let height = p.height();
    if !image.clips_are_writable(&path.clips, height)
        || !image.are_writable(part.region.as_deref().unwrap_or(&[]), height)
    {
        return;
    }
    if !part.blend.is_empty() {
        let normal = FilterPart { blend: "", ..part.clone() };
        p.save_graphics_state();
        p.set_blend_mode(part.blend);
        draw_filter_part(p, image, path, &normal, forms, drawn);
        p.restore_graphics_state();
        return;
    }
    if let (Some(cut), Some(shape), Some(bx)) = (part.cut, shape, bx) {
        let uncut = FilterPart { cut: None, ..part.clone() };
        p.begin_form();
        draw_filter_part(p, image, path, &uncut, forms, drawn);
        let form = p.end_form(bx, "/DeviceRGB");
        let inside = cut == Kind::In;
        let mut shape = shape;
        if !inside {
            // White, but for the shape in black, whose luminosity it is
            p.begin_form();
            p.set_brush_color(0xFFFFFF);
            append_box(p, bx);
            p.set_form_mask(shape, true);
            p.set_brush_color(0);
            append_box(p, bx);
            shape = p.end_form(bx, "/DeviceRGB");
        }
        p.save_graphics_state();
        p.set_form_mask(shape, inside);
        p.draw_form(form);
        p.restore_graphics_state();
        return;
    }
    if let Some(picture) = &part.picture {
        let mut one = new_path(Bounds([0.0, 0.0, 1.0, 1.0]).operations(&picture.matrix));
        one.fill_alpha = 1.0;
        one.clips = path.clips.clone();
        one.clips.extend(part.region.iter().map(|region| Rc::new(RefCell::new(new_path(region.clone())))));
        one.picture = Some(picture.clone());
        draw_picture(p, image, &one, drawn);
        return;
    }
    let matrix = [1.0, 0.0, 0.0, 1.0, f(part.dx), f(-part.dy)];
    let (Some(group), Some(bx)) = (group, bx) else { return };
    if !matrix.iter().all(|&v| is_writable(v)) {
        return;
    }
    p.save_graphics_state();
    clip_to(p, image, &path.clips, drawn);
    if let Some(region) = &part.region {
        append_operations(p, image, region, true);
        p.clip_path();
    }
    if part.dx != 0.0 || part.dy != 0.0 {
        p.s(&matrix_of(&matrix));
        p.s(" cm\n");
    }
    if part.alpha < 1.0 {
        p.set_alphas(part.alpha, part.alpha);
    }
    if part.graphic {
        p.draw_form(group);
    } else {
        p.set_form_mask(group, true);
        p.set_brush_color(part.color);
        append_box(p, bx);
    }
    p.restore_graphics_state();
}

/// Fills the box, in the coordinates of the page
pub(crate) fn append_box(p: &mut PageRef, bx: [f64; 4]) {
    for value in [bx[0], bx[1], f(bx[2] - bx[0]), f(bx[3] - bx[1])] {
        p.float(value);
        p.s(" ");
    }
    p.s("re\nf\n");
}
