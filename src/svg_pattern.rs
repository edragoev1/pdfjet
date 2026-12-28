//! The patterns of an SVG file: what the elements say of their tiles, and how
//! a shape is filled or stroked with them.

use crate::strings::trim_space;
use crate::svg_gradient::{bounds, fraction};
use crate::svg_image::{
    Clip, IDENTITY, Matrix, attribute, determinant, fit, hypot, multiply, parse_svg_numbers, parse_svg_transform,
    svg_href, translate, viewport_length,
};
use crate::svg_path_data::PathOp;
use crate::xml_parser::{NodeId, XmlDoc};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// The least width and height of a tile that is drawn, in points: a page of
/// smaller ones would have a viewer draw hundreds of millions
const MIN_TILE: f64 = 0.1;
/// The patterns the href of a pattern is followed to
const HREFS: usize = 10;

/// A pattern as its element and the patterns its href names give it: the
/// element whose children are drawn, and where its tiles are
pub struct Pattern {
    pub(crate) node: NodeId,
    user_space: bool,
    content_in_box: bool,
    x: String,
    y: String,
    w: String,
    h: String,
    pub(crate) transform: Matrix,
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

/// The patterns of the file, by their ids. A pattern of no children is none,
/// and is left out.
pub(crate) fn read_patterns(doc: &XmlDoc, ids: &HashMap<String, NodeId>) -> HashMap<String, Rc<Pattern>> {
    let mut patterns = HashMap::new();
    let mut shared = Shared::default();
    for (id, &node) in ids {
        if let Some(pattern) = Pattern::of(doc, &|id| ids.get(id).copied(), node, &mut shared) {
            patterns.insert(id.clone(), Rc::new(pattern));
        }
    }
    patterns
}

/// What the gradient and pattern elements give those that name them, read once
/// however many take it by href: N of them that name one of N transforms were
/// N x N read
#[derive(Default)]
pub(crate) struct Shared {
    transforms: HashMap<NodeId, Matrix>,
    boxes: HashMap<NodeId, Option<Vec<f64>>>,
}

impl Shared {
    /// The transform of the element, whose attribute has the value
    pub(crate) fn transform_of(&mut self, node: NodeId, value: &str) -> Matrix {
        *self.transforms.entry(node).or_insert_with(|| parse_svg_transform(value).unwrap_or(IDENTITY))
    }

    /// The viewBox of the element, or None for one that is not four numbers
    fn box_of(&mut self, node: NodeId, value: &str) -> Option<Vec<f64>> {
        self.boxes.entry(node).or_insert_with(|| parse_svg_numbers(value).filter(|b| b.len() == 4)).clone()
    }
}

/// The value of an attribute that is a number or a word or two, or "" for one
/// that is too long to be, which is read for each shape
pub(crate) fn short(value: &str) -> &str {
    if value.len() > 100 { "" } else { value }
}

impl Pattern {
    /// The pattern of the element, with the attributes it does not have, and
    /// the children when it has none, of the patterns its href names, up to ten
    /// of them, which may go round in a circle; None for another element or for
    /// a pattern of no children
    pub(crate) fn of(
        doc: &XmlDoc,
        ids: &dyn Fn(&str) -> Option<NodeId>,
        node: NodeId,
        shared: &mut Shared,
    ) -> Option<Pattern> {
        const NAMES: [&str; 7] =
            ["x", "y", "width", "height", "patternUnits", "patternContentUnits", "preserveAspectRatio"];
        let mut given: [Option<&str>; NAMES.len()] = Default::default();
        let (mut content, mut transform, mut view_box) = (None, None, None);
        let mut next = Some(node);
        for _ in 0..HREFS {
            let Some(chain) = next.filter(|&n| doc.nodes[n].local_name() == "pattern") else { break };
            let element = &doc.nodes[chain];
            for (value, name) in given.iter_mut().zip(NAMES) {
                *value = value.or_else(|| attribute(&element.attributes, name).map(short));
            }
            if transform.is_none()
                && let Some(value) = attribute(&element.attributes, "patternTransform")
            {
                transform = Some(shared.transform_of(chain, value));
            }
            if view_box.is_none()
                && let Some(value) = attribute(&element.attributes, "viewBox")
            {
                view_box = Some(shared.box_of(chain, value));
            }
            if content.is_none() && !element.children.is_empty() {
                content = Some(chain);
            }
            next = ids(&svg_href(&element.attributes));
        }
        let [x, y, w, h, units, content_units, aspect] = given.map(|v| v.unwrap_or(""));
        Some(Pattern {
            node: content?,
            user_space: trim_space(units) == "userSpaceOnUse",
            content_in_box: trim_space(content_units) == "objectBoundingBox",
            x: x.into(),
            y: y.into(),
            w: w.into(),
            h: h.into(),
            transform: transform.unwrap_or(IDENTITY),
            view_box: view_box.flatten(),
            aspect: aspect.into(),
        })
    }

    /// Whether the scale of its tile is that of the bounding box of each shape
    pub(crate) fn is_scaled_by_shape(&self) -> bool {
        match self.view_box {
            Some(_) => !self.user_space,
            None => self.content_in_box,
        }
    }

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
                viewport_length(Some(&self.x), viewport[0], 0.0),
                viewport_length(Some(&self.y), viewport[1], 0.0),
                viewport_length(Some(&self.w), viewport[0], 0.0),
                viewport_length(Some(&self.h), viewport[1], 0.0),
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
        let mut m = multiply(&multiply(matrix, &self.transform), &translate(x, y));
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

impl PatternFill {
    /// Whether its tiles are drawn: not when nothing is in them, or when they
    /// are too small
    pub(crate) fn is_drawn(&self) -> bool {
        let m = &self.matrix;
        let small = self.cell[2] * hypot(m[0], m[1]) < MIN_TILE || self.cell[3] * hypot(m[2], m[3]) < MIN_TILE;
        !self.tile.paths.is_empty() && !small && determinant(&self.tile.matrix.get()) != 0.0
    }
}
