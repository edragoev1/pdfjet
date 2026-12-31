//! The patterns of an SVG file: what the elements say of their tiles, and how
//! a shape is filled or stroked with them.

use crate::strings::trim_space;
use crate::svg_gradient::{Link, Links, bounds, fraction, transformed};
use crate::svg_image::{
    Clip, IDENTITY, Matrix, R, Reader, State, SvgContext, determinant, fit, hypot, multiply, new_state,
    parse_svg_numbers, parse_svg_transform, translate, viewport_length,
};
use crate::svg_path_data::PathOp;
use crate::xml_parser::NodeId;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// The least width and height of a tile that is drawn, in points: a page of
/// smaller ones would have a viewer draw hundreds of millions
const MIN_TILE: f64 = 0.0999999999; // Not 0.1, which the last bit of a sine would decide on
/// The patterns the href of a pattern is followed to
const HREFS: usize = 10;

/// A pattern as its element and the patterns its href names give it: the
/// element whose children are drawn, and where its tiles are
pub struct Pattern {
    pub(crate) node: NodeId,
    user_space: bool,
    /// Of the pattern element, when its x, y, width or height is in its units
    font_size: f64,
    content_in_box: bool,
    x: String,
    y: String,
    w: String,
    h: String,
    transform: Matrix,
    /// Its transform-origin, or ""
    origin: String,
    view_box: Option<Vec<f64>>,
    aspect: String,
}

/// What a pattern draws in a tile, read once for all the shapes it fills at
/// about the same scale, and the matrix from its user space to that of the
/// paths, which only scales and moves
pub struct Tile {
    pub(crate) paths: Vec<Clip>,
    pub(crate) matrix: Cell<Matrix>,
}

/// What the paths of a tile depend on: the element, the scale and the viewport
pub(crate) type TileKey = (NodeId, u64, [u64; 2]);

/// What a shape is filled or stroked with by a pattern: the tile, where it is
/// in the user space of its content, its x, y, width and height, and the
/// matrix from that space to the image
#[derive(Clone)]
pub struct PatternFill {
    pub(crate) pattern: Rc<Pattern>,
    pub(crate) tile: Rc<Tile>,
    pub(crate) cell: [f64; 4],
    pub(crate) matrix: Matrix,
    /// The mean of what a tile draws, once a filter needs it
    pub(crate) mean: Cell<Option<Mean>>,
}

/// The mean color of what a tile draws, and its alpha
#[derive(Clone, Copy, Default)]
pub(crate) struct Mean {
    pub(crate) color: i64,
    pub(crate) alpha: f64,
    /// There is a picture in it, whose colors are not read
    pub(crate) unread: bool,
}

/// The transforms of the gradients and the patterns, each read once
pub(crate) type Transforms = HashMap<NodeId, Option<Matrix>>;

/// The transform of a gradient or a pattern element, or None for none or for
/// one that is an error, which leaves it to the one it names, read once however
/// many of them take it by href: N of them that name one of N transforms were
/// N x N read
pub(crate) fn transform_of(read: &mut Transforms, node: NodeId, value: &str) -> Option<Matrix> {
    *read.entry(node).or_insert_with(|| parse_svg_transform(value, None).filter(|_| !trim_space(value).is_empty()))
}

/// The value of an attribute that is a number or a word or two, or "" for one
/// that is too long to be, which is read for each shape
pub(crate) fn short(value: &str) -> &str {
    if value.len() > 100 { "" } else { value }
}

impl Pattern {
    /// The viewport of what is in it, for a shape in that given
    pub(crate) fn viewport(&self, given: [f64; 2]) -> [f64; 2] {
        match &self.view_box {
            Some(b) => [b[2], b[3]],
            None if self.content_in_box => [1.0, 1.0],
            None => given,
        }
    }

    /// Where the tile is for the shape of the operations, in the user space of
    /// the matrix: the cell and the matrix of a PatternFill, or None when the
    /// shape is not filled with it: for tiles of no size, a shape of no width or
    /// height for tiles in its bounding box, or a transform that flattens it
    pub(crate) fn place(
        &self,
        matrix: &Matrix,
        viewport: [f64; 2],
        operations: &[PathOp],
    ) -> Option<([f64; 4], Matrix)> {
        let (mut bx, mut by, mut bw, mut bh) = (0.0, 0.0, 0.0, 0.0);
        if !self.user_space || (self.content_in_box && self.view_box.is_none()) {
            let (x0, y0, x1, y1) = bounds(operations)?;
            (bx, by, bw, bh) = (x0, y0, x1 - x0, y1 - y0);
            if !(bw > 0.0 && bh > 0.0) {
                return None;
            }
        }
        let [x, y, w, h] = if self.user_space {
            [
                viewport_length(Some(&self.x), viewport[0], 0.0, self.font_size),
                viewport_length(Some(&self.y), viewport[1], 0.0, self.font_size),
                viewport_length(Some(&self.w), viewport[0], 0.0, self.font_size),
                viewport_length(Some(&self.h), viewport[1], 0.0, self.font_size),
            ]
        } else {
            [
                bx + fraction(&self.x, 0.0) * bw,
                by + fraction(&self.y, 0.0) * bh,
                fraction(&self.w, 0.0) * bw,
                fraction(&self.h, 0.0) * bh,
            ]
        };
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        // The content starts at the corner of the tile, whatever its x and y
        let transform = transformed(&self.transform, &self.origin, viewport, new_state);
        let mut m = multiply(&multiply(matrix, &transform), &translate(x, y));
        let mut cell = [0.0, 0.0, w, h];
        if let Some(b) = &self.view_box {
            if !(b[2] > 0.0 && b[3] > 0.0) {
                return None;
            }
            let (sx, sy, tx, ty) = fit(b, w, h, &self.aspect);
            m = multiply(&m, &[sx, 0.0, 0.0, sy, tx - b[0] * sx, ty - b[1] * sy]);
            cell = [b[0] - tx / sx, b[1] - ty / sy, w / sx, h / sy];
        } else if self.content_in_box {
            m = multiply(&m, &[bw, 0.0, 0.0, bh, 0.0, 0.0]);
            cell = [0.0, 0.0, w / bw, h / bh];
        }
        let scale = scale_of(&m);
        (scale > 1e-9 && scale < 1e9).then_some((cell, m))
    }
}

/// How much larger what is drawn in the matrix is
pub(crate) fn scale_of(m: &Matrix) -> f64 {
    determinant(m).abs().sqrt()
}

/// The scale a tile is read at: as large as it is in the image or up to twice
/// as large, as its points are written in hundredths, and one tile is then that
/// of shapes of about the same size
pub(crate) fn tile_scale(size: f64) -> f64 {
    let mut scale = 1.0;
    // The last bits of a size differ by the machine, as those of a sine do
    while scale * 1.000001 < size {
        scale *= 2.0;
    }
    while scale / 2.0 * 1.000001 >= size {
        scale /= 2.0;
    }
    scale
}

impl Reader {
    /// The patterns of the file, by their ids: each with the attributes it does
    /// not have, and the children when it has none, of the patterns its href
    /// names, up to ten of them, which may go round in a circle. A pattern of no
    /// children is none, and is left out.
    pub(crate) fn read_patterns(&mut self) -> R<HashMap<String, Rc<Pattern>>> {
        const NAMES: [&str; 7] =
            ["x", "y", "width", "height", "patternUnits", "patternContentUnits", "preserveAspectRatio"];
        let doc = self.doc.clone();
        let mut patterns = HashMap::new();
        let (mut links, mut transforms) = (Links::new(), Transforms::new());
        let mut boxes: HashMap<NodeId, Option<Vec<f64>>> = HashMap::new();
        for (id, node) in self.ids_in_order() {
            let mut given: [Option<&str>; NAMES.len()] = Default::default();
            let (mut content, mut transform, mut view_box) = (None, None, None);
            let mut next = Some(node);
            for _ in 0..HREFS {
                let Some(chain) = next.filter(|&n| doc.nodes[n].local_name() == "pattern") else { break };
                let link = Link::of(&mut links, &doc, &self.ids, chain);
                for (value, name) in given.iter_mut().zip(NAMES) {
                    *value = value.or_else(|| link.value(&doc, chain, name).map(short));
                }
                if transform.is_none()
                    && let Some(value) = link.value(&doc, chain, "patternTransform")
                {
                    transform = transform_of(&mut transforms, chain, value);
                }
                if view_box.is_none()
                    && let Some(value) = link.value(&doc, chain, "viewBox")
                {
                    let read = || parse_svg_numbers(value).filter(|numbers| numbers.len() == 4);
                    view_box = Some(boxes.entry(chain).or_insert_with(read).clone());
                }
                if content.is_none() && !doc.nodes[chain].children.is_empty() {
                    content = Some(chain);
                }
                next = link.next;
            }
            let Some(content) = content else { continue };
            let [x, y, w, h, units, content_units, aspect] = given.map(|v| v.unwrap_or("").to_string());
            let font_size = self.font_size_of(node, &[&x, &y, &w, &h])?;
            let transform = transform.unwrap_or(IDENTITY);
            let mut origin = String::new();
            if transform != IDENTITY {
                let properties = self.properties(node, &["transform-origin"])?;
                origin = short(properties.get("transform-origin").map_or("", |value| value)).to_string();
            }
            let pattern = Pattern {
                node: content,
                user_space: trim_space(&units) == "userSpaceOnUse",
                font_size,
                content_in_box: trim_space(&content_units) == "objectBoundingBox",
                x,
                y,
                w,
                h,
                transform,
                origin,
                view_box: view_box.flatten(),
                aspect,
            };
            patterns.insert(id, Rc::new(pattern));
        }
        Ok(patterns)
    }

    /// How a shape is filled with the pattern, or None when it is not drawn with
    /// it, as one that is being drawn is not in itself
    pub(crate) fn pattern_fill(
        &mut self,
        pattern: &Rc<Pattern>,
        state: &State,
        context: Option<&SvgContext>,
        operations: &[PathOp],
    ) -> R<Option<PatternFill>> {
        if let Some(context) = context
            && let Some(bx) = context.bx.borrow().clone()
        {
            return self.pattern_fill(pattern, &context.state, None, &bx);
        }
        if self.reusing.contains(&pattern.node) || self.drawing.contains(&pattern.node) {
            return Ok(None);
        }
        let Some((cell, matrix)) = pattern.place(&state.matrix, state.viewport, operations) else { return Ok(None) };
        let tile = self.read_tile(pattern, scale_of(&matrix), pattern.viewport(state.viewport), state)?;
        Ok(Some(PatternFill { pattern: pattern.clone(), tile, cell, matrix, mean: Cell::new(None) }))
    }

    /// What the pattern draws in a tile, read once for each scale and viewport
    fn read_tile(&mut self, pattern: &Pattern, size: f64, viewport: [f64; 2], state: &State) -> R<Rc<Tile>> {
        let scale = tile_scale(size);
        let key = (pattern.node, scale.to_bits(), viewport.map(f64::to_bits));
        if let Some(tile) = self.tiles.get(&key) {
            return Ok(tile.clone());
        }
        let doc = self.doc.clone();
        let (mut base, _) = self.state_of(&doc, pattern.node, state)?;
        base.matrix = [scale, 0.0, 0.0, scale, 0.0, 0.0];
        base.viewport = viewport;
        base.choices = Vec::new();
        let matrix = Cell::new(base.matrix);
        let paths = self.draw_apart(pattern.node, base)?;
        self.out.clip_shapes.extend(paths.iter().cloned());
        let tile = Rc::new(Tile { paths, matrix });
        self.out.tiles.push(tile.clone());
        self.tiles.insert(key, tile.clone());
        Ok(tile)
    }
}

impl PatternFill {
    /// Whether its tiles are drawn: not when nothing is in them, or when they
    /// are too small
    pub(crate) fn is_drawn(&self) -> bool {
        let m = &self.matrix;
        let small = self.cell[2] * hypot(m[0], m[1]) < MIN_TILE || self.cell[3] * hypot(m[2], m[3]) < MIN_TILE;
        !self.tile.paths.is_empty() && !small && determinant(&self.tile.matrix.get()) != 0.0
    }
}
