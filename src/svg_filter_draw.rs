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
use crate::svg_filter::{Filter, Kind, Layer, Plane};
use crate::svg_gradient::{bounds, finite_inverse, fraction, max, min};
use crate::svg_image::{
    Builder, Clip, Matrix, NONE, SVG_MITER_LIMIT, SvgImage, SvgPath, multiply, new_path, transform_all, viewport_length,
};
use crate::svg_path_data::{PathOp, new_path_op};
use crate::svg_picture::{Picture, PictureData};
use crate::svg_raster::{MAX_FILTER_WORK, Raster};
use crate::svg_recolor::{Recolorings, Steps, ids_of, recolored};
use crate::svg_text_path::distance;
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
    filter: Rc<Filter>,
    matrix: Matrix,
    viewport: [f64; 2],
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
    pub(crate) fn new(filter: Rc<Filter>, matrix: Matrix, viewport: [f64; 2]) -> ElementFilter {
        ElementFilter { filter, matrix, viewport, recolor: Vec::new(), parts: Parts::default() }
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
        self.parts = Parts::default();
    }
}

impl Filtering {
    /// For a drawing of the image in the fonts, after the work given
    pub(crate) fn new(image: &SvgImage, fonts: &[Font], used: &[Option<FontId>], work: i64) -> Filtering {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        // An image with no filter needs no key
        let fonts_of = |id: &Option<FontId>| id.map(|id| (fonts[id].program.borrow().font.clone(), fonts[id].kerns()));
        let used = if image.has_filters() { used } else { &[] };
        let drawing = image.has_switches().then(|| NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let key = Rc::new(FilterKey { fonts: used.iter().map(fonts_of).collect(), drawing });
        Filtering { key, work, pictures: HashMap::new(), recolorings: Recolorings::new(image.recolored.clone()) }
    }
}

/// A rectangle, from its left and top to its right and bottom
#[derive(Clone, Copy)]
pub(crate) struct Bounds(pub(crate) [f64; 4]);

impl Bounds {
    /// The box of nothing
    const NONE: Bounds = Bounds([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]);

    fn is_empty(&self) -> bool {
        !(self.0[0] < self.0[2] && self.0[1] < self.0[3])
    }

    /// The box around both
    fn with(self, other: Bounds) -> Bounds {
        let (a, b) = (self.0, other.0);
        Bounds([min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3])])
    }

    /// What is in both
    fn within(self, other: Bounds) -> Bounds {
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
    fn operations(self, m: &Matrix) -> Vec<PathOp> {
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

/// The box of the paths taken by the matrix, with their strokes or without
fn extent(paths: &[Clip], m: &Matrix, strokes: bool, fonts: &[Font]) -> Bounds {
    let mut result = Bounds::NONE;
    for path in paths {
        let path = path.borrow();
        if !path.is_chosen() {
            continue;
        }
        if let Some(group) = &path.group {
            result = result.with(extent(&group.paths, m, strokes, fonts));
            continue;
        }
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
            for run in &text.runs {
                let Some(font) = run.font.map(|id| &fonts[id]) else { continue };
                if run.text.is_empty() || run.font_size.is_nan() || run.font_size <= 0.0 {
                    continue;
                }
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
        if path.filter.as_ref().is_some_and(|filter| !filter.recolor.is_empty()) {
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
    let bx = extent(&group.paths, &inverse, false, fonts).0;
    if bx[0] > bx[2] {
        return Some(Vec::new()); // Nothing is drawn
    }
    let filter = &element.filter;
    let (width, height) = (bx[2] - bx[0], bx[3] - bx[1]);
    let source = extent(&group.paths, &inverse, true, fonts);
    let mut visible = Bounds([-MAX_REACH, -MAX_REACH, 14400.0, 14400.0]);
    if !in_tile && image.width() > 0.0 && image.height() > 0.0 {
        visible = Bounds([0.0, 0.0, image.width(), image.height()]).wider(MAX_REACH, MAX_REACH);
    }
    let mut region = visible.around(&inverse);
    if !filter.unbounded {
        let [x, y, w, h] = if filter.user_space {
            let [vw, vh] = element.viewport;
            [
                viewport_length(Some(&filter.x), vw, -0.1 * vw),
                viewport_length(Some(&filter.y), vh, -0.1 * vh),
                viewport_length(Some(&filter.w), vw, 1.2 * vw),
                viewport_length(Some(&filter.h), vh, 1.2 * vh),
            ]
        } else {
            if !(width > 0.0 && height > 0.0) {
                return None;
            }
            [
                bx[0] + width * fraction(&filter.x, -0.1),
                bx[1] + height * fraction(&filter.y, -0.1),
                width * fraction(&filter.w, 1.2),
                height * fraction(&filter.h, 1.2),
            ]
        };
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        region = region.within(Bounds([x, y, x + w, y + h]));
    }
    let layers = filter.layers(width, height)?;
    let m = element.matrix;
    let (across, down) = (distance(m[0], m[1]), distance(m[2], m[3])); // Points in a unit
    let opaque = are_opaque(&group.paths);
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
            let place = Place { source, region };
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

/// Where a filter draws: the box of the element and that of the
/// filter
struct Place {
    source: Bounds,
    region: Bounds,
}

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
    if extents.of(plane).within(region).is_empty() {
        return Blurred::Nothing;
    }
    let all = extents.all.within(region);
    if all.is_empty() {
        return Blurred::Nothing;
    }
    let bx = all.0;
    let mut pixel = extents.least / 8.0;
    if pixel == f64::INFINITY {
        pixel = 0.25; // It is not blurred, but grown or put together
    }
    pixel = max(MIN_PIXEL, min(MAX_PIXEL, pixel));
    let (w, h) = ((bx[2] - bx[0]) * across, (bx[3] - bx[1]) * down);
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
    if colored {
        cost *= 4;
    }
    let left = MAX_FILTER_WORK / 10 * 9 - filtering.work;
    let most = 1024.max(MAX_PIXELS.min(left / cost)) as f64;
    pixel = max(pixel, (w * h / most).sqrt());
    pixel = max(pixel, max(w, h) / most);
    let Some(inverse) = finite_inverse(m).filter(|_| w > 0.0 && h > 0.0 && !pixel.is_infinite()) else {
        return Blurred::Nothing;
    };
    let unit = [across / pixel, down / pixel];
    let matrix = multiply(&[unit[0], 0.0, 0.0, unit[1], -bx[0] * unit[0], -bx[1] * unit[1]], &inverse);
    let (width, height) = ((w / pixel).ceil() as usize, (h / pixel).ceil() as usize);
    let mut raster = Raster::new(fonts, width, height, matrix, 1.0 / pixel);
    raster.unit = unit;
    raster.outer_clips = path.clips.len();
    raster.work = filtering.work;
    raster.recolorings = std::mem::take(&mut filtering.recolorings);
    let drawn = raster.drawn_plane(plane, &paths, colored);
    filtering.work = raster.work;
    filtering.recolorings = std::mem::take(&mut raster.recolorings);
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
    let place = [width as f64 / unit[0], 0.0, 0.0, height as f64 / unit[1], bx[0], bx[1]];
    part.picture = Some(Picture { data, matrix: multiply(m, &place) });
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
        p.begin_form();
        draw(p, drawn, recolor);
        let form = p.end_form(bx, group_space(path.isolated));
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
                draw_filter_part(p, image, path, part, Forms { group: None, shape: None, bx });
            }
            continue;
        };
        let of_part = part.graphic && !part.recolor.is_empty();
        let group = if of_part { Some(form_of(p, drawn, &part.recolor, bx)) } else { shape };
        if !part.is_plain() {
            draw_filter_part(p, image, path, part, Forms { group, shape, bx: Some(bx) });
        } else if let Some(form) = group {
            p.draw_form(form);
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
fn draw_filter_part(p: &mut PageRef, image: &SvgImage, path: &SvgPath, part: &FilterPart, forms: Forms) {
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
        draw_filter_part(p, image, path, &normal, forms);
        p.restore_graphics_state();
        return;
    }
    if let (Some(cut), Some(shape), Some(bx)) = (part.cut, shape, bx) {
        let uncut = FilterPart { cut: None, ..part.clone() };
        p.begin_form();
        draw_filter_part(p, image, path, &uncut, forms);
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
        let mut drawn = new_path(Bounds([0.0, 0.0, 1.0, 1.0]).operations(&picture.matrix));
        drawn.fill_alpha = 1.0;
        drawn.clips = path.clips.clone();
        drawn.picture = Some(picture.clone());
        draw_picture(p, image, &drawn);
        return;
    }
    let matrix = [1.0, 0.0, 0.0, 1.0, f(part.dx), f(-part.dy)];
    let (Some(group), Some(bx)) = (group, bx) else { return };
    if !matrix.iter().all(|&v| is_writable(v)) {
        return;
    }
    p.save_graphics_state();
    clip_to(p, image, &path.clips);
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
