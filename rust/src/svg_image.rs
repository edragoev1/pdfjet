//! An SVG read into the paths PDFjet draws of it, in float32 where the
//! numbers of a PDF are.

use crate::font::f;
use crate::strings::{fields, quote, trim_space};
use crate::svg_blend::{BlendMode, Compositing, blend_mode};
pub(crate) use crate::svg_clip::{SvgClip, reversed};
use crate::svg_filter::{Filter, FunctionsKey};
use crate::svg_filter_draw::{Bounds, ElementFilter};
use crate::svg_gradient::{GradientFill, bounds, finite_inverse, max, min};
use crate::svg_marker::{Marker, Vertex, vertices};
use crate::svg_path_data::{PathOp, new_path_op, parse_go_float, path_operations, svg_points};
use crate::svg_pattern::{PatternFill, Tile, TileKey};
use crate::svg_picture::{Picture, PictureData, SvgFile};
use crate::svg_recolor::RecoloredPictures;
pub(crate) use crate::svg_state::*;
pub use crate::svg_state::{
    BUNDLED_MONO, BUNDLED_SANS, BUNDLED_SERIF, IDENTITY, Matrix, NONE, SVG_MITER_LIMIT, multiply, transform_point,
};
use crate::svg_style::StyleSheet;
pub(crate) use crate::svg_text::svg_text_length;
pub use crate::svg_text::{SvgText, TextRun, run_clips, runes_of};
use crate::svg_text_path::{Curve, distance, pieces_are_writable};
use crate::xml_parser::{NodeId, XmlDoc, XmlNode};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A user unit of an svg element whose size is in a unit such as mm and that has
/// no viewBox, in points. Such a size is the size of its pixels, 96 in an inch,
/// and what is in it is drawn in those.
pub(crate) const SVG_PIXEL: f64 = 0.75;

/// The elements whose content is not drawn where it is, but used by other
/// elements
const TEMPLATES: [&str; 8] =
    ["defs", "clipPath", "mask", "pattern", "symbol", "marker", "linearGradient", "radialGradient"];
/// The elements PDFjet draws, and a switch can choose
const DRAWN: [&str; 14] = [
    "a", "circle", "ellipse", "g", "image", "line", "path", "polygon", "polyline", "rect", "svg", "switch", "text",
    "use",
];
/// The elements that draw their children
const CONTAINERS: [&str; 5] = ["svg", "g", "a", "symbol", "marker"];
/// The namespace of SVG. An element of none is read as one of it, as those of an
/// svg element in a page are.
const NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// The attributes that CSS has as properties
const GEOMETRY: [&str; 10] = ["x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "d"];
/// The properties read here that are no attributes
const ONLY_CSS: [&str; 7] =
    ["mix-blend-mode", "isolation", "marker", "mask-mode", "background", "background-color", "transform-box"];

// What an SVG may draw again with use elements, markers, clip paths and masks:
// the caps natively; in WebAssembly a tenth of them, as a Worker's isolate
// has 128 MB and an operation kept takes some 88 bytes (a 1.8 KB SVG of
// nested uses grew the module to 436 MB before the native 4,000,000 refused it,
// 2 December 2026)
#[cfg(not(target_arch = "wasm32"))]
const MAX_SVG_REUSED: i64 = 1000000;
#[cfg(not(target_arch = "wasm32"))]
const MAX_SVG_OPERATIONS: i64 = 4000000;
#[cfg(not(target_arch = "wasm32"))]
const MAX_SVG_ATTRIBUTE_TEXT: i64 = 20000000;
#[cfg(target_arch = "wasm32")]
const MAX_SVG_REUSED: i64 = 100000;
#[cfg(target_arch = "wasm32")]
const MAX_SVG_OPERATIONS: i64 = 400000;
#[cfg(target_arch = "wasm32")]
const MAX_SVG_ATTRIBUTE_TEXT: i64 = 2000000;
/// How deep the elements being drawn may nest, by groups, use elements and
/// markers, a state on the stack for each
pub(crate) const MAX_SVG_DEPTH: usize = 48;
/// How many attributes an element has at most: they are gone through for each of
/// the elements that name it
const MAX_SVG_ATTRIBUTES: usize = 1000;
const KAPPA: f64 = 0.5522847498307936;

/// What is read of an SVG, or why it is refused
pub(crate) type R<T> = Result<T, String>;

/// A <switch>: the languages of each child, None for no systemLanguage, and the
/// child chosen. A PDF has no reader's language, so the language is that of the
/// PDF, and an image is read before it is known: each child is read, and the one
/// that is drawn is chosen as the image is.
pub struct Switch {
    pub languages: Vec<Option<Vec<String>>>,
    pub chosen: i64,
}

#[derive(Clone)]
pub struct Choice {
    pub of: Rc<RefCell<Switch>>,
    pub child: usize,
}

/// A clip path, which the paths it clips and the image share: the image
/// scales it in place
pub type Clip = Rc<RefCell<SvgPath>>;

#[derive(Clone)]
pub struct SvgPath {
    pub operations: Vec<PathOp>,
    pub fill: i64,
    pub stroke: i64,
    pub stroke_width: f64,
    pub even_odd: bool,
    pub line_cap: i64,
    pub line_join: i64,
    pub miter_limit: f64,
    pub fill_alpha: f64,
    pub stroke_alpha: f64,
    pub dash_array: Option<Rc<[f64]>>,
    pub dash_offset: f64,
    /// The stroke width is that of the image, whatever the viewBox
    pub(crate) non_scaling: bool,
    /// The pen of the stroke, or None for a round one: see stroke_pen
    pub(crate) pen: Option<[f64; 4]>,
    /// In a marker, and not in the bounding box of its element
    pub(crate) outside: bool,
    /// Faded with its stroke over its fill, as one
    pub(crate) knocks: bool,
    pub stroke_first: bool,
    pub clips: Vec<Clip>,
    pub choices: Vec<Choice>,
    /// The text of a text element, drawn with no operations; and of a clip
    /// path of texts alone, its texts and the glyphs they count as
    pub text: Option<Rc<RefCell<SvgText>>>,
    pub parts: Vec<Clip>,
    pub glyphs: i64,
    /// The gradient the fill is, or None for its color
    pub gradient: Option<GradientFill>,
    /// The gradient the stroke is, or None for its color
    pub stroke_gradient: Option<GradientFill>,
    /// The pattern the fill and the stroke are, or None
    pub(crate) pattern: Option<PatternFill>,
    pub(crate) stroke_pattern: Option<PatternFill>,
    /// Of an image element, whose operations are its bounding box
    pub(crate) picture: Option<Picture>,
    /// Of an element with a mask, an opacity or a blend mode, which has no
    /// operations: what it draws, as one group
    pub group: Option<Group>,
    /// The filter of the element, a group whose clip paths are its own, or None
    pub(crate) filter: Option<ElementFilter>,
    /// How it is mixed with what is under it, or "" for painted over it
    pub(crate) blend: BlendMode,
    /// A group in which something is blended, with what is in the group alone
    pub(crate) isolated: bool,
}

/// What an element with a mask or an opacity draws, its opacity, and what its
/// mask draws, or None, whose alpha fades it, or else its luminosity. The image
/// scales the paths in place, as it does the clip paths.
#[derive(Clone)]
pub struct Group {
    pub paths: Vec<Clip>,
    pub opacity: f64,
    pub mask: Option<Vec<Clip>>,
    pub mask_alpha: bool,
    /// The luminance of its mask is that of linear RGB
    pub(crate) mask_linear: bool,
}

/// The paths shared, for a group and the image, which scales them
pub(crate) fn shared(paths: Vec<SvgPath>) -> Vec<Clip> {
    paths.into_iter().map(|path| Rc::new(RefCell::new(path))).collect()
}

impl SvgPath {
    /// Whether it is in the children chosen of the switches it is in
    pub(crate) fn is_chosen(&self) -> bool {
        are_chosen(&self.choices)
    }

    /// Whether one operator can fill and stroke the path
    pub(crate) fn paints_at_once(&self) -> bool {
        let paint = self.gradient.is_some() || self.stroke_gradient.is_some();
        !self.stroke_first
            && self.pen.is_none()
            && !paint
            && self.pattern.is_none()
            && self.stroke_pattern.is_none()
            && !self.non_scaling
    }

    /// Its gradients, its patterns and its picture moved by the matrix
    fn transform_paints(&mut self, m: &Matrix) {
        let gradients = self.gradient.iter_mut().chain(&mut self.stroke_gradient).map(|g| &mut g.matrix);
        let patterns = self.pattern.iter_mut().chain(&mut self.stroke_pattern).map(|p| &mut p.matrix);
        for matrix in gradients.chain(patterns).chain(self.picture.iter_mut().map(|p| &mut p.matrix)) {
            *matrix = multiply(m, matrix);
        }
        if let Some(filter) = &mut self.filter {
            filter.transform(m);
        }
    }

    /// Its stroke that many times as wide
    fn scale_stroke(&mut self, scale: f64) {
        self.stroke_width = f(self.stroke_width * scale);
        if let Some(dashes) = &mut self.dash_array {
            *dashes = dashes.iter().map(|&length| f(length * scale)).collect();
            self.dash_offset = f(self.dash_offset * scale);
        }
    }

    /// How far the stroke of the path is outside it, at most
    fn reach_of_stroke(&self) -> f64 {
        let mut reach = self.stroke_width / 2.0;
        if self.line_cap == SQUARE {
            reach *= std::f64::consts::SQRT_2;
        }
        if self.line_join == MITER && self.operations.len() > 2 {
            reach = max(reach, stroke_reach(self.stroke_width, self.miter_limit));
        }
        if let Some([a, b, c, d]) = self.pen {
            reach *= largest_scale(&[a, b, c, d, 0.0, 0.0]);
        }
        f(reach)
    }
}

/// The square cap of a stroke, as a PDF numbers them
const SQUARE: i64 = 2;

pub fn new_path(operations: Vec<PathOp>) -> SvgPath {
    SvgPath {
        text: None,
        parts: Vec::new(),
        glyphs: 0,
        gradient: None,
        stroke_gradient: None,
        pattern: None,
        stroke_pattern: None,
        picture: None,
        group: None,
        filter: None,
        blend: "",
        isolated: false,
        operations,
        fill: NONE,
        stroke: NONE,
        stroke_width: 0.0,
        even_odd: false,
        line_cap: 0,
        line_join: MITER,
        miter_limit: 0.0,
        fill_alpha: 0.0,
        stroke_alpha: 0.0,
        dash_array: None,
        dash_offset: 0.0,
        non_scaling: false,
        pen: None,
        outside: false,
        knocks: false,
        stroke_first: false,
        clips: Vec::new(),
        choices: Vec::new(),
    }
}

/// The units of the width and the height of the svg element, in points, where a
/// px is one
const SVG_UNITS: [(&str, f64); 6] = [
    ("px", 1.0),
    ("pt", 1.0),
    ("pc", 12.0),
    ("in", 72.0),
    ("mm", (72.0 / 25.4) as f32 as f64),
    ("cm", (72.0 / 2.54) as f32 as f64),
];

/// The width or the height of the svg element in points, and 0 for a length that
/// PDFjet cannot read, a percentage among them, which leaves the size to the
/// viewBox
pub(crate) fn parse_length(value: &str) -> f64 {
    let (text, scale) = unit_of(value, &SVG_UNITS);
    match parse_go_float(text, true) {
        Some(n) if n.is_finite() => f(n * scale),
        _ => 0.0,
    }
}

/// Whether the length has a unit that is not a pixel
fn has_unit(value: &str) -> bool {
    let text = trim_space(value);
    SVG_UNITS.iter().any(|(s, _)| *s != "px" && text.ends_with(s))
}

/// The attributes of no namespace of an element, in their order: xlink:href and
/// the namespaces' own declarations, xmlns:..., are not read
#[derive(Default)]
pub(crate) struct Attributes<'d>(Vec<(&'d str, Cow<'d, str>)>);

impl<'d> Attributes<'d> {
    pub(crate) fn of(node: &'d XmlNode) -> Attributes<'d> {
        let read = node.attributes.iter().filter(|(name, _)| !name.contains(':') || name == "xml:space");
        Attributes(read.map(|(name, value)| (name.as_str(), Cow::Borrowed(value.as_str()))).collect())
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(given, _)| *given == name).map(|(_, value)| value.as_ref())
    }

    /// The value of the attribute, or ""
    pub(crate) fn or_empty(&self, name: &str) -> &str {
        self.get(name).unwrap_or("")
    }

    pub(crate) fn set(&mut self, name: &'static str, value: String) {
        match self.0.iter_mut().find(|(given, _)| *given == name) {
            Some((_, given)) => *given = Cow::Owned(value),
            None => self.0.push((name, Cow::Owned(value))),
        }
    }
}

pub fn attribute<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    if let Some((_, v)) = attrs.iter().find(|(n, _)| n == name) {
        return Some(v);
    }
    for (n, v) in attrs {
        if let Some(colon) = n.find(':')
            && &n[..colon] != "xmlns"
            && &n[colon + 1..] == name
        {
            return Some(v);
        }
    }
    None
}

/// The id that the href of an element names, #id, or ""
pub(crate) fn svg_href(attrs: &[(String, String)]) -> String {
    match svg_href_value(attrs).strip_prefix('#') {
        Some(id) => id.to_string(),
        None => String::new(),
    }
}

/// The href of an element, with or without the xlink prefix, or ""
pub(crate) fn svg_href_value(attrs: &[(String, String)]) -> &str {
    let (mut href, mut found) = ("", false);
    for (name, value) in attrs {
        let local = name.find(':').map_or(name.as_str(), |c| &name[c + 1..]);
        if name == "href" || (!found && local == "href") {
            href = value;
            found = true;
        }
    }
    trim_space(href)
}

#[derive(Default)]
pub struct Builder {
    pub operations: Vec<PathOp>,
    x0: f64,
    y0: f64,
}

impl Builder {
    pub fn move_to(&mut self, x: f64, y: f64) {
        self.x0 = x;
        self.y0 = y;
        self.operations.push(new_path_op('M', f(x), f(y)));
    }
    pub fn line_to(&mut self, x: f64, y: f64) {
        self.operations.push(new_path_op('L', f(x), f(y)));
    }
    pub fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        let mut op = new_path_op('C', f(x), f(y));
        op.x1 = f(x1);
        op.y1 = f(y1);
        op.x2 = f(x2);
        op.y2 = f(y2);
        self.operations.push(op);
    }
    pub fn close_path(&mut self) {
        self.operations.push(new_path_op('Z', f(self.x0), f(self.y0)));
    }
    pub fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }
    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64) {
        let (kx, ky) = (KAPPA * rx, KAPPA * ry);
        self.move_to(cx + rx, cy);
        self.curve_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
        self.curve_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
        self.curve_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
        self.curve_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
        self.close_path();
    }
}

impl State {
    /// The rx and the ry of a rectangle or an ellipse: one that is not given, is
    /// auto or is not a length of zero or more is the other one
    fn radii(&self, attributes: &Attributes) -> (f64, f64) {
        let read = |name: &str, i: usize| {
            self.length(attributes.or_empty(name), self.viewport[i]).filter(|&length| length >= 0.0)
        };
        let (rx, ry) = (read("rx", 0), read("ry", 1));
        (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0))
    }
}

/// The PDF path operations of an element that draws a path or a basic shape, in
/// its user space, and none for another element or a shape of no size
pub(crate) fn shape_operations(name: &str, attributes: &Attributes, state: &State) -> Vec<PathOp> {
    let number = |name: &str| {
        let whole = match name {
            "x" | "cx" | "x1" | "x2" | "width" => state.viewport[0],
            "y" | "cy" | "y1" | "y2" | "height" => state.viewport[1],
            _ => state.diagonal(),
        };
        state.length(attributes.or_empty(name), whole).unwrap_or(0.0)
    };
    let mut b = Builder::default();
    match name {
        "path" => {
            // Path data that is in error is drawn up to there, as SVG 1.1 section
            // 8.3.2 says, and so is data that does not start with a moveto
            let operations = path_operations(attributes.or_empty("d"));
            if operations.first().is_none_or(|first| first.cmd == 'M') {
                return operations;
            }
        }
        "rect" => {
            let (x, y, w, h) = (number("x"), number("y"), number("width"), number("height"));
            if w <= 0.0 || h <= 0.0 {
                return Vec::new();
            }
            // Neither radius is more than half the side
            let (rx, ry) = state.radii(attributes);
            let (rx, ry) = (min(rx, w / 2.0), min(ry, h / 2.0));
            if rx <= 0.0 || ry <= 0.0 {
                b.rectangle(x, y, w, h);
                return b.operations;
            }
            let (kx, ky) = (KAPPA * rx, KAPPA * ry);
            b.move_to(x + rx, y);
            b.line_to(x + w - rx, y);
            b.curve_to(x + w - rx + kx, y, x + w, y + ry - ky, x + w, y + ry);
            b.line_to(x + w, y + h - ry);
            b.curve_to(x + w, y + h - ry + ky, x + w - rx + kx, y + h, x + w - rx, y + h);
            b.line_to(x + rx, y + h);
            b.curve_to(x + rx - kx, y + h, x, y + h - ry + ky, x, y + h - ry);
            b.line_to(x, y + ry);
            b.curve_to(x, y + ry - ky, x + rx - kx, y, x + rx, y);
            b.close_path();
        }
        "circle" => {
            let r = number("r");
            if r > 0.0 {
                b.ellipse(number("cx"), number("cy"), r, r);
            }
        }
        "ellipse" => {
            let (rx, ry) = state.radii(attributes);
            if rx > 0.0 && ry > 0.0 {
                b.ellipse(number("cx"), number("cy"), rx, ry);
            }
        }
        "line" => {
            b.move_to(number("x1"), number("y1"));
            b.line_to(number("x2"), number("y2"));
        }
        "polyline" | "polygon" => {
            let (points, _) = svg_points(attributes.or_empty("points"));
            if points.len() < 4 {
                return Vec::new(); // Drawn as far as it can be read, which is not a line
            }
            b.move_to(points[0], points[1]);
            for &[x, y] in points[2..].as_chunks().0 {
                b.line_to(x, y);
            }
            if name == "polygon" {
                b.close_path();
            }
        }
        _ => {}
    }
    b.operations
}

/// The matrix of the pen of a stroke under the transform, of the area of a round
/// one, or None for one that is round
fn stroke_pen(m: &Matrix) -> Option<[f64; 4]> {
    let across = m[0] * m[0] + m[1] * m[1];
    let down = m[2] * m[2] + m[3] * m[3];
    let skew = m[0] * m[2] + m[1] * m[3];
    let scale = determinant(m).abs().sqrt();
    let round = (across - down).abs() <= 0.02 * (across + down) && skew.abs() <= 0.01 * (across + down);
    let has_area = scale > 1e-3 * (across + down).sqrt(); // Which one that is NaN has not
    if round || !has_area {
        return None;
    }
    Some([m[0] / scale, m[1] / scale, m[2] / scale, m[3] / scale])
}

/// Makes a subpath of no length, which a PDF does not draw the square caps of,
/// one of the least length, along the x of the user space
fn stretch_dots(operations: &mut [PathOp], m: &Matrix) {
    let length = distance(m[0], m[1]);
    if length.is_nan() || length <= 0.0 {
        return;
    }
    let mut i = 0;
    while i < operations.len() {
        let start = operations[i];
        let rest = operations[i + 1..].iter().position(|op| op.cmd == 'M');
        let end = rest.map_or(operations.len(), |n| i + 1 + n);
        let is_there = |op: &PathOp| {
            let same = op.x == start.x && op.y == start.y;
            same && (op.cmd != 'C' || op.x1 == op.x && op.y1 == op.y && op.x2 == op.x && op.y2 == op.y)
        };
        let drawn = &mut operations[i + 1..end];
        if start.cmd == 'M' && drawn.first().is_some_and(|op| op.cmd != 'Z') && drawn.iter().all(is_there) {
            for op in drawn {
                op.cmd = 'L';
                op.x = f(op.x + f(m[0] / length * 0.02));
                op.y = f(op.y + f(m[1] / length * 0.02));
            }
        }
        i = end;
    }
}

/// The scales and the move that fit a viewBox of a size to a viewport of the width
/// and the height, as its preserveAspectRatio says
pub(crate) fn fit(bx: &[f64], w: f64, h: f64, aspect: &str) -> (f64, f64, f64, f64) {
    let (mut sx, mut sy, mut tx, mut ty) = (w / bx[2], h / bx[3], 0.0, 0.0);
    let mut fs = fields(aspect);
    if fs.first() == Some(&"defer") {
        fs.remove(0);
    }
    let mut align = fs.first().copied().unwrap_or("xMidYMid");
    if align != "none" {
        sx = min(sx, sy);
        if fs.len() > 1 && fs[1] == "slice" {
            sx = max(w / bx[2], h / bx[3]);
        }
        sy = sx;
        if align.len() != 8 {
            align = "xMidYMid";
        }
        tx = align_offset(&align.as_bytes()[1..4], 1.0) * (w - bx[2] * sx);
        ty = align_offset(&align.as_bytes()[5..8], 1.0) * (h - bx[3] * sy);
    }
    (sx, sy, tx, ty)
}

/// How far the viewBox is moved across or down in the space left over by it: none
/// for Min, half for Mid and all for Max
fn align_offset(align: &[u8], space: f64) -> f64 {
    match align {
        b"Min" => 0.0,
        b"Max" => space,
        _ => f(space / 2.0),
    }
}

/// An x, a y, a width or a height of a viewport, which may be a percentage of the
/// size of the one it is in, the given one if it has none, or in the units of the
/// font size
pub(crate) fn viewport_length(value: Option<&str>, whole: f64, given: f64, font_size: f64) -> f64 {
    let text = trim_space(value.unwrap_or(""));
    if text.is_empty() {
        return given;
    }
    if is_in_font_units(text) {
        return svg_length(text, whole, font_size).unwrap_or(0.0);
    }
    if let Some(t) = text.strip_suffix('%') {
        return match parse_float64(t).filter(|n| n.is_finite()) {
            Some(n) => (n * whole) / 100.0,
            None => given,
        };
    }
    parse_svg_coordinate(Some(text))
}

/// The length of (p, q), scaled by the larger so that it does not overflow
pub(crate) fn hypot(p: f64, q: f64) -> f64 {
    let (mut p, mut q) = (p.abs(), q.abs());
    if p.is_infinite() || q.is_infinite() {
        return f64::INFINITY;
    }
    if p.is_nan() || q.is_nan() {
        return f64::NAN;
    }
    if p < q {
        std::mem::swap(&mut p, &mut q);
    }
    if p == 0.0 {
        return 0.0;
    }
    let q = q / p;
    p * (1.0 + q * q).sqrt()
}

fn svg_languages(value: &str) -> Vec<String> {
    value.split(',').filter(|l| !trim_space(l).is_empty()).map(primary_language).collect()
}

fn primary_language(language: &str) -> String {
    let mut l = trim_space(language);
    if let Some(d) = l.find('-') {
        l = &l[..d];
    }
    if l.is_empty() { "en".into() } else { l.to_lowercase() }
}

fn with_choice(choices: &[Choice], choice: Choice) -> Vec<Choice> {
    let mut v = choices.to_vec();
    v.push(choice);
    v
}

pub fn dash_phase(path: &SvgPath) -> f64 {
    if path.dash_offset >= 0.0 {
        return path.dash_offset;
    }
    let sum: f64 = path.dash_array.as_deref().unwrap_or(&[]).iter().fold(0.0, |s, &l| s + l);
    let mut phase = path.dash_offset % sum;
    if phase < 0.0 {
        phase += sum;
    }
    f(phase.abs())
}

/// The SVG without its <text> elements, when they can be taken out whole
pub(crate) fn svg_without_text(data: &str) -> String {
    let b = data.as_bytes();
    let mut out = String::new();
    let (mut kept, mut depth, mut removed) = (0usize, 0usize, false);
    let mut i = 0;
    while i < b.len() {
        let Some(j) = data[i..].find('<').map(|j| j + i) else { break };
        i = j;
        let end = if data[i..].starts_with("<!--") {
            markup_end(data, i, 4, "-->")
        } else if data[i..].starts_with("<![CDATA[") {
            markup_end(data, i, 9, "]]>")
        } else if data[i..].starts_with("<?") {
            markup_end(data, i, 2, "?>")
        } else if data[i..].starts_with("<!") {
            declaration_end(b, i)
        } else {
            tag_end(b, i)
        };
        let Some(end) = end else { return data.to_string() };
        if end > 2 && b[i + 1] == b'/' {
            if depth > 0 {
                depth -= 1;
                if depth == 0 {
                    if local_name(b, i + 2) != "text" {
                        return data.to_string();
                    }
                    kept = i + end;
                }
            }
        } else if end > 1 && b[i + 1] != b'!' && b[i + 1] != b'?' {
            let self_closing = b[i + end - 2] == b'/';
            if depth > 0 {
                if !self_closing {
                    depth += 1;
                }
            } else if local_name(b, i + 1) == "text" {
                out += &data[kept..i];
                removed = true;
                if self_closing {
                    kept = i + end;
                } else {
                    depth = 1;
                }
            }
        }
        i += end;
    }
    if depth > 0 || !removed {
        return data.to_string();
    }
    out + &data[kept..]
}

fn markup_end(data: &str, i: usize, from: usize, closing: &str) -> Option<usize> {
    data.get(i + from..).and_then(|s| s.find(closing)).map(|k| k + i + from - i + closing.len())
}

fn declaration_end(b: &[u8], i: usize) -> Option<usize> {
    let mut brackets = 0i64;
    for (k, &c) in b.iter().enumerate().skip(i + 2) {
        match c {
            b'[' => brackets += 1,
            b']' => brackets -= 1,
            b'>' if brackets <= 0 => return Some(k - i + 1),
            _ => {}
        }
    }
    None
}

fn tag_end(b: &[u8], i: usize) -> Option<usize> {
    let mut quote = 0u8;
    for (k, &c) in b.iter().enumerate().skip(i + 1) {
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'>' {
            return Some(k - i + 1);
        }
    }
    None
}

fn local_name(b: &[u8], from: usize) -> String {
    let mut n = from;
    while n < b.len() && !b" \t\n\r/>".contains(&b[n]) {
        n += 1;
    }
    let name = String::from_utf8_lossy(&b[from..n]).into_owned();
    match name.rfind(':') {
        Some(c) => name[c + 1..].to_string(),
        None => name,
    }
}

pub fn decode_svg(bytes: &[u8]) -> Result<String, String> {
    crate::xml_parser::decode_xml_or_latin(bytes).map_err(|e| format!("parsing SVG: {e}"))
}

pub(crate) fn clip_operations(clips: &[Clip]) -> i64 {
    clips
        .iter()
        .map(|c| {
            let c = c.borrow();
            c.operations.len() as i64 + c.glyphs
        })
        .sum()
}

pub(crate) fn rune_count(text: &str) -> i64 {
    text.chars().count() as i64
}

pub(crate) fn depth_error() -> String {
    format!("The SVG nests elements, use elements and markers more than {MAX_SVG_DEPTH} deep.")
}

/// Whether the preserveAspectRatio is none, which fits the viewBox by itself
/// across and down
pub(crate) fn is_none_aspect(aspect: &str) -> bool {
    trim_space(aspect).starts_with("none")
}

/// Whether each of the choices is the child chosen
pub(crate) fn are_chosen(choices: &[Choice]) -> bool {
    choices.iter().all(|choice| choice.of.borrow().chosen == choice.child as i64)
}

/// How far a stroke is outside its path: its miter joins reach as far as their
/// limit, and square caps by their corner; a limit far above the usual ones
/// counts as 10
pub(crate) fn stroke_reach(width: f64, miter_limit: f64) -> f64 {
    width / 2.0 * max(1.5, min(miter_limit, 10.0))
}

/// How much longer the matrix makes a line, at most
pub(crate) fn largest_scale(m: &Matrix) -> f64 {
    let a = m[0] * m[0] + m[1] * m[1];
    let b = m[2] * m[2] + m[3] * m[3];
    let c = m[0] * m[2] + m[1] * m[3];
    let half = (a - b) / 2.0;
    ((a + b) * 0.5 + (half * half + c * c).sqrt()).sqrt()
}

/// What is drawn of an image, which the readers of the files in it add to
#[derive(Default)]
pub(crate) struct Output {
    pub(crate) paths: Vec<SvgPath>,
    /// The clip paths of the image, and what is in its groups
    pub(crate) clip_shapes: Vec<Clip>,
    switches: Vec<Rc<RefCell<Switch>>>,
    /// What its patterns draw, whose paths are among the clip paths
    pub(crate) tiles: Vec<Rc<Tile>>,
    /// Of the shadings of its gradients
    shading_pieces: i64,
    /// An element has a filter
    filtered: bool,
    w: f64,
    h: f64,
    view_box: String,
    preserve_aspect_ratio: String,
    /// A size in a unit such as mm, and no viewBox
    in_units: bool,
    /// Its width or its height is in a unit
    has_units: bool,
}

impl Output {
    /// Fades what an element drew, the paths since before, by its opacity: more
    /// than one as one group, so that shapes that overlap fade as one, and one by
    /// its own. A shape with a fill and a stroke that does not paint them at once
    /// is a group too, or its stroke would show half of the fill under it.
    fn fade(&mut self, opacity: f64, before: usize) {
        let (painted, _) = self.painted_since(before);
        if painted > 1 || painted == 1 && self.overlaps_since(before) {
            self.group_since(before);
        }
        for path in &mut self.paths[before..] {
            if let Some(group) = &mut path.group {
                group.opacity = f(group.opacity * opacity);
            }
            path.fill_alpha = f(path.fill_alpha * opacity);
            path.stroke_alpha = f(path.stroke_alpha * opacity);
            if path.fill_alpha == 0.0 {
                path.fill = NONE;
            }
            if path.stroke_alpha == 0.0 {
                path.stroke = NONE;
            }
            if let Some(text) = &path.text {
                text.borrow_mut().fade(opacity);
            }
        }
    }

    /// Whether what was drawn since is a shape whose stroke would show its fill
    /// under it once both are faded. One whose fill and stroke are opaque does
    /// not: a PDF fades what it fills and strokes at once as one.
    fn overlaps_since(&mut self, before: usize) -> bool {
        // The viewBox of the file may be stretched more in one direction than in
        // the other, which makes every pen uneven
        let uneven = !self.view_box.is_empty() && is_none_aspect(&self.preserve_aspect_ratio);
        for path in self.paths[before..].iter_mut().filter(|path| path.group.is_none()) {
            if let Some(text) = &path.text {
                if text.borrow().overlaps() {
                    return true;
                }
                continue;
            }
            if path.fill == NONE || path.stroke == NONE || path.knocks {
                continue;
            }
            if !path.paints_at_once() || uneven || path.fill_alpha < 1.0 || path.stroke_alpha < 1.0 {
                return true;
            }
            path.knocks = true;
        }
        false
    }

    /// Fits the viewBox to the size of the image, as its preserveAspectRatio says
    fn fit(&mut self) -> R<()> {
        if self.view_box.is_empty() && !self.in_units {
            return Ok(());
        }
        let mut bx = [0.0, 0.0, f(self.w / SVG_PIXEL), f(self.h / SVG_PIXEL)];
        if !self.in_units {
            let error = |reason: &str| Err(format!("Invalid SVG viewBox {}: {reason}", quote(&self.view_box)));
            let Some(Ok(numbers)) = parse_svg_numbers(&self.view_box).map(<[f64; 4]>::try_from) else {
                return error("four numbers are needed.");
            };
            bx = numbers.map(f);
            if bx[2] <= 0.0 || bx[3] <= 0.0 {
                return error("its width and height have to be above zero.");
            }
        }
        // A size the file does not give, or one in a unit PDFjet cannot read, is
        // the other one in the proportions of the viewBox, or the size of the
        // viewBox when both are missing, where scaling it by a width of zero
        // would draw every path at the origin
        if self.w == 0.0 && self.h == 0.0 {
            (self.w, self.h) = (bx[2], bx[3]);
        } else if self.w == 0.0 {
            self.w = f(f(self.h * bx[2]) / bx[3]);
        } else if self.h == 0.0 {
            self.h = f(f(self.w * bx[3]) / bx[2]);
        }
        let (w, h) = (self.w, self.h);
        if !is_writable(w) || !is_writable(h) {
            return Err("The SVG is too large: its width and height have to be numbers below 2147483648.".into());
        }
        // The viewBox is scaled to the size, and, unless preserveAspectRatio is
        // none, by the same factor across and down, as large as it fits (meet) or
        // as small as it covers (slice), and placed as it says, in the middle by
        // default
        let (mut sx, mut sy, mut tx, mut ty) = (f(w / bx[2]), f(h / bx[3]), 0.0, 0.0);
        let mut words = fields(&self.preserve_aspect_ratio);
        if words.first() == Some(&"defer") {
            words.remove(0);
        }
        let mut align = words.first().copied().unwrap_or("xMidYMid");
        let uniform = align != "none" && sx != sy;
        if uniform {
            let scale = if words.get(1) == Some(&"slice") { max(sx, sy) } else { min(sx, sy) };
            (sx, sy) = (scale, scale);
            if align.len() != 8 {
                align = "xMidYMid";
            }
            tx = align_offset(&align.as_bytes()[1..4], f(w - f(bx[2] * scale)));
            ty = align_offset(&align.as_bytes()[5..8], f(h - f(bx[3] * scale)));
        }
        let fitted_scale = f((sx * sy).sqrt());
        let fitted = if uniform {
            [sx, 0.0, 0.0, sy, f(-bx[0] * sx) + tx, f(-bx[1] * sy) + ty]
        } else {
            [sx, 0.0, 0.0, sy, -f(bx[0] * sx), -f(bx[1] * sy)]
        };
        for tile in &self.tiles {
            tile.matrix.set(multiply(&fitted, &tile.matrix.get()));
        }
        let pixel = if self.has_units { SVG_PIXEL } else { 1.0 };
        let fit_path = |path: &mut SvgPath| {
            let mut stroke_scale = fitted_scale;
            if path.non_scaling {
                stroke_scale = pixel;
            } else if fitted[0] != fitted[3] && path.stroke != NONE {
                let [a, b, c, d] = path.pen.unwrap_or([1.0, 0.0, 0.0, 1.0]);
                path.pen = stroke_pen(&multiply(&[fitted[0], 0.0, 0.0, fitted[3], 0.0, 0.0], &[a, b, c, d, 0.0, 0.0]));
            }
            path.scale_stroke(stroke_scale);
            if let Some(text) = &path.text {
                let mut text = text.borrow_mut();
                let m = text.matrix;
                let (x, y) = ((m[4] - bx[0]) * sx + tx, (m[5] - bx[1]) * sy + ty);
                text.matrix = [m[0] * sx, m[1] * sy, m[2] * sx, m[3] * sy, x, y];
            }
            path.transform_paints(&fitted);
            let point = |x: &mut f64, y: &mut f64| {
                if uniform {
                    *x = f(f(f(*x - bx[0]) * sx) + tx);
                    *y = f(f(f(*y - bx[1]) * sy) + ty);
                } else {
                    *x = f(f(f(*x - bx[0]) * w) / bx[2]);
                    *y = f(f(f(*y - bx[1]) * h) / bx[3]);
                }
            };
            for op in &mut path.operations {
                point(&mut op.x, &mut op.y);
                point(&mut op.x1, &mut op.y1);
                point(&mut op.x2, &mut op.y2);
            }
        };
        self.paths.iter_mut().for_each(fit_path);
        for path in &self.clip_shapes {
            fit_path(&mut path.borrow_mut());
        }
        Ok(())
    }
}

/// The box of the paths taken by the matrix, without their strokes, as they are
/// read: a text has none until its font is known
fn extent(paths: &mut dyn Iterator<Item = &SvgPath>, m: &Matrix) -> Bounds {
    let mut result = Bounds::NONE;
    for path in paths.filter(|path| !path.outside) {
        if let Some(group) = &path.group {
            for path in &group.paths {
                result = result.with(extent(&mut std::iter::once(&*path.borrow()), m));
            }
        } else if path.text.is_none() {
            let mut operations = path.operations.clone();
            transform_all(m, &mut operations);
            if let Some((x0, y0, x1, y1)) = bounds(&operations) {
                result = result.with(Bounds([x0, y0, x1, y1]));
            }
        }
    }
    result
}

/// What the bounding box of an element is of: the element, and what the sizes in
/// it depend on where it is used
#[derive(PartialEq, Eq, Hash)]
struct BoxKey {
    node: NodeId,
    /// A template is drawn, which is not where it stands
    used: bool,
    size: [String; 2],
    /// The viewport and the font size, as their bits
    around: [u64; 3],
}

/// What is needed while an SVG file is read: the elements by their ids, the
/// states of the elements being drawn, and the elements drawn again by a use
/// element or as a marker, which are not drawn inside themselves
pub(crate) struct Reader {
    pub(crate) doc: Rc<XmlDoc>,
    pub(crate) out: Output,
    pub(crate) rules: StyleSheet,
    pub(crate) stack: Vec<Rc<State>>,
    pub(crate) root: bool,
    /// Its text elements are read
    pub(crate) with_text: bool,
    pub(crate) ids: HashMap<String, NodeId>,
    pub(crate) reusing: HashSet<NodeId>,
    /// The element being drawn and those it is in
    pub(crate) drawing: HashSet<NodeId>,
    /// Whether something in the element being read is blended with what is
    /// outside it
    pub(crate) blended: bool,
    /// The svg element of a file in an image element is about to be drawn
    pub(crate) embedded_root: bool,
    /// The element being measured, which is drawn without its transform
    unmoved: Option<NodeId>,
    /// The bounding boxes of elements, see box_of
    boxes: HashMap<BoxKey, Bounds>,
    /// How many of the elements being drawn are in need of their bounding box
    measuring: usize,
    /// What is in those and is not painted, but is in their bounding boxes
    pub(crate) unpainted: Vec<Clip>,
    pub(crate) reused: i64,
    /// The operations MAX_SVG_OPERATIONS limits
    pub(crate) counted: i64,
    /// The characters of attributes MAX_SVG_ATTRIBUTE_TEXT limits
    pub(crate) attribute_text: i64,
    /// Those MAX_SVG_PIXELS limits
    pub(crate) pixels: i64,
    /// The width and the height of the use element of the element drawn next
    use_size: [String; 2],
    /// The viewport of the marker drawn next, in its user space, or None
    pub(crate) marker: Option<[f64; 4]>,
    /// The states of the elements that are not drawn, and of those they are in,
    /// once a color of theirs is read from them
    states: HashMap<NodeId, Rc<State>>,
    pub(crate) markers: HashMap<NodeId, Rc<Marker>>,
    switches: HashMap<NodeId, (Rc<RefCell<Switch>>, Vec<NodeId>)>,
    /// Those of the systemLanguage of an element
    tests: HashMap<NodeId, Rc<RefCell<Switch>>>,
    /// What the patterns draw
    pub(crate) tiles: HashMap<TileKey, Rc<Tile>>,
    /// By their href and whether they are smooth, None for one that is not drawn
    pub(crate) pictures: HashMap<(String, bool), Option<Rc<PictureData>>>,
    /// The same by their elements
    pub(crate) picture_of_node: HashMap<NodeId, Option<Rc<PictureData>>>,
    /// The SVG files in it, by their href, None for one that cannot be read
    pub(crate) embedded: HashMap<String, Option<Rc<RefCell<Reader>>>>,
    /// The same by their elements
    pub(crate) files: HashMap<NodeId, Rc<SvgFile>>,
    /// By their ids, None for one that is not drawn
    pub(crate) filters: HashMap<String, Option<Rc<Filter>>>,
    /// The filters of the filter properties
    pub(crate) functions: HashMap<FunctionsKey, Option<Rc<Filter>>>,
    /// The paths of the textPath elements, by their elements and whether they
    /// are gone along backwards, None for one of no length
    pub(crate) curves: HashMap<(NodeId, bool), Option<Rc<Curve>>>,
    /// How deep the tspan is whose pattern is read
    pub(crate) tspans: usize,
    /// A text of a clip path is read, for each element it clips
    pub(crate) clipping: bool,
}

/// Sets the property of the state to the value, its variables read
fn set_value(rules: &mut StyleSheet, state: &mut State, parent: &State, name: &str, text: &str) -> R<()> {
    let value = rules.value(text, state.variables.as_deref())?;
    let mut keyword = match &value {
        Some(value) => trim_space(value),
        None if text.contains("var(") => "unset", // As if it were not given at all
        None => return Ok(()),
    };
    if keyword == "unset" {
        // Those two are not inherited
        keyword = if matches!(name, "opacity" | "baseline-shift") { "initial" } else { "inherit" };
    }
    let copied = match keyword {
        "inherit" => state.copy_property(parent, name),
        "initial" => state.copy_property(&new_state(), name),
        _ => false,
    };
    if !copied && let Some(value) = &value {
        set_property(state, name, value);
    }
    Ok(())
}

impl Reader {
    /// The reader of the document, in its first state
    pub(crate) fn of(doc: Rc<XmlDoc>, with_text: bool) -> R<Reader> {
        // The first element of an id, in the order of the document, is the one it
        // names, as getElementById finds it: an element in a group before another
        // of its id, not the one less deep. A stack, not recursion.
        let mut ids = HashMap::new();
        let mut elements = vec![doc.root];
        while let Some(element) = elements.pop() {
            let node = &doc.nodes[element];
            if node.attributes.len() > MAX_SVG_ATTRIBUTES {
                return Err(format!("An element of the SVG has more than {MAX_SVG_ATTRIBUTES} attributes."));
            }
            if let Some(id) = attribute(&node.attributes, "id")
                && !id.is_empty()
                && !ids.contains_key(id)
            {
                ids.insert(id.to_string(), element);
            }
            elements.extend(node.children.iter().rev());
        }
        let mut reader = Reader {
            rules: StyleSheet::of(&doc),
            doc,
            out: Output::default(),
            stack: Vec::new(),
            root: true,
            with_text,
            ids,
            reusing: HashSet::new(),
            drawing: HashSet::new(),
            blended: false,
            embedded_root: false,
            unmoved: None,
            boxes: HashMap::new(),
            measuring: 0,
            unpainted: Vec::new(),
            reused: 0,
            counted: 0,
            attribute_text: 0,
            pixels: 0,
            use_size: Default::default(),
            marker: None,
            states: HashMap::new(),
            markers: HashMap::new(),
            switches: HashMap::new(),
            tests: HashMap::new(),
            tiles: HashMap::new(),
            pictures: HashMap::new(),
            picture_of_node: HashMap::new(),
            embedded: HashMap::new(),
            files: HashMap::new(),
            filters: HashMap::new(),
            functions: HashMap::new(),
            curves: HashMap::new(),
            tspans: 0,
            clipping: false,
        };
        let mut svg = new_state();
        svg.paints = Rc::new(reader.gradient_colors()?);
        svg.gradients = Rc::new(reader.read_gradients()?);
        svg.patterns = Rc::new(reader.read_patterns()?);
        reader.stack = vec![Rc::new(svg)];
        Ok(reader)
    }

    /// The elements of the ids, in the order of the file
    pub(crate) fn ids_in_order(&self) -> Vec<(String, NodeId)> {
        let mut ids: Vec<(String, NodeId)> = self.ids.iter().map(|(id, &node)| (id.clone(), node)).collect();
        ids.sort_by_key(|&(_, node)| node);
        ids
    }

    /// The colors the gradients are drawn in, by their ids: the mean of the
    /// colors of their stops, or of the stops of the gradient they name with href
    /// when they have none. A gradient without stops is none, and is left out.
    fn gradient_colors(&mut self) -> R<HashMap<String, i64>> {
        let mut colors = HashMap::new();
        // What a gradient itself says, read once however many gradients name it
        let mut read: HashMap<NodeId, (Option<i64>, Option<NodeId>)> = HashMap::new();
        let doc = self.doc.clone();
        for (id, node) in self.ids_in_order() {
            // Up to ten gradients along the hrefs, which may go round in a circle
            let mut gradient = Some(node);
            for _ in 0..10 {
                let Some(node) = gradient.filter(|&node| is_gradient(&doc.nodes[node])) else { break };
                let (color, next) = match read.get(&node) {
                    Some(stops) => *stops,
                    None => {
                        let next = self.ids.get(&svg_href(&doc.nodes[node].attributes)).copied();
                        let stops = (self.mean_of_stops(node)?, next);
                        read.insert(node, stops);
                        stops
                    }
                };
                if let Some(color) = color {
                    colors.insert(id, color);
                    break;
                }
                gradient = next;
            }
        }
        Ok(colors)
    }

    /// The mean of the colors of the stops of the gradient, or None for one of
    /// none
    fn mean_of_stops(&mut self, gradient: NodeId) -> R<Option<i64>> {
        let doc = self.doc.clone();
        let (mut sums, mut count) = ([0i64; 3], 0);
        for &stop in doc.nodes[gradient].children.iter().filter(|&&stop| doc.nodes[stop].local_name() == "stop") {
            // stop-color is black unless given
            let mut given = attribute(&doc.nodes[stop].attributes, "stop-color").unwrap_or("black").to_string();
            for declaration in self.stop_declarations(stop)? {
                if declaration.name == "stop-color" {
                    given = declaration.value.clone();
                }
            }
            let mut state = new_state();
            set_property(&mut state, "fill", &self.color_of(stop, &given)?);
            let color = if state.fill == NONE { BLACK } else { state.fill };
            for (sum, shift) in sums.iter_mut().zip([16, 8, 0]) {
                *sum += color >> shift & 0xFF;
            }
            count += 1;
        }
        let [red, green, blue] = sums.map(|sum| (sum + count / 2) / count.max(1));
        Ok((count > 0).then_some(red << 16 | green << 8 | blue))
    }

    /// The declarations for a stop: those of the rules for it, and then those of
    /// its style
    pub(crate) fn stop_declarations(&mut self, stop: NodeId) -> R<Vec<Rc<Declaration>>> {
        let doc = self.doc.clone();
        let style = attribute(&doc.nodes[stop].attributes, "style").unwrap_or("");
        let mut variables = None; // Read by color_of, as those it inherits are
        self.rules.declarations_for(stop, style, &mut variables)
    }

    /// The properties of the names that the element has, by its attributes, the
    /// rules for it, and its style
    pub(crate) fn properties(&mut self, node: NodeId, names: &[&'static str]) -> R<HashMap<&'static str, String>> {
        let doc = self.doc.clone();
        let declarations = self.stop_declarations(node)?;
        let mut properties = HashMap::new();
        for &name in names {
            if let Some(value) = attribute(&doc.nodes[node].attributes, name) {
                properties.insert(name, trim_space(value).to_string());
            }
            if let Some(last) = declarations.iter().rfind(|declaration| declaration.name == name) {
                properties.insert(name, last.value.clone());
            }
            if name == "flood-color" {
                let color = self.color_of(node, properties.get(name).map_or("", |value| value))?;
                properties.insert(name, color);
            } else if let Some(value) = properties.get(name) {
                let value = self.value_of(node, value)?;
                properties.insert(name, value);
            }
        }
        Ok(properties)
    }

    /// A stop-color or a flood-color of the element with its variables read, and
    /// the color property of the element for currentColor, both of which the
    /// element may inherit
    pub(crate) fn color_of(&mut self, node: NodeId, value: &str) -> R<String> {
        let is_current = |value: &str| trim_space(value).eq_ignore_ascii_case("currentColor");
        let current = is_current(value);
        if !current && !value.contains("var(") {
            return Ok(value.to_string());
        }
        let state = self.inherited(node)?;
        if !current {
            let read = self.rules.value(value, state.variables.as_deref())?.unwrap_or_default();
            if !is_current(&read) {
                return Ok(read.into_owned());
            }
        }
        Ok(format!("#{:06x}{:02x}", state.color, (state.color_alpha * 255.0).round() as i64))
    }

    /// The value of another property of the element with its variables read, or ""
    /// for one of a variable that has none
    pub(crate) fn value_of(&mut self, node: NodeId, value: &str) -> R<String> {
        if !value.contains("var(") {
            return Ok(value.to_string());
        }
        let state = self.inherited(node)?;
        let read = self.rules.value(value, state.variables.as_deref())?.unwrap_or_default();
        Ok(trim_space(&read).to_string())
    }

    /// The font size that lengths of an element that is not drawn are of, such as
    /// those of a filter, or 0 when none of them is in its units
    pub(crate) fn font_size_of(&mut self, node: NodeId, values: &[&str]) -> R<f64> {
        if !values.iter().any(|value| is_in_font_units(value)) {
            return Ok(0.0);
        }
        Ok(self.inherited(node)?.font_size)
    }

    /// The state of an element that is not drawn, of what those it is in give it,
    /// each read once
    pub(crate) fn inherited(&mut self, node: NodeId) -> R<Rc<State>> {
        let copied = self.rules.set_copied(None);
        let state = self.state_in(node);
        self.rules.set_copied(copied);
        state
    }

    fn state_in(&mut self, node: NodeId) -> R<Rc<State>> {
        let doc = self.doc.clone();
        let mut state = None;
        for element in self.rules.with_ancestors(node) {
            let read = match self.states.get(&element) {
                Some(read) => read.clone(),
                None => {
                    let parent = state.unwrap_or_else(|| Rc::new(new_state()));
                    let mut attributes = Attributes::of(&doc.nodes[element]);
                    Rc::new(self.element_state(&parent, element, &mut attributes)?)
                }
            };
            self.states.insert(element, read.clone());
            state = Some(read);
        }
        Ok(state.unwrap_or_else(|| Rc::new(new_state())))
    }

    /// Counts an element drawn again, and fails when there are too many
    pub(crate) fn count_reused(&mut self) -> R<()> {
        self.reused += 1;
        if self.reused > MAX_SVG_REUSED {
            return Err(format!(
                "The SVG draws more than {MAX_SVG_REUSED} elements again, with use elements or markers."
            ));
        }
        Ok(())
    }

    /// Counts operations drawn again or written again, and fails when there are
    /// too many
    pub(crate) fn count_operations(&mut self, count: i64) -> R<()> {
        self.counted += count;
        if self.counted > MAX_SVG_OPERATIONS {
            return Err(format!(
                "The SVG draws more than {MAX_SVG_OPERATIONS} path operations again, with use elements, \
                 markers, clip paths or masks."
            ));
        }
        Ok(())
    }

    /// Counts the characters of the attributes of an element read again, and
    /// fails when there are too many
    pub(crate) fn count_attributes(&mut self, node: NodeId) -> R<()> {
        let node = &self.doc.nodes[node];
        for (name, value) in &node.attributes {
            if name == "d" || name == "points" {
                self.attribute_text += rune_count(value) / 4; // Path data: a quarter of its characters
            } else if node.local_name() != "image" || !name.ends_with("href") {
                // But for the data of a picture, which is read once
                self.attribute_text += 4 + rune_count(name) + rune_count(value);
            }
        }
        if self.attribute_text > MAX_SVG_ATTRIBUTE_TEXT {
            return Err(format!(
                "The SVG reads more than {MAX_SVG_ATTRIBUTE_TEXT} characters of attributes again, with use \
                 elements, markers, clip paths or masks."
            ));
        }
        Ok(())
    }

    /// Draws the element, then the ones in it, in the order of the document. An
    /// element that is used, by a use element or as a marker, is drawn even where
    /// it is a template, as a symbol or a marker is.
    pub(crate) fn draw(&mut self, node: NodeId, used: bool) -> R<()> {
        let namespace = &self.doc.nodes[node].namespace;
        if !namespace.is_empty() && &**namespace != NAMESPACE && !self.root {
            return Ok(());
        }
        let (before, unpainted) = (self.out.paths.len(), self.unpainted.len());
        let outer = std::mem::take(&mut self.blended);
        self.drawing.insert(node);
        let mut masked = None;
        let mut own = self.draw_element(node, used, &mut masked)?;
        self.drawing.remove(&node);
        if let Some(masked) = &masked {
            self.measuring -= 1;
            let not_painted = |r: &Reader| r.unpainted.get(unpainted..).unwrap_or(&[]).to_vec();
            if !masked.filter.is_empty()
                && (self.out.paths.len() > before
                    || !masked.hidden && (self.unpainted.len() > unpainted || self.fills_region(node, masked)))
            {
                self.add_filter(masked, before, not_painted(self))?;
            }
            if own.clips && self.out.paths.len() > before {
                self.clip_drawn(masked, before, &not_painted(self), own.clip.take())?;
            }
            if !masked.mask.is_empty() && self.out.paths.len() > before {
                self.mask(masked, before, &not_painted(self))?;
            }
        }
        if own.isolates && self.blended {
            self.out.isolate(before);
            self.blended = false;
        }
        if own.opacity != 1.0 {
            self.out.fade(own.opacity, before);
        }
        if !own.blend.is_empty() && self.out.blend(own.blend, before) {
            self.blended = true;
        }
        self.blended = self.blended || outer;
        if self.measuring == 0 {
            self.unpainted.clear();
        }
        Ok(())
    }

    /// Whether the element is a group of nothing whose filter draws in a region
    /// that is not its own
    fn fills_region(&mut self, node: NodeId, state: &State) -> bool {
        let node = &self.doc.nodes[node];
        if node.local_name() != "g" || !node.children.is_empty() {
            return false;
        }
        matches!(self.filter_of(state), Ok(Some(filter)) if filter.user_space)
    }

    /// Makes what an element drew, the paths since before, a group that its
    /// filter draws
    fn add_filter(&mut self, state: &State, before: usize, unpainted: Vec<Clip>) -> R<()> {
        let Some(filter) = self.filter_of(state)? else { return Ok(()) };
        self.count_operations(filter.steps.len() as i64 + clip_operations(&state.clips))?;
        let paths = shared(self.out.paths.split_off(before));
        self.out.clip_shapes.extend(paths.iter().cloned());
        self.out.filtered = true;
        let mut path = new_path(Vec::new());
        path.group = Some(Group { paths, opacity: 1.0, mask: None, mask_alpha: false, mask_linear: false });
        path.choices = state.choices.clone();
        path.clips = state.clips.clone();
        path.isolated = self.blended;
        path.filter = Some(ElementFilter::new(filter, state.matrix, state.viewport, unpainted));
        self.out.paths.push(path);
        Ok(())
    }

    /// The state of an element whose parent has the given one: its presentation
    /// attributes, in their order, then the rules of the style sheet for it, the
    /// least specific first, then its style attribute, and its transform
    pub(crate) fn element_state(&mut self, parent: &State, node: NodeId, attributes: &mut Attributes) -> R<State> {
        let mut state = State {
            mask_mode: String::new(),
            background: 0,
            background_alpha: 0.0,
            parent_font_size: parent.font_size,
            parent_font_weight: parent.font_weight,
            own_opacity: 1.0,
            own_shift: 0.0,
            undisplayed: false,
            non_scaling: false,
            clip_path: String::new(),
            mask: String::new(),
            filter: String::new(),
            mask_alpha: false,
            overflow: String::new(),
            blend: String::new(),
            isolation: String::new(),
            transform: IDENTITY,
            origin: String::new(),
            origin_in_box: false,
            ..parent.clone()
        };
        let style = attributes.or_empty("style");
        let declarations = self.rules.declarations_for(node, style, &mut state.variables)?;
        let rules = &mut self.rules;
        // The font size first, which the em of the other properties are of
        if let Some(size) = attributes.get("font-size") {
            set_value(rules, &mut state, parent, "font-size", size)?;
        }
        for declaration in declarations.iter().filter(|d| d.name == "font-size" || d.name == "font") {
            set_value(rules, &mut state, parent, &declaration.name, &declaration.value)?;
        }
        for (name, value) in &attributes.0 {
            // The data of a picture and that of a path are no properties, and are
            // not looked through for variables each time a use draws them
            if matches!(*name, "font-size" | "href" | "d" | "points") || ONLY_CSS.contains(name) {
                continue;
            }
            if *name == "transform" {
                if let Some(matrix) = parse_svg_transform(value, None) {
                    state.transform = matrix;
                }
                continue;
            }
            set_value(rules, &mut state, parent, name, value)?;
        }
        let element = self.doc.nodes[node].local_name();
        let geometry = !matches!(element, "text" | "tspan");
        let (is_svg, is_root) = (element == "svg", node == self.doc.root);
        for declaration in &declarations {
            let (name, value) = (&declaration.name, &declaration.value);
            if geometry && let Some(name) = GEOMETRY.iter().find(|given| **given == name.as_str()) {
                // Its size and place, which are properties too, win over the
                // attributes
                let mut value = rules.value(value, state.variables.as_deref())?.map(Cow::into_owned);
                if *name == "d" {
                    value = value.as_deref().and_then(|value| value.strip_prefix("path(")).map(|path| {
                        let path = trim_space(path);
                        let path = path.strip_suffix(')').unwrap_or(path);
                        path.trim_matches(['"', '\'', ' ', '\t', '\r', '\n']).to_string()
                    });
                }
                if let Some(value) = value
                    && (*name == "d" || state.gives_geometry(name, &value, is_svg, is_root))
                {
                    attributes.set(name, value);
                }
                continue;
            }
            if name != "font-size" {
                let font_size = state.font_size;
                set_value(rules, &mut state, parent, name, value)?;
                state.font_size = font_size; // A font may be before the font-size that was read first
            }
        }
        state.hidden = state.hidden || state.undisplayed;
        if state.overflow == "inherit" {
            // visible is what an element has unless given
            state.overflow = if parent.overflow.is_empty() { "visible".into() } else { parent.overflow.clone() };
        }
        if state.blend == "inherit" {
            state.blend = parent.blend.clone();
        }
        if state.isolation == "inherit" {
            state.isolation = parent.isolation.clone();
        }
        state.opacity = f(state.opacity * state.own_opacity);
        if state.decoration != 0 {
            let fill = match (state.invisible, state.fill_current) {
                (true, _) => NONE,
                (_, true) => state.color,
                _ => state.fill,
            };
            let line = TextLine { kinds: state.decoration, fill, alpha: state.drawn_fill_alpha(), own: false };
            state.decoration = 0;
            Rc::make_mut(&mut state.lines).push(line);
        }
        if state.transform != IDENTITY {
            state.matrix = multiply(&parent.matrix, &state.transformed());
        }
        Ok(state)
    }

    /// The state of a mask or a pattern element, which inherits from the elements
    /// it is in, not from the one it is used by, and its attributes. Such an
    /// element is not displayed, and is itself neither moved, faded, clipped nor
    /// masked, as a browser has it.
    pub(crate) fn state_of<'d>(&mut self, doc: &'d XmlDoc, node: NodeId, state: &State) -> R<(State, Attributes<'d>)> {
        let copied = self.rules.set_copied(None);
        let mut base = State {
            paints: state.paints.clone(),
            gradients: state.gradients.clone(),
            patterns: state.patterns.clone(),
            choices: state.choices.clone(),
            viewport: state.viewport,
            ..new_state()
        };
        let elements = self.rules.with_ancestors(node);
        self.count_operations(elements.len() as i64)?;
        let mut attributes = Attributes::default();
        for element in elements {
            self.count_attributes(element)?;
            attributes = Attributes::of(&doc.nodes[element]);
            base = self.element_state(&base, element, &mut attributes)?;
        }
        base.hidden = false;
        base.opacity = 1.0;
        base.matrix = state.matrix;
        self.rules.set_copied(copied);
        Ok((base, attributes))
    }

    /// What the children of the element draw in the state, which is not added to
    /// the image
    pub(crate) fn draw_apart(&mut self, node: NodeId, state: State) -> R<Vec<Clip>> {
        let copied = self.rules.set_copied(None);
        let doc = self.doc.clone();
        let before = self.out.paths.len();
        let outer = std::mem::take(&mut self.blended);
        self.stack.push(Rc::new(state));
        self.reusing.insert(node);
        for &child in &doc.nodes[node].children {
            self.draw(child, false)?;
        }
        self.reusing.remove(&node);
        self.stack.pop();
        if self.blended {
            self.out.isolate(before); // With what is in it alone
        }
        self.blended = outer;
        self.rules.set_copied(copied);
        Ok(shared(self.out.paths.split_off(before)))
    }

    /// Draws the element for draw, sets masked to its state when it has a mask, a
    /// filter or a clip path that waits, and returns how what it draws is
    /// composited
    fn draw_element(&mut self, node: NodeId, used: bool, masked: &mut Option<State>) -> R<Compositing> {
        let Some(parent) = self.stack.last().filter(|_| self.stack.len() + self.tspans <= MAX_SVG_DEPTH).cloned()
        else {
            return Err(depth_error());
        };
        let doc = self.doc.clone();
        let name = doc.nodes[node].local_name();
        if !self.reusing.is_empty() {
            self.count_reused()?;
            self.count_attributes(node)?;
        }
        let mut attributes = Attributes::of(&doc.nodes[node]);
        let mut state = self.element_state(&parent, node, &mut attributes)?;
        if state.origin_in_box && state.transform != IDENTITY {
            // The transform-origin is in the bounding box of the shape, not in the
            // viewport
            let mut bx = bounds(&shape_operations(name, &attributes, &state));
            if bx.is_none()
                && (CONTAINERS.contains(&name) && name != "svg" || matches!(name, "use" | "switch" | "image"))
            {
                if self.unmoved == Some(node) {
                    state.transform = IDENTITY;
                    state.matrix = parent.matrix;
                } else {
                    let own = self.box_of(&parent, node, used)?;
                    bx = (!own.is_empty()).then(|| own.0.into());
                }
            }
            if let Some((x0, y0, x1, y1)) = bx {
                if state.origin.is_empty() {
                    state.origin = "0 0".into();
                }
                let viewport = std::mem::replace(&mut state.viewport, [x1 - x0, y1 - y0]);
                let moved = multiply(&multiply(&parent.matrix, &translate(x0, y0)), &state.transformed());
                state.matrix = multiply(&moved, &translate(-x0, -y0));
                state.viewport = viewport;
            }
        }
        state.hidden = state.hidden || TEMPLATES.contains(&name) && !used;
        if name == "use" {
            // The element it names is drawn as its child, moved by its x and y, and
            // so are its clip path, its mask and its filter
            let x = state.viewport_length(attributes.or_empty("x"), state.viewport[0], 0.0);
            let y = state.viewport_length(attributes.or_empty("y"), state.viewport[1], 0.0);
            state.matrix = multiply(&state.matrix, &translate(x, y));
        }
        state.choices = self.with_language(node, &state.choices);
        let apart = [&state.clip_path, &state.mask, &state.filter].iter().any(|name| !name.is_empty());
        let mut own = Compositing {
            opacity: state.opacity,
            blend: "",
            isolates: state.opacity != 1.0 || apart || state.isolation == "isolate",
            clips: false,
            clip: None,
        };
        if name != "marker" {
            // It is not blended, as in a browser
            own.blend = blend_mode(&state.blend).unwrap_or("");
            own.isolates = own.isolates || !own.blend.is_empty();
        }
        state.opacity = 1.0;
        if state.lines.len() > parent.lines.len() {
            let alpha = state.drawn_fill_alpha();
            if let Some(line) = Rc::make_mut(&mut state.lines).last_mut() {
                line.alpha = alpha; // Faded with the element
            }
        }
        if !state.clip_path.is_empty() && !state.hidden {
            (own.clip, own.clips) = self.clip(&mut state, None)?;
        }
        if !state.mask.is_empty() || !state.filter.is_empty() || own.clips {
            *masked = Some(state.clone());
            self.measuring += 1;
        }
        let size = std::mem::take(&mut self.use_size);
        let marker = self.marker.take();
        if name == "svg" && self.root {
            self.root = false;
            self.read_size(&attributes, &mut state);
            self.enter_root(&mut state)?;
        } else if name == "svg" || name == "symbol" && used {
            if std::mem::take(&mut self.embedded_root) {
                self.enter_embedded_root(&parent, &mut state)?;
            }
            self.enter_viewport(&mut state, &attributes, &size)?;
        } else if let Some([x, y, w, h]) = marker {
            if state.overflow.is_empty() {
                state.overflow = "hidden".into();
            }
            if !state.hidden && state.clips_overflow() {
                self.clip_to_viewport(&mut state, x, y, w, h)?;
            }
        }
        let state = Rc::new(state);
        self.stack.push(state.clone());
        self.draw_content(node, name, &attributes, state)?;
        self.stack.pop();
        Ok(own)
    }

    /// Draws what the element is and what is in it, in its state
    fn draw_content(&mut self, node: NodeId, name: &str, attributes: &Attributes, mut state: Rc<State>) -> R<()> {
        let doc = self.doc.clone();
        if name == "text" {
            return if state.hidden { Ok(()) } else { self.add_text(node, &state, attributes) };
        }
        if name == "use" {
            return self.draw_use(node, attributes, state);
        }
        let mut operations = shape_operations(name, attributes, &state);
        let mut count = if self.reusing.is_empty() { 0 } else { operations.len() as i64 };
        if !state.hidden && !operations.is_empty() {
            count += clip_operations(&state.clips) + state.dash_array.as_ref().map_or(0, |d| d.len() as i64);
        }
        self.count_operations(count)?;
        if name == "line" {
            let state = Rc::make_mut(&mut state);
            state.fill = NONE; // A line has no inside to fill
            state.fill_current = false;
            state.fill_pattern = None;
        }
        let marks = [&state.marker_start, &state.marker_mid, &state.marker_end].iter().any(|id| !id.is_empty());
        let marked = marks
            && !state.hidden
            && !state.invisible
            && !operations.is_empty()
            && matches!(name, "path" | "line" | "polyline" | "polygon");
        if name == "image" {
            self.add_picture(&state, attributes, node)?;
        }
        let drawn = !operations.is_empty();
        let path_length = attributes.or_empty("pathLength");
        if state.dash_array.is_some() && drawn && !path_length.is_empty() {
            Rc::make_mut(&mut state).fit_dashes(&operations, path_length);
        }
        if marked {
            let vertices = vertices(&operations); // Before add_path moves the points
            self.add_marked_path(state, std::mem::take(&mut operations), &vertices)?;
        } else {
            self.add_path(&state, operations)?;
        }
        if name == "switch" {
            return self.draw_switch(node);
        }
        // What is in a shape or a picture is not drawn, nor what is in an element
        // that is none of SVG's
        if !drawn && name != "image" && CONTAINERS.contains(&name) {
            for &child in &doc.nodes[node].children {
                self.draw(child, false)?;
            }
        }
        Ok(())
    }

    /// Draws the element that the use element names. A use of an element being
    /// drawn, one the use is in, is a circular reference, which SVG 1.1 section
    /// 5.6 makes an error, and is not drawn. A marker is drawn on paths alone.
    fn draw_use(&mut self, node: NodeId, attributes: &Attributes, state: Rc<State>) -> R<()> {
        let Some(&target) = self.ids.get(&svg_href(&self.doc.nodes[node].attributes)) else { return Ok(()) };
        if self.doc.nodes[target].local_name() == "marker"
            || state.hidden
            || self.reusing.contains(&target)
            || self.drawing.contains(&target)
        {
            return Ok(());
        }
        let mut parent = (*state).clone();
        // A context-fill in it is that of the use
        parent.context = Some(Rc::new(SvgContext::new(state, None, Some(target))));
        self.stack.push(Rc::new(parent));
        self.reusing.insert(target);
        self.use_size = ["width", "height"].map(|name| attributes.or_empty(name).to_string());
        let copied = self.rules.set_copied(Some(target));
        self.draw(target, true)?;
        self.rules.set_copied(copied);
        self.reusing.remove(&target);
        self.stack.pop();
        Ok(())
    }

    /// Reads the size of the image, of the svg element of the file
    fn read_size(&mut self, attributes: &Attributes, state: &mut State) {
        let (width, height) = (attributes.or_empty("width"), attributes.or_empty("height"));
        let out = &mut self.out;
        (out.w, out.h) = (state.root_length(width), state.root_length(height));
        // viewbox in lower case when there is no viewBox, as an HTML page's parser
        // reads an inline svg, whose files keep it
        out.view_box = attributes.get("viewBox").unwrap_or(attributes.or_empty("viewbox")).to_string();
        out.preserve_aspect_ratio = attributes.or_empty("preserveAspectRatio").to_string();
        out.has_units = has_unit(width) || has_unit(height);
        out.in_units = out.view_box.is_empty() && out.w > 0.0 && out.h > 0.0 && out.has_units;
        state.viewport = [out.w, out.h];
        if out.in_units {
            state.viewport = [f(out.w / SVG_PIXEL), f(out.h / SVG_PIXEL)];
        }
        if let Some([_, _, w, h]) = parse_svg_numbers(&out.view_box).as_deref() {
            state.viewport = [*w, *h];
        }
    }

    /// Gives the svg element of the file its background, and its transform, which
    /// moves the image as it is drawn, after its viewBox is fitted to its size,
    /// and around the middle of it unless its transform-origin says where
    fn enter_root(&mut self, state: &mut State) -> R<()> {
        if state.transform == IDENTITY && state.background_alpha == 0.0 {
            return Ok(());
        }
        let out = &self.out;
        let pixel = if out.has_units { SVG_PIXEL } else { 1.0 };
        let (mut w, mut h) = (out.w / pixel, out.h / pixel);
        let mut fitted = IDENTITY;
        let numbers = parse_svg_numbers(&out.view_box).filter(|b| b.len() == 4 && b[2] > 0.0 && b[3] > 0.0);
        if let Some(bx) = numbers {
            if w == 0.0 && h == 0.0 {
                (w, h) = (bx[2], bx[3]);
            } else if w == 0.0 {
                w = h * bx[2] / bx[3];
            } else if h == 0.0 {
                h = w * bx[3] / bx[2];
            }
            let (sx, sy, tx, ty) = fit(&bx, w, h, &out.preserve_aspect_ratio);
            fitted = [sx, 0.0, 0.0, sy, tx - bx[0] * sx, ty - bx[1] * sy];
        }
        let Some(inverse) = finite_inverse(&fitted).filter(|_| w > 0.0 && h > 0.0) else { return Ok(()) };
        if state.transform != IDENTITY {
            let origin = if state.origin.is_empty() { "50% 50%".into() } else { state.origin.clone() };
            let moved = State { viewport: [w, h], origin, ..state.clone() };
            state.matrix = multiply(&inverse, &multiply(&moved.transformed(), &fitted));
        }
        if state.background_alpha > 0.0 && !state.hidden {
            let behind = State {
                matrix: inverse,
                fill: state.background,
                fill_alpha: state.background_alpha,
                choices: state.choices.clone(),
                ..new_state()
            };
            self.add_path(&behind, Bounds([0.0, 0.0, w, h]).operations(&IDENTITY))?;
        }
        Ok(())
    }

    /// enter_root for a file in an image element, whose size is that of the viewport
    /// it is in
    fn enter_embedded_root(&mut self, around: &State, state: &mut State) -> R<()> {
        if state.transform != IDENTITY && state.origin.is_empty() {
            state.origin = "50% 50%".into();
            state.matrix = multiply(&around.matrix, &state.transformed());
        }
        if state.background_alpha == 0.0 || state.hidden {
            return Ok(());
        }
        let behind = State {
            matrix: around.matrix,
            fill: state.background,
            fill_alpha: state.background_alpha,
            clips: around.clips.clone(),
            choices: around.choices.clone(),
            ..new_state()
        };
        let [w, h] = around.viewport;
        self.add_path(&behind, Bounds([0.0, 0.0, w, h]).operations(&IDENTITY))
    }

    /// Sets the user space of a nested svg element, or of a symbol a use element
    /// draws: moved by its x and y, and its viewBox fitted to its width and
    /// height, which the use element may give, and which are those of the viewport
    /// it is in unless given; a percentage is of that viewport. A viewBox or a
    /// size of nothing draws nothing. What is drawn is clipped to the viewport, as
    /// hidden is the overflow of these elements unless given or inherit, the value
    /// of the parent; a viewport of no known size clips nothing.
    fn enter_viewport(&mut self, state: &mut State, attributes: &Attributes, size: &[String; 2]) -> R<()> {
        if state.overflow.is_empty() {
            state.overflow = "hidden".into();
        }
        let given = |i: usize, name| if size[i].is_empty() { attributes.or_empty(name) } else { &size[i] };
        let (width, height) = (given(0, "width"), given(1, "height"));
        let [across, down] = state.viewport;
        let mut w = state.viewport_length(width, across, across);
        let mut h = state.viewport_length(height, down, down);
        let x = state.viewport_length(attributes.or_empty("x"), across, 0.0);
        let y = state.viewport_length(attributes.or_empty("y"), down, 0.0);
        let bx = parse_svg_numbers(attributes.or_empty("viewBox")).filter(|b| b.len() == 4);
        // A viewport of no known size, of an svg element with neither a size nor a
        // viewBox, leaves the viewBox as it is
        if let Some(bx) = &bx {
            if w == 0.0 && width.is_empty() {
                w = bx[2];
            }
            if h == 0.0 && height.is_empty() {
                h = bx[3];
            }
        }
        if bx.as_ref().is_some_and(|bx| bx[2] <= 0.0 || bx[3] <= 0.0)
            || !width.is_empty() && w <= 0.0
            || !height.is_empty() && h <= 0.0
        {
            state.hidden = true;
            return Ok(());
        }
        if !state.hidden && w > 0.0 && h > 0.0 && state.clips_overflow() {
            self.clip_to_viewport(state, x, y, w, h)?;
        }
        let mut m = translate(x, y);
        state.viewport = [w, h];
        if let Some(bx) = bx {
            let (sx, sy, tx, ty) = fit(&bx, w, h, attributes.or_empty("preserveAspectRatio"));
            m = multiply(&m, &[sx, 0.0, 0.0, sy, tx, ty]);
            m = multiply(&m, &translate(-bx[0], -bx[1]));
            state.viewport = [bx[2], bx[3]];
        }
        state.matrix = multiply(&state.matrix, &m);
        Ok(())
    }

    /// Clips the element to the rectangle, in the user space it is in before it
    /// enters its viewport
    pub(crate) fn clip_to_viewport(&mut self, state: &mut State, x: f64, y: f64, w: f64, h: f64) -> R<()> {
        let mut b = Builder::default();
        b.rectangle(x, y, w, h);
        transform_all(&state.matrix, &mut b.operations);
        let count = b.operations.len() as i64;
        let clip = Rc::new(RefCell::new(new_path(b.operations)));
        self.out.clip_shapes.push(clip.clone());
        state.clips.push(clip);
        self.count_operations(count)
    }

    /// Keeps the operations of what is not painted, for the bounding box of the
    /// element it is in, when that is needed
    pub(crate) fn add_unpainted(&mut self, mut operations: Vec<PathOp>, m: &Matrix) -> R<()> {
        if self.measuring == 0 {
            return Ok(());
        }
        transform_all(m, &mut operations);
        let count = operations.len() as i64;
        let path = Rc::new(RefCell::new(new_path(operations)));
        self.unpainted.push(path.clone());
        self.out.clip_shapes.push(path); // Scaled and moved with the image
        self.count_operations(count)
    }

    /// Adds a path with markers, in the order of its paint-order: its fill, its
    /// stroke and the markers
    fn add_marked_path(&mut self, state: Rc<State>, operations: Vec<PathOp>, vertices: &[Vertex]) -> R<()> {
        let bx = bounds(&operations)
            .map(|(x0, y0, x1, y1)| vec![new_path_op('M', f(x0), f(y0)), new_path_op('L', f(x1), f(y1))]);
        let context = Rc::new(SvgContext::new(state.clone(), bx, None));
        let without_fill = |state: &State| State {
            fill: NONE,
            fill_gradient: None,
            fill_pattern: None,
            fill_current: false,
            ..state.clone()
        };
        let without_stroke = |state: &State| State {
            stroke: NONE,
            stroke_gradient: None,
            stroke_pattern: None,
            stroke_current: false,
            ..state.clone()
        };
        if state.markers_at < 2 {
            let first = match (state.markers_at, state.stroke_first) {
                (1, true) => &without_fill(&state),
                (1, false) => &without_stroke(&state),
                _ => &*state,
            };
            self.add_path(first, operations.clone())?;
        }
        self.draw_markers(&context, vertices)?;
        if state.markers_at > 0 {
            let last = match (state.markers_at, state.stroke_first) {
                (1, true) => &without_stroke(&state),
                (1, false) => &without_fill(&state),
                _ => &*state,
            };
            self.add_path(last, operations)?;
        }
        Ok(())
    }

    /// The bounding box of what an element draws, in the user space it is in, by
    /// drawing it once more without its transform, once for each place it has other
    /// sizes in. The size of a text is not known yet, so it is in none.
    fn box_of(&mut self, around: &State, node: NodeId, used: bool) -> R<Bounds> {
        let key = BoxKey {
            node,
            used,
            size: if used { self.use_size.clone() } else { Default::default() },
            around: [around.viewport[0], around.viewport[1], around.font_size].map(f64::to_bits),
        };
        if let Some(bx) = self.boxes.get(&key) {
            return Ok(*bx);
        }
        let Some(inverse) = finite_inverse(&around.matrix) else { return Ok(Bounds::NONE) };
        let (before, blended, unpainted) = (self.out.paths.len(), self.blended, self.unpainted.len());
        let (size, marker) = (self.use_size.clone(), self.marker);
        let unmoved = self.unmoved.replace(node);
        self.measuring += 1;
        self.drawing.remove(&node);
        self.draw(node, used)?;
        self.drawing.insert(node);
        self.measuring -= 1;
        (self.use_size, self.marker, self.unmoved) = (size, marker, unmoved);
        self.blended = blended;
        let mut bx = extent(&mut self.out.paths[before..].iter(), &inverse);
        for path in self.unpainted.get(unpainted..).unwrap_or(&[]) {
            bx = bx.with(extent(&mut std::iter::once(&*path.borrow()), &inverse));
        }
        self.out.paths.truncate(before);
        self.unpainted.truncate(unpainted);
        self.boxes.insert(key, bx);
        Ok(bx)
    }

    /// Finds the bounding box of the use whose gradient or pattern the state
    /// paints with, by drawing once more what it names
    fn measure_contexts(&mut self, state: &State) -> R<()> {
        for (context, painted) in [
            (&state.fill_context, state.fill_gradient.is_some() || state.fill_pattern.is_some()),
            (&state.stroke_context, state.stroke_gradient.is_some() || state.stroke_pattern.is_some()),
        ] {
            let Some(context) = context.as_ref().filter(|context| painted && context.uses.get().is_some()) else {
                continue;
            };
            let Some(target) = context.uses.take() else { continue };
            let Some(inverse) = finite_inverse(&context.state.matrix) else { continue };
            let (before, unpainted) = (self.out.paths.len(), self.unpainted.len());
            let blended = self.blended;
            self.stack.push(Rc::new(State { context: None, ..(*context.state).clone() }));
            let first = self.reusing.insert(target);
            self.measuring += 1;
            let (size, marker) = (std::mem::take(&mut self.use_size), self.marker.take());
            let copied = self.rules.set_copied(Some(target));
            self.draw(target, true)?;
            self.rules.set_copied(copied);
            (self.use_size, self.marker) = (size, marker);
            self.measuring -= 1;
            if first {
                self.reusing.remove(&target);
            }
            self.stack.pop();
            self.blended = blended;
            let mut bx = extent(&mut self.out.paths[before..].iter(), &inverse);
            for path in self.unpainted.get(unpainted..).unwrap_or(&[]) {
                bx = bx.with(extent(&mut std::iter::once(&*path.borrow()), &inverse));
            }
            self.out.paths.truncate(before);
            self.unpainted.truncate(unpainted);
            if !bx.is_empty() {
                *context.bx.borrow_mut() = Some(bx.operations(&IDENTITY));
            }
        }
        Ok(())
    }

    /// Adds the operations of a path or a shape to the image, in the space of the
    /// svg element, with what the state draws them with, unless they draw nothing:
    /// a shape in <defs> or of no size, or with neither a fill nor a stroke
    fn add_path(&mut self, state: &State, mut operations: Vec<PathOp>) -> R<()> {
        let m = state.matrix;
        let det = determinant(&m);
        if state.hidden || operations.is_empty() || det == 0.0 {
            return Ok(());
        }
        if state.invisible {
            return self.add_unpainted(operations, &m);
        }
        let mut path = new_path(Vec::new());
        path.fill = if state.fill_current { state.color } else { state.fill };
        path.stroke = if state.stroke_current { state.color } else { state.stroke };
        path.fill_alpha = state.drawn_fill_alpha();
        path.stroke_alpha = state.drawn_stroke_alpha();
        // A fill of a gradient: its shading, or its one color, at the opacity
        // of its stops, in the space of the shape as it is before it is moved
        self.measure_contexts(state)?;
        let (fill_context, stroke_context) = (state.fill_context.as_deref(), state.stroke_context.as_deref());
        let pieces = &mut self.out.shading_pieces;
        if let Some(gradient) = &state.fill_gradient
            && !state.fill_current
            && path.fill != NONE
            && let Some(fill) = gradient.fill(state, fill_context, &operations, 0.0, pieces)
        {
            path.fill_alpha = f(path.fill_alpha * fill.alpha);
            if fill.solid {
                path.fill = fill.color;
            } else {
                path.gradient = Some(fill);
            }
        }
        let reach = stroke_reach(state.stroke_width, state.miter_limit);
        if let Some(gradient) = &state.stroke_gradient
            && !state.stroke_current
            && path.stroke != NONE
            && state.stroke_width > 0.0
            && let Some(stroke) = gradient.fill(state, stroke_context, &operations, reach, pieces)
        {
            path.stroke_alpha = f(path.stroke_alpha * stroke.alpha);
            if stroke.solid {
                path.stroke = stroke.color;
            } else {
                path.stroke_gradient = Some(stroke);
            }
        }
        if let Some(pattern) = &state.fill_pattern
            && let Some(fill) = self.pattern_fill(pattern, state, fill_context, &operations)?
        {
            path.pattern = Some(fill);
            path.fill = BLACK; // Not drawn: the pattern is
            path.fill_alpha = f(state.fill_opacity * state.opacity);
        }
        if let Some(pattern) = &state.stroke_pattern
            && state.stroke_width > 0.0
            && let Some(stroke) = self.pattern_fill(pattern, state, stroke_context, &operations)?
        {
            path.stroke_pattern = Some(stroke);
            path.stroke = BLACK;
            path.stroke_alpha = f(state.stroke_opacity * state.opacity);
        }
        if path.fill_alpha == 0.0 {
            path.fill = NONE;
        }
        if path.stroke_alpha == 0.0 || state.stroke_width == 0.0 {
            path.stroke = NONE;
        }
        if path.fill == NONE && path.stroke == NONE {
            return self.add_unpainted(operations, &m);
        }
        let mut scale = det.abs().sqrt();
        if state.non_scaling {
            // As wide in the image as it says, whatever the transform
            scale = 1.0;
            path.non_scaling = true;
        } else if path.stroke != NONE {
            path.pen = stroke_pen(&m);
        }
        path.stroke_width = f(state.stroke_width * scale);
        path.even_odd = state.even_odd;
        path.line_cap = state.line_cap;
        path.line_join = state.line_join;
        path.miter_limit = state.miter_limit;
        path.stroke_first = state.stroke_first;
        if let Some(dashes) = &state.dash_array {
            path.dash_array = Some(dashes.iter().map(|&length| f(length * scale)).collect());
            path.dash_offset = f(state.dash_offset * scale);
        }
        path.clips = state.clips.clone();
        path.choices = state.choices.clone();
        transform_all(&m, &mut operations);
        if path.stroke != NONE && state.line_cap == SQUARE {
            stretch_dots(&mut operations, &m);
        }
        path.operations = operations;
        self.out.paths.push(path);
        Ok(())
    }

    /// The choices of an element with the test of its systemLanguage, by the rule
    /// of a switch: a switch of the one child. It is the same test each time the
    /// element is drawn, so the number of them is that of the file.
    pub(crate) fn with_language(&mut self, node: NodeId, choices: &[Choice]) -> Vec<Choice> {
        let Some(value) = attribute(&self.doc.nodes[node].attributes, "systemLanguage") else {
            return choices.to_vec();
        };
        let switches = &mut self.out.switches;
        let test = self.tests.entry(node).or_insert_with(|| {
            let languages = vec![Some(svg_languages(value))];
            let test = Rc::new(RefCell::new(Switch { languages, chosen: -1 }));
            switches.push(test.clone());
            test
        });
        with_choice(choices, Choice { of: test.clone(), child: 0 })
    }

    /// Reads the children of the switch that may be drawn. A switch that is drawn
    /// again by a use element is the same switch, so the number of switches is
    /// that of the file.
    fn draw_switch(&mut self, node: NodeId) -> R<()> {
        let (switch, children) = match self.switches.get(&node) {
            Some(read) => read.clone(),
            None => {
                let read = self.new_switch(node);
                self.switches.insert(node, read.clone());
                self.out.switches.push(read.0.clone());
                read
            }
        };
        let Some(state) = self.stack.last().cloned() else { return Ok(()) };
        for (child, &node) in children.iter().enumerate() {
            let choices = with_choice(&state.choices, Choice { of: switch.clone(), child });
            self.stack.pop();
            self.stack.push(Rc::new(State { choices, ..(*state).clone() }));
            self.draw(node, false)?;
        }
        Ok(())
    }

    /// The switch of the element: the children it can draw, up to the first with
    /// no systemLanguage, which is drawn when none before it is
    fn new_switch(&self, node: NodeId) -> (Rc<RefCell<Switch>>, Vec<NodeId>) {
        let (mut languages, mut children) = (Vec::new(), Vec::new());
        for &child in &self.doc.nodes[node].children {
            let node = &self.doc.nodes[child];
            // One that asks for an extension is not drawn, as PDFjet has none
            if !DRAWN.contains(&node.local_name()) || attribute(&node.attributes, "requiredExtensions").is_some() {
                continue;
            }
            children.push(child);
            let value = attribute(&node.attributes, "systemLanguage");
            languages.push(value.map(svg_languages));
            if value.is_none() {
                break; // Nothing after it can be drawn
            }
        }
        (Rc::new(RefCell::new(Switch { languages, chosen: -1 })), children)
    }
}

/// Whether the element is a gradient
pub(crate) fn is_gradient(node: &XmlNode) -> bool {
    matches!(node.local_name(), "linearGradient" | "radialGradient")
}

/// Chooses the first child that has the language, or no systemLanguage
fn choose(switch: &mut Switch, language: &str) {
    let has = |languages: &Option<Vec<String>>| languages.as_ref().is_none_or(|l| l.iter().any(|x| x == language));
    switch.chosen = switch.languages.iter().position(has).map_or(-1, |p| p as i64);
}

/// How an SVG is read, as the options of SVGImage's constructor
#[derive(Clone, Copy, Default)]
pub struct SvgOptions {
    /// Its text read and drawn, as pdfjet.com's tools read it; when false,
    /// it is left out
    pub text: bool,
}

/// The copies made of what the paths of an image share, by what they copy
#[derive(Default)]
struct Copier {
    clips: HashMap<*const RefCell<SvgPath>, Clip>,
    texts: HashMap<*const RefCell<SvgText>, Rc<RefCell<SvgText>>>,
    switches: HashMap<*const RefCell<Switch>, Rc<RefCell<Switch>>>,
    tiles: HashMap<*const Tile, Rc<Tile>>,
    filters: HashMap<*const Filter, Rc<Filter>>,
}

impl Copier {
    fn switch(&mut self, s: &Rc<RefCell<Switch>>) -> Rc<RefCell<Switch>> {
        if let Some(c) = self.switches.get(&Rc::as_ptr(s)) {
            return c.clone();
        }
        let b = s.borrow();
        let c = Rc::new(RefCell::new(Switch { languages: b.languages.clone(), chosen: b.chosen }));
        self.switches.insert(Rc::as_ptr(s), c.clone());
        c
    }

    fn choices(&mut self, choices: &[Choice]) -> Vec<Choice> {
        choices.iter().map(|c| Choice { of: self.switch(&c.of), child: c.child }).collect()
    }

    fn runs(&mut self, runs: &[TextRun]) -> Vec<TextRun> {
        let copied = runs.iter().map(|run| TextRun {
            choices: self.choices(&run.choices),
            fill_pattern: run.fill_pattern.as_ref().map(|p| self.pattern(p)),
            stroke_pattern: run.stroke_pattern.as_ref().map(|p| self.pattern(p)),
            ..run.clone()
        });
        copied.collect()
    }

    fn text(&mut self, t: &Rc<RefCell<SvgText>>) -> Rc<RefCell<SvgText>> {
        if let Some(c) = self.texts.get(&Rc::as_ptr(t)) {
            return c.clone();
        }
        let b = t.borrow();
        let runs = self.runs(&b.runs);
        let all = b.all.as_ref().map(|all| self.runs(all));
        let c = Rc::new(RefCell::new(b.of_runs(runs, all)));
        self.texts.insert(Rc::as_ptr(t), c.clone());
        c
    }

    fn tile(&mut self, t: &Rc<Tile>) -> Rc<Tile> {
        if let Some(c) = self.tiles.get(&Rc::as_ptr(t)) {
            return c.clone();
        }
        let c = Rc::new(Tile { paths: self.clips(&t.paths), matrix: t.matrix.clone() });
        self.tiles.insert(Rc::as_ptr(t), c.clone());
        c
    }

    fn pattern(&mut self, p: &PatternFill) -> PatternFill {
        PatternFill { tile: self.tile(&p.tile), ..p.clone() }
    }

    /// The filter, whose feImage steps draw tiles of their own
    fn filter(&mut self, filter: &Rc<Filter>) -> Rc<Filter> {
        if let Some(c) = self.filters.get(&Rc::as_ptr(filter)) {
            return c.clone();
        }
        let mut copy = None;
        for (i, step) in filter.steps.iter().enumerate() {
            if let Some(pixels) = step.pixels.with_tile(|tile| self.tile(tile)) {
                copy.get_or_insert_with(|| (**filter).clone()).steps[i].pixels = Rc::new(pixels);
            }
        }
        let copy = copy.map_or_else(|| filter.clone(), Rc::new);
        self.filters.insert(Rc::as_ptr(filter), copy.clone());
        copy
    }

    fn path(&mut self, p: &SvgPath) -> SvgPath {
        let mut path = p.clone();
        path.pattern = p.pattern.as_ref().map(|p| self.pattern(p));
        path.stroke_pattern = p.stroke_pattern.as_ref().map(|p| self.pattern(p));
        path.clips = self.clips(&p.clips);
        path.choices = self.choices(&p.choices);
        path.text = p.text.as_ref().map(|t| self.text(t));
        path.parts = self.clips(&p.parts);
        path.group = p.group.as_ref().map(|g| Group {
            paths: self.clips(&g.paths),
            mask: g.mask.as_ref().map(|mask| self.clips(mask)),
            ..*g
        });
        if let Some(filter) = &mut path.filter {
            filter.filter = self.filter(&filter.filter);
            filter.unpainted = self.clips(&filter.unpainted);
        }
        path
    }

    fn clips(&mut self, clips: &[Clip]) -> Vec<Clip> {
        clips.iter().map(|clip| self.clip(clip)).collect()
    }

    fn clip(&mut self, c: &Clip) -> Clip {
        if let Some(copy) = self.clips.get(&Rc::as_ptr(c)) {
            return copy.clone();
        }
        let copy = Rc::new(RefCell::new(self.path(&c.borrow())));
        self.clips.insert(Rc::as_ptr(c), copy.clone());
        copy
    }
}

/// An SVG read into its paths. It draws the <path>, <rect>, <circle>,
/// <ellipse>, <line>, <polyline> and <polygon> elements, in groups or not, with
/// their transforms, and the fill, stroke, stroke-width, stroke-dasharray,
/// stroke-dashoffset, fill-rule, stroke-linecap, stroke-linejoin,
/// stroke-miterlimit, opacity, fill-opacity, stroke-opacity, visibility,
/// paint-order, clip-path, mask and markers they have or inherit, as attributes,
/// in a style attribute or in the rules of a <style> element, wherever it is,
/// for the names of elements, ids, classes and *, one or several together, in
/// others or, with >, directly in them; an @media and the like are left out, and
/// so is a value of a property of more than 4096 bytes. It draws the elements a
/// <use> element names, a <symbol> at the size of the <use>, a nested <svg> at
/// its x, y and viewBox, the first child of a <switch> that it can draw and
/// whose systemLanguage has the language of the PDF, which is known when the
/// image is drawn, and, of any element, one whose systemLanguage has that
/// language or that has none, and <text> and <tspan> elements with their x, y,
/// dx, dy, font-size, font-weight, text-anchor and dominant-baseline, in the
/// fonts given.
///
/// A linearGradient or radialGradient fill or stroke is drawn as a gradient of
/// the PDF, a shading, with its stops, gradientUnits, gradientTransform,
/// spreadMethod and the attributes and stops it takes by href; stops of
/// different opacities fade it, through a soft mask. The stroke of a text is
/// drawn as a gradient in a soft mask. The width, height, viewBox and
/// preserveAspectRatio of the <svg> element give the size of the image, and what
/// is drawn outside it is cut off, as a browser does, and so is what a <symbol>,
/// a <marker> or a nested <svg> draws outside its viewport, unless its overflow
/// is visible or auto. A width or height in px, or with no unit, is that many
/// points, where a browser draws a px as three quarters of a point: a 24 px icon
/// is 24 points wide. A size in in, mm, cm, pt or pc is exact, so use one of
/// those when the printed size matters.
///
/// A <clipPath> clips with its shapes and its <text> elements, in its units and
/// inside its own clip-path. One that a single path of a PDF cannot hold, as of
/// shapes of different rules, is drawn as a soft mask. A <mask> fades what its
/// element draws, as one group, by the luminosity or, with a mask-type or
/// mask-mode of alpha, the alpha of what is in it, in its maskUnits,
/// maskContentUnits and color-interpolation. A <pattern> fills or strokes as a
/// tiling pattern of the PDF, with its units, transform, viewBox and what it
/// takes by href; tiles of less than a tenth of a point are not drawn. An
/// <image> draws the PNG, JPEG, BMP, WebP or SVG picture that is in the file itself, a
/// data URL, but for a JPEG in CMYK: PDFjet does not open the files and addresses
/// an SVG names. An opacity fades what an element draws as one group too, the
/// fill and the stroke of a shape together. A <textPath> places the letters of
/// its text along the path its href names, or that of its path attribute, by its
/// startOffset and its side, and those past the ends of the path are not drawn.
///
/// A <filter> draws with all the steps of SVG, and so do the functions of a
/// filter property, such as drop-shadow, blur, grayscale and sepia. Shadows,
/// blurs, blends and changes of color leave the shapes shapes, the texts texts
/// and a JPEG as it is in the file, with a picture under or over them for what is
/// blurred. The other steps, such as feTurbulence, feDiffuseLighting,
/// feConvolveMatrix and feDisplacementMap, make a picture of what the element
/// draws, of 72 to 360 pixels to the inch, in which a JPEG is not drawn: an
/// element that needs one there is drawn without its filter. An image with more
/// filters than can be drawn in some seconds has coarser ones, and then the PDF
/// is not completed. The mix-blend-mode of an element mixes it with what is under
/// it in the image, not with what is on the page under the image, and up to the
/// element it is in that has an opacity, a clip-path, a mask, a filter, a blend
/// mode or the isolation isolate, as in a browser; plus-lighter, and the blend
/// mode of a tspan, are not drawn, and what a filter blurs in its own colors is
/// blurred without blend modes.
///
/// It is an error for a file that nests what it draws more than 48 deep, or that
/// draws more than 4,000,000 path operations again, by use elements, markers,
/// clip paths and masks, or reads more than 20,000,000 characters of attributes
/// again for them, or whose PNG, BMP and WebP pictures have more than 50,000,000
/// pixels: a tenth of each in WebAssembly.
pub struct SvgImage {
    pub x: f64,
    pub y: f64,
    w: f64,
    h: f64,
    pub paths: Vec<SvgPath>,
    clip_shapes: Vec<Clip>,
    switches: Vec<Rc<RefCell<Switch>>>,
    shading_pieces: i64,
    /// What its patterns draw, whose paths are among the clip shapes
    tiles: Vec<Rc<Tile>>,
    /// An element has a filter
    filtered: bool,
    /// How much larger scale_by made it
    factor: f64,
    /// Its width or its height is in a unit
    has_units: bool,
    /// The copies of an image with filters, by their scale
    scaled: Rc<RefCell<HashMap<u64, SvgImage>>>,
    /// Its pictures in the new colors of its filters, which its copies share
    pub(crate) recolored: RecoloredPictures,
}

/// The scales an image with filters is kept at: past them, what is blurred is
/// drawn again
const MAX_SCALES: usize = 16;

impl SvgImage {
    /// Whether an element has a filter
    pub(crate) fn has_filters(&self) -> bool {
        self.filtered
    }

    /// Whether what is drawn depends on the language
    pub(crate) fn has_switches(&self) -> bool {
        !self.switches.is_empty()
    }

    /// The pieces of the shadings of the gradients of its shapes
    pub(crate) fn shading_pieces(&self) -> i64 {
        self.shading_pieces
    }

    /// How much larger scale_by made it
    pub(crate) fn factor(&self) -> f64 {
        self.factor
    }

    /// Whether its width or its height is in a unit, such as mm
    pub(crate) fn has_units(&self) -> bool {
        self.has_units
    }

    /// The SVG of the text, read without its text elements
    pub fn new(svg: &str) -> Result<SvgImage, String> {
        SvgImage::with_options(svg, SvgOptions { text: false })
    }

    /// The SVG of the text with its text elements, as pdfjet.com's Markdown
    /// to PDF reads it (`new SVGImage(text, { text: true })`)
    pub fn new_with_text(svg: &str) -> Result<SvgImage, String> {
        SvgImage::with_options(svg, SvgOptions { text: true })
    }

    /// The SVG of the text, with its text or not, as `new SVGImage(svg,
    /// options)`
    pub fn with_options(svg: &str, options: SvgOptions) -> Result<SvgImage, String> {
        let source = if options.text { Cow::Borrowed(svg) } else { Cow::Owned(svg_without_text(svg)) };
        let doc = crate::xml_parser::parse_xml_skipping_doctype(&source).map_err(|e| format!("parsing SVG: {e}"))?;
        let root = doc.root;
        let mut reader = Reader::of(Rc::new(doc), options.text)?;
        reader.draw(root, false)?;
        let mut out = reader.out;
        if reader.blended {
            out.isolate(0); // With what is in the image, not with the page under it
        }
        out.fit()?;
        Ok(SvgImage {
            x: 0.0,
            y: 0.0,
            w: out.w,
            h: out.h,
            paths: out.paths,
            clip_shapes: out.clip_shapes,
            switches: out.switches,
            shading_pieces: out.shading_pieces,
            filtered: out.filtered,
            factor: 1.0,
            has_units: out.has_units,
            scaled: Rc::default(),
            recolored: Rc::default(),
            tiles: out.tiles,
        })
    }

    /// A copy of the image that shares nothing with it, its clip paths,
    /// texts and switches copied once each, shared in the copy as in the
    /// image: scaling the copy leaves the image as it is
    pub fn deep_clone(&self) -> SvgImage {
        let mut c = Copier::default();
        let paths = self.paths.iter().map(|p| c.path(p)).collect();
        SvgImage {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            paths,
            clip_shapes: c.clips(&self.clip_shapes),
            switches: self.switches.iter().map(|s| c.switch(s)).collect(),
            shading_pieces: self.shading_pieces,
            filtered: self.filtered,
            factor: self.factor,
            has_units: self.has_units,
            scaled: Rc::default(),
            recolored: self.recolored.clone(),
            tiles: self.tiles.iter().map(|t| c.tile(t)).collect(),
        }
    }

    /// A copy of the image scaled by the factor. One of an image with filters
    /// has what they draw once a copy of the same scale drew it.
    pub(crate) fn scaled_copy(&self, factor: f64) -> SvgImage {
        let copy = |image: &SvgImage| {
            let mut copy = image.deep_clone();
            copy.scale_by(factor);
            copy
        };
        if !self.filtered {
            return copy(self);
        }
        let mut scaled = self.scaled.borrow_mut();
        let count = scaled.len();
        match scaled.entry(factor.to_bits()) {
            std::collections::hash_map::Entry::Occupied(kept) => kept.get().deep_clone(),
            std::collections::hash_map::Entry::Vacant(place) if count < MAX_SCALES => {
                place.insert(copy(self)).deep_clone()
            }
            _ => copy(self),
        }
    }

    pub fn get_width(&self) -> f64 {
        self.w
    }

    pub fn get_height(&self) -> f64 {
        self.h
    }

    pub fn scale_by(&mut self, factor: f64) {
        let factor = f(factor);
        let scaled = [factor, 0.0, 0.0, factor, 0.0, 0.0];
        for tile in &self.tiles {
            tile.matrix.set(multiply(&scaled, &tile.matrix.get()));
        }
        let scale = |path: &mut SvgPath| {
            path.scale_stroke(factor);
            if let Some(text) = &path.text {
                for v in text.borrow_mut().matrix.iter_mut() {
                    *v *= factor;
                }
            }
            path.transform_paints(&scaled);
            for op in &mut path.operations {
                for v in [&mut op.x1, &mut op.y1, &mut op.x2, &mut op.y2, &mut op.x, &mut op.y] {
                    *v = f(*v * factor);
                }
            }
        };
        self.paths.iter_mut().for_each(scale);
        for path in &self.clip_shapes {
            scale(&mut path.borrow_mut());
        }
        self.factor *= factor;
        self.w = f(self.w * factor);
        self.h = f(self.h * factor);
    }

    pub fn set_location(&mut self, x: f64, y: f64) {
        self.x = f(x);
        self.y = f(y);
    }

    pub fn width(&self) -> f64 {
        self.w
    }

    pub fn height(&self) -> f64 {
        self.h
    }

    /// Whether it has a text, in its paths, their masks or its clip paths,
    /// which needs a font
    pub(crate) fn has_text(&self) -> bool {
        self.paths.iter().any(|p| p.text.is_some()) || self.clip_shapes.iter().any(|c| c.borrow().text.is_some())
    }

    /// The paths of the language's choices, as chosenPaths; those of the
    /// groups and of their masks are asked is_chosen as they are
    /// drawn
    pub fn chosen_paths(&self, language: &str) -> Vec<&SvgPath> {
        if self.switches.is_empty() {
            return self.paths.iter().collect();
        }
        let primary = primary_language(language);
        for c in &self.switches {
            choose(&mut c.borrow_mut(), &primary);
        }
        self.paths.iter().filter(|p| p.is_chosen()).collect()
    }

    /// Whether something of the image is drawn outside its size, which is cut off
    /// then: a point of a path, wider by half its stroke, or the box of a run of a
    /// text, from its ascent to its descent
    pub fn overflows(&self, paths: &[&SvgPath], page_height: f64) -> bool {
        if self.w <= 0.0 || self.h <= 0.0 {
            return false;
        }
        // By more than a hundredth of a point
        let outside = |px: f64, py: f64, margin: f64| {
            let e = f(f(0.01) - margin);
            px < -e || py < -e || px > f(self.w + e) || py > f(self.h + e)
        };
        for path in paths {
            if path.filter.is_some() {
                return true;
            }
            if let Some(group) = &path.group
                && group.paths.iter().map(|p| p.borrow()).any(|p| p.is_chosen() && self.overflows(&[&p], page_height))
            {
                return true;
            }
            if let Some(text) = &path.text {
                let text = text.borrow();
                let m = &text.matrix;
                for run in text.runs.iter().filter(|run| !run.text.is_empty()) {
                    let mut margin = 0.0;
                    if run.stroke != NONE {
                        margin = f(stroke_reach(run.stroke_width, run.miter_limit) * largest_scale(m));
                    }
                    for (cx, cy) in run.corners(run.font_size, f(f(0.3) * run.font_size)) {
                        let (x, y) = transform_point(m, cx, cy);
                        if outside(x, y, margin) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if !self.is_writable(path, page_height) {
                continue; // Not drawn
            }
            let margin = if path.stroke != NONE { path.reach_of_stroke() } else { 0.0 };
            for op in &path.operations {
                if outside(op.x, op.y, margin)
                    || (op.cmd == 'C' && (outside(op.x1, op.y1, margin) || outside(op.x2, op.y2, margin)))
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn is_writable(&self, path: &SvgPath, page_height: f64) -> bool {
        if !is_writable(path.stroke_width) {
            return false;
        }
        if path.stroke != NONE
            && let Some(d) = &path.dash_array
            && (!d.iter().all(|&l| is_writable(l)) || !is_writable(dash_phase(path)))
        {
            return false;
        }
        self.are_writable(&path.operations, page_height) && self.clips_are_writable(&path.clips, page_height)
    }

    /// clipsAreWritable: the clip paths' points, and the sizes and text
    /// matrices of the glyphs of a clip path of texts
    pub fn clips_are_writable(&self, clips: &[Clip], page_height: f64) -> bool {
        clips.iter().all(|clip| {
            let clip = clip.borrow();
            self.are_writable(&clip.operations, page_height)
                && clip.parts.iter().all(|part| {
                    let part = part.borrow();
                    let text = part.text.as_ref().expect("a text of the clip path").borrow();
                    text.runs.iter().all(|run| {
                        !run_clips(run)
                            || (is_writable(run.font_size)
                                && pieces_are_writable(&self.text_pieces(&text, run, page_height)))
                    })
                })
        })
    }

    /// The texts drawn, of the paths and of the clip paths, which the page
    /// places in their fonts before it draws them
    pub fn texts_of(&self, paths: &[&SvgPath]) -> Vec<Rc<RefCell<SvgText>>> {
        let mut texts = Vec::new();
        for path in paths {
            if let Some(t) = &path.text {
                texts.push(t.clone());
            }
        }
        for c in &self.clip_shapes {
            if let Some(t) = &c.borrow().text {
                texts.push(t.clone());
            }
        }
        texts
    }

    pub(crate) fn are_writable(&self, ops: &[PathOp], page_height: f64) -> bool {
        let point = |x: f64, y: f64| {
            let x = f(x + self.x);
            let y = f(y + self.y);
            is_writable(x) && is_writable(y) && is_writable(f(page_height - y))
        };
        ops.iter().all(|op| point(op.x, op.y) && (op.cmd != 'C' || (point(op.x1, op.y1) && point(op.x2, op.y2))))
    }
}
