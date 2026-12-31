//! The gradients of an SVG file, drawn as the shadings of a PDF: a
//! linearGradient as an axial shading (ShadingType 2) and a radialGradient as
//! a radial one (ShadingType 3), of their stops joined by a stitching function
//! (FunctionType 3) of exponential ones (FunctionType 2), as the SVG 1.1
//! specification, chapter 13, and the PDF specification, ISO 32000-1, 8.7.4.5
//! and 7.10, describe them. The fill of a shape is the shading painted with sh
//! inside the shape as a clip; a stroke, and the fill of a text, are drawn with
//! the shading as a pattern. Stops of different opacities fade the fill:
//! the shading of their opacities, in gray, is a soft mask of luminosity. An
//! image spends at most MAX_IMAGE_PIECES pieces of shadings.
//!
//! The numbers are those of Go's svggradient.go, each operation in its order:
//! Rust neither fuses a multiplication with an addition nor reorders them, so
//! the shadings are the same, byte for byte. min and max are Go's math.Min
//! and math.Max, which a NaN makes NaN.

use crate::fastfloat::append_precise;
use crate::font::f;
use crate::strings::trim_space;
use crate::svg_image::{
    IDENTITY, Matrix, NONE, R, Reader, State, SvgContext, attribute, determinant, hypot, is_gradient, is_in_font_units,
    multiply, parse_svg_color, parse_svg_length, svg_href, svg_length,
};
use crate::svg_path_data::{PathOp, parse_go_float};
use crate::svg_pattern::{Transforms, short, transform_of};
use crate::svg_recolor::{channel, channel_of};
use crate::xml_parser::{NodeId, XmlDoc};
use std::collections::HashMap;
use std::rc::Rc;

/// The spreadMethod of a gradient: what is drawn past its ends
pub(crate) const SPREAD_PAD: u8 = 0;
pub(crate) const SPREAD_REFLECT: u8 = 1;
const SPREAD_REPEAT: u8 = 2;

/// The most stops of a gradient that are read, and the most pieces of the
/// function of a shading and copies of the stops: a gradient that repeats
/// more is drawn padded
const MAX_STOPS: usize = 256;
const MAX_SHADING_PIECES: f64 = 4096.0;
const MAX_GRADIENT_COPIES: f64 = 512.0;

/// The most pieces of the shadings of an SVG image, those of its fades
/// counted too, and the most it has drawn before its gradients that reflect
/// or repeat are drawn padded: a small file of many shapes, each filled with
/// a gradient of many copies, would make a PDF of hundreds of megabytes. A
/// fill past the most is drawn in the mean color of its stops, as when it has
/// no shading.
const MAX_IMAGE_PIECES: f64 = 65536.0;
const MAX_IMAGE_COPYING: f64 = 32768.0;

/// A stop of a gradient: where it is, from 0 to 1, its color and its opacity,
/// its stop-opacity times the alpha of its stop-color
#[derive(Clone, Copy)]
pub(crate) struct Stop {
    pub(crate) offset: f64,
    pub(crate) color: i64,
    pub(crate) opacity: f64,
}

/// A gradient as its element and the gradients its href names give it: its
/// geometry, in the attributes it names, its units, transform, spread and
/// stops
#[derive(Clone)]
pub struct Gradient {
    radial: bool,
    /// gradientUnits="userSpaceOnUse"
    user_space: bool,
    /// Of its element, for a geometry in the units of it
    font_size: f64,
    /// x1, y1, x2, y2, or cx, cy, r, fx, fy, fr, as given
    geometry: HashMap<&'static str, String>,
    transform: Matrix,
    /// Its transform-origin, or ""
    origin: String,
    spread: u8,
    stops: Rc<[Stop]>,
}

/// A gradient without its copies: the coordinates of its start and its end, or
/// of its first circle and its last, its spread and its stops
#[derive(Clone)]
pub(crate) struct Ramp {
    pub(crate) radial: bool,
    pub(crate) spread: u8,
    pub(crate) coords: Vec<f64>,
    pub(crate) stops: Rc<[Stop]>,
    /// The coordinates and the values of the shading, with its copies
    pub(crate) span_coords: Vec<f64>,
    pub(crate) span: [f64; 2],
}

/// What a shape is filled with by a gradient: the shading, as the entries of
/// its dictionary, and the matrix from the space of its coordinates to that
/// of the svg element; or, for a gradient that draws one color, solid, that
/// color. alpha is the opacity the fill is drawn with, the stops' one
/// opacity, or their mean when they differ and the fill is one color. When
/// the opacities of the stops of a shading differ, mask is the shading of
/// them, in gray, that fades the fill as a soft mask, and alpha 1.
#[derive(Clone)]
pub struct GradientFill {
    pub shading: Rc<str>,
    pub mask: Option<Rc<str>>,
    pub matrix: Matrix,
    pub solid: bool,
    pub color: i64,
    pub alpha: f64,
    /// Of a shading: the gradient from its start to its end
    pub(crate) ramp: Option<Ramp>,
}

/// math.Min of Go: NaN if either is, and -0 the lesser of the zeros
pub(crate) fn min(x: f64, y: f64) -> f64 {
    if x.is_infinite() && x < 0.0 || y.is_infinite() && y < 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 && x == y {
        return if x.is_sign_negative() { x } else { y };
    }
    if x < y { x } else { y }
}

/// math.Max of Go: NaN if either is, and +0 the greater of the zeros
pub(crate) fn max(x: f64, y: f64) -> f64 {
    if x.is_infinite() && x > 0.0 || y.is_infinite() && y > 0.0 {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 && x == y {
        return if x.is_sign_negative() { y } else { x };
    }
    if x > y { x } else { y }
}

/// A gradient or a pattern element in a chain of those that take what they do
/// not have from the next by href: where its own values are among its
/// attributes, and the next element
pub(crate) struct Link {
    values: HashMap<&'static str, usize>,
    pub(crate) next: Option<NodeId>,
}

/// The elements of the chains, each read once however many chains it is in
pub(crate) type Links = HashMap<NodeId, Rc<Link>>;

/// The attributes that such an element has or takes
const LINK_VALUES: [&str; 22] = [
    "x1", "y1", "x2", "y2", "cx", "cy", "r", "fx", "fy", "fr", "gradientUnits", "gradientTransform", "spreadMethod",
    "x", "y", "width", "height", "patternUnits", "patternContentUnits", "preserveAspectRatio", "patternTransform",
    "viewBox",
];

impl Link {
    /// The link of the element
    pub(crate) fn of(links: &mut Links, doc: &XmlDoc, ids: &HashMap<String, NodeId>, node: NodeId) -> Rc<Link> {
        let link = links.entry(node).or_insert_with(|| {
            let attributes = &doc.nodes[node].attributes;
            let index = |(i, (name, _)): (usize, &(String, String))| {
                LINK_VALUES.iter().find(|value| *value == name).map(|value| (*value, i))
            };
            let values = attributes.iter().enumerate().filter_map(index).collect();
            Rc::new(Link { values, next: ids.get(&svg_href(attributes)).copied() })
        });
        link.clone()
    }

    /// The value of its own, of the element that it is of
    pub(crate) fn value<'a>(&self, doc: &'a XmlDoc, node: NodeId, name: &str) -> Option<&'a str> {
        self.values.get(name).map(|&i| doc.nodes[node].attributes[i].1.as_str())
    }
}

impl Reader {
    /// The gradients of the file, by their ids: each with the attributes and the
    /// stops it inherits by href from the gradients it names, up to ten of them,
    /// which may go round in a circle. A gradient without stops is none, and is
    /// left out, as the mean colors of the gradients leave it out.
    pub(crate) fn read_gradients(&mut self) -> R<HashMap<String, Rc<Gradient>>> {
        let doc = self.doc.clone();
        let mut gradients = HashMap::new();
        let mut stops_of: HashMap<NodeId, Rc<[Stop]>> = HashMap::new();
        let (mut links, mut transforms) = (Links::new(), Transforms::new());
        for (id, node) in self.ids_in_order() {
            let n = &doc.nodes[node];
            if !is_gradient(n) {
                continue;
            }
            let radial = n.local_name() == "radialGradient";
            let names: &[&'static str] =
                if radial { &["cx", "cy", "r", "fx", "fy", "fr"] } else { &["x1", "y1", "x2", "y2"] };
            let mut geometry: HashMap<&'static str, String> = HashMap::new();
            let (mut units, mut spread, mut transform) = (None, None, None);
            let mut stops: Option<Rc<[Stop]>> = None;
            let mut next = Some(node);
            for _ in 0..10 {
                let Some(chain) = next.filter(|&chain| is_gradient(&doc.nodes[chain])) else { break };
                let link = Link::of(&mut links, &doc, &self.ids, chain);
                // Those of the other kind of gradient are none of this one's
                if doc.nodes[chain].local_name() == n.local_name() {
                    for &name in names {
                        if !geometry.contains_key(name)
                            && let Some(value) = link.value(&doc, chain, name)
                        {
                            geometry.insert(name, short(value).to_string());
                        }
                    }
                }
                units = units.or(link.value(&doc, chain, "gradientUnits").map(short));
                if transform.is_none()
                    && let Some(value) = link.value(&doc, chain, "gradientTransform")
                {
                    transform = transform_of(&mut transforms, chain, value);
                }
                spread = spread.or(link.value(&doc, chain, "spreadMethod").map(short));
                if stops.is_none() {
                    let own = match stops_of.get(&chain) {
                        Some(own) => own.clone(),
                        None => {
                            let own: Rc<[Stop]> = self.read_stops(chain)?.into();
                            stops_of.insert(chain, own.clone());
                            own
                        }
                    };
                    stops = (!own.is_empty()).then_some(own);
                }
                next = link.next;
            }
            let Some(mut stops) = stops else { continue };
            let transform = transform.unwrap_or(IDENTITY);
            let mut origin = String::new();
            if transform != IDENTITY {
                let properties = self.properties(node, &["transform-origin"])?;
                origin = short(properties.get("transform-origin").map_or("", |value| value)).to_string();
            }
            let state = self.inherited(node)?;
            let font_size = state.font_size;
            if state.linear {
                stops = linear_stops(&stops).into();
            } else {
                // Its own, as it is recolored alone
                stops = stops[..].into();
            }
            let spread = match trim_space(spread.unwrap_or("")) {
                "reflect" => SPREAD_REFLECT,
                "repeat" => SPREAD_REPEAT,
                _ => SPREAD_PAD,
            };
            let user_space = trim_space(units.unwrap_or("")) == "userSpaceOnUse";
            let gradient = Gradient { radial, user_space, font_size, geometry, transform, origin, spread, stops };
            gradients.insert(id, Rc::new(gradient));
        }
        Ok(gradients)
    }

    /// The stops of a gradient element itself, at most MAX_STOPS: an offset is a
    /// number or a percentage, kept from 0 to 1 and never before the offset of
    /// the stop before it; a stop-color is black and a stop-opacity 1 unless
    /// given, as attributes, in rules for it or in its style
    fn read_stops(&mut self, gradient: NodeId) -> R<Vec<Stop>> {
        let doc = self.doc.clone();
        let mut stops = Vec::new();
        let mut previous = 0.0;
        for &child in &doc.nodes[gradient].children {
            let node = &doc.nodes[child];
            if node.local_name() != "stop" || stops.len() == MAX_STOPS {
                continue;
            }
            let value = |name: &str| attribute(&node.attributes, name).unwrap_or("").to_string();
            let (mut stop_color, mut stop_opacity) = (value("stop-color"), value("stop-opacity"));
            for declaration in self.stop_declarations(child)? {
                match declaration.name.as_str() {
                    "stop-color" => stop_color = declaration.value.clone(),
                    "stop-opacity" => stop_opacity = declaration.value.clone(),
                    _ => {}
                }
            }
            let offset = max(previous, min(1.0, max(0.0, fraction(&value("offset"), 0.0))));
            let mut stop = Stop { offset, color: 0, opacity: 1.0 };
            previous = offset;
            if trim_space(&stop_color) == "inherit" {
                // From the gradient, which has it for nothing else
                stop_color = self.properties(gradient, &["stop-color"])?.remove("stop-color").unwrap_or_default();
            }
            if !stop_color.is_empty() {
                let color = self.color_of(child, &stop_color)?;
                match parse_svg_color(trim_space(&color)) {
                    Some((NONE, _)) => stop.opacity = 0.0,
                    Some(color) => (stop.color, stop.opacity) = color,
                    None => {}
                }
            }
            stop_opacity = self.value_of(child, &stop_opacity)?;
            if !stop_opacity.is_empty() {
                stop.opacity *= min(1.0, max(0.0, fraction(&stop_opacity, 1.0)));
            }
            stops.push(stop);
        }
        Ok(stops)
    }
}

/// How many pieces each part of a gradient in linear RGB is drawn in, as a PDF
/// mixes its colors in sRGB
const LINEAR_STEPS: usize = 16;

/// The stops with those between them that mix their colors in linear RGB
fn linear_stops(stops: &[Stop]) -> Vec<Stop> {
    let steps = LINEAR_STEPS.min((MAX_STOPS / stops.len()).max(1));
    let mut all = Vec::with_capacity(stops.len() * steps);
    for (i, &stop) in stops.iter().enumerate() {
        if i > 0 && stop.offset > stops[i - 1].offset && stop.color != stops[i - 1].color {
            let from = stops[i - 1];
            for k in 1..steps {
                let part = k as f64 / steps as f64;
                let mut color = 0;
                for shift in [16, 8, 0] {
                    let (a, b) = (channel(from.color >> shift & 0xff, true), channel(stop.color >> shift & 0xff, true));
                    color = color << 8 | i64::from(channel_of(a + part * (b - a), true));
                }
                all.push(Stop {
                    offset: from.offset + part * (stop.offset - from.offset),
                    color,
                    opacity: from.opacity + part * (stop.opacity - from.opacity),
                });
            }
        }
        all.push(stop);
    }
    all
}

/// A number or a percentage, 50% as 0.5; empty or not a number is the given one
pub(crate) fn fraction(value: &str, given: f64) -> f64 {
    let value = trim_space(value);
    let (value, percent) = match value.strip_suffix('%') {
        Some(v) => (v, true),
        None => (value, false),
    };
    if value.is_empty() {
        return given;
    }
    match parse_go_float(value, false) {
        Some(v) if v.is_finite() => {
            if percent {
                v / 100.0
            } else {
                v
            }
        }
        _ => given,
    }
}

impl Gradient {
    /// Whether none of its stops is see-through
    pub(crate) fn is_opaque(&self) -> bool {
        self.stops.iter().all(|stop| stop.opacity >= 1.0)
    }

    pub(crate) fn stops(&self) -> &Rc<[Stop]> {
        &self.stops
    }

    /// The gradient of other stops
    pub(crate) fn with_stops(&self, stops: Rc<[Stop]>) -> Gradient {
        Gradient { stops, ..self.clone() }
    }

    /// How the shape of the operations, in the user space of the state, is
    /// filled with the gradient, or None when it is not drawn with it, as for a
    /// transform that flattens it. spent is the number of pieces of the
    /// shadings of the image so far, which the fill adds its own to.
    ///
    /// The context is what the gradient is of when it is not the shape itself,
    /// whose bounding box and user space it is then in, or None. reach is how
    /// far from the shape is drawn, in its user space, for a stroke: a
    /// reflected or repeated gradient goes as far.
    pub(crate) fn fill(
        &self,
        state: &State,
        context: Option<&SvgContext>,
        operations: &[PathOp],
        reach: f64,
        spent: &mut i64,
    ) -> Option<GradientFill> {
        self.fill_spread(self.spread, state, context, operations, reach, spent)
    }

    fn fill_spread(
        &self,
        spread: u8,
        state: &State,
        context: Option<&SvgContext>,
        operations: &[PathOp],
        reach: f64,
        spent: &mut i64,
    ) -> Option<GradientFill> {
        let first = self.stops.first()?;
        let last = *self.stops.last()?;
        let mut fill = GradientFill {
            shading: Rc::from(""),
            mask: None,
            matrix: IDENTITY,
            solid: false,
            color: 0,
            alpha: 0.0,
            ramp: None,
        };
        fill.alpha = first.opacity;
        let mut sum = 0.0;
        let mut same = true;
        for stop in self.stops.iter() {
            sum += stop.opacity;
            if (stop.opacity - first.opacity).abs() > 1.0 / 512.0 {
                same = false;
            }
        }
        if !same {
            fill.alpha = sum / self.stops.len() as f64;
        }
        // A gradient of one color and one opacity, of one stop or of stops of
        // the same color and opacity, is that color
        if same && self.stops.iter().all(|s| s.color == last.color) {
            (fill.solid, fill.color) = (true, last.color);
            return Some(fill);
        }
        // The space of the gradient's coordinates: the bounding box of the
        // shape, or the user space, and the gradientTransform in it
        let mut m = state.matrix;
        let [mut w, mut h] = state.viewport;
        let of_context = context.map(|context| (context, context.bx.borrow()));
        let mut around = operations;
        if let Some((context, bx)) = &of_context
            && let Some(bx) = bx.as_deref()
        {
            (m, around) = (context.state.matrix, bx);
            [w, h] = context.state.viewport;
        }
        if !self.user_space {
            let bx = bounds(around).filter(|(x0, y0, x1, y1)| !(x1 - x0 <= 0.0 || y1 - y0 <= 0.0));
            let Some((x0, y0, x1, y1)) = bx else {
                (fill.solid, fill.color, fill.alpha) = (true, last.color, 0.0); // Nothing is drawn with it
                return Some(fill);
            };
            m = multiply(&m, &[x1 - x0, 0.0, 0.0, y1 - y0, x0, y0]);
            (w, h) = (1.0, 1.0);
        }
        m = multiply(&m, &transformed(&self.transform, &self.origin, [w, h], || state.clone()));
        if determinant(&m) == 0.0 {
            return None;
        }
        let value = |name: &str, given: &str, whole: f64| -> f64 {
            let text = trim_space(self.geometry.get(name).map_or(given, |v| v.as_str()));
            if !self.user_space {
                return fraction(text, fraction(given, 0.0));
            }
            if text.ends_with('%') {
                return fraction(text, 0.0) * whole;
            }
            if is_in_font_units(text)
                && let Some(length) = svg_length(text, whole, self.font_size)
            {
                return length;
            }
            match parse_svg_length(text) {
                Some(length) => length,
                None => fraction(given, 0.0) * whole,
            }
        };
        let diagonal = (w * w + h * h).sqrt() / std::f64::consts::SQRT_2;
        // The shape's points in the space of the gradient, for how far a
        // reflected or repeated gradient has to go
        let inverse = inverse(&m);
        let points = (spread != SPREAD_PAD).then(|| corners(operations, reach, &multiply(&inverse, &state.matrix)));
        let (mut t0, mut t1) = (0.0, 1.0);
        // Without its copies
        let mut own;
        let mut coords: Vec<f64> = if self.radial {
            let cx = value("cx", "50%", w);
            let cy = value("cy", "50%", h);
            let mut r = value("r", "50%", diagonal);
            let (mut fx, mut fy) = (cx, cy);
            if self.geometry.contains_key("fx") {
                fx = value("fx", "50%", w);
            }
            if self.geometry.contains_key("fy") {
                fy = value("fy", "50%", h);
            }
            let mut fr = value("fr", "0%", diagonal);
            if r <= 0.0 {
                (fill.solid, fill.color, fill.alpha) = (true, last.color, last.opacity);
                return Some(fill);
            }
            fr = max(0.0, fr);
            if fr == r && fx == cx && fy == cy {
                r *= 1.0001; // An edge between the first color and the last
            }
            // A repeat to the farthest point, when the focal circle is inside
            // the last one, so that the circles grow faster than they move
            let (moved, grows) = (hypot(cx - fx, cy - fy), r - fr);
            if let Some(points) = &points
                && grows > moved
            {
                let mut far = 0.0;
                for p in points {
                    far = max(far, hypot(p[0] - fx, p[1] - fy));
                }
                t1 = max(1.0, ((far + fr) / (grows - moved)).ceil());
            }
            own = vec![fx, fy, fr, cx, cy, r];
            let circle = |t: f64| [fx + t * (cx - fx), fy + t * (cy - fy), fr + t * (r - fr)];
            [circle(t0), circle(t1)].concat()
        } else {
            let x1 = value("x1", "0%", w);
            let y1 = value("y1", "0%", h);
            let x2 = value("x2", "100%", w);
            let y2 = value("y2", "0%", h);
            let (dx, dy) = (x2 - x1, y2 - y1);
            let length = dx * dx + dy * dy;
            if length == 0.0 {
                (fill.solid, fill.color, fill.alpha) = (true, last.color, last.opacity);
                return Some(fill);
            }
            if points.is_none()
                && let [first, second, ..] = &self.stops[..]
            {
                // A stop with another at the same end is what is before it, or
                // past it
                if first.offset == 0.0 && second.offset == 0.0 {
                    t0 = -1.0;
                }
                if last.offset == 1.0 && self.stops[self.stops.len() - 2].offset == 1.0 {
                    t1 = 2.0;
                }
            }
            if let Some(points) = &points {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in points {
                    let t = ((p[0] - x1) * dx + (p[1] - y1) * dy) / length;
                    (lo, hi) = (min(lo, t), max(hi, t));
                }
                (t0, t1) = (min(0.0, lo.floor()), max(1.0, hi.ceil()));
            }
            own = vec![x1, y1, x2, y2];
            vec![x1 + t0 * dx, y1 + t0 * dy, x1 + t1 * dx, y1 + t1 * dy]
        };
        // A matrix that moves far, as that of a drawing program does, moves less
        // from the point that it takes to the corner of the image
        if max(m[4].abs(), m[5].abs()) > 1000.0 && max(inverse[4].abs(), inverse[5].abs()) < 1e9 {
            let (x, y) = (inverse[4], inverse[5]);
            (m[4], m[5]) = (0.0, 0.0);
            for points in [&mut coords, &mut own] {
                let second = if points.len() == 4 { 2 } else { 3 };
                for i in [0, second] {
                    points[i] -= x;
                    points[i + 1] -= y;
                }
            }
        }
        // Coordinates a PDF cannot hold are smaller ones, and the matrix larger
        let largest = coords.iter().fold(0.0, |largest, value| max(largest, value.abs()));
        if largest > 32000.0 {
            let factor = largest / 1000.0;
            for value in coords.iter_mut().chain(&mut own) {
                *value /= factor;
            }
            m = multiply(&m, &[factor, 0.0, 0.0, factor, 0.0, 0.0]);
        }
        let mut pieces = (t1 - t0) * (self.stops.len() + 1) as f64;
        if t1 - t0 > MAX_GRADIENT_COPIES || pieces.is_nan() || pieces > MAX_SHADING_PIECES {
            // Too many reflections or repeats to draw, or a count that is not
            // a number: padded instead
            return self.fill_spread(SPREAD_PAD, state, context, operations, 0.0, spent);
        }
        if !same {
            pieces *= 2.0; // The mask, as many pieces again
        }
        if spread != SPREAD_PAD && *spent as f64 + pieces > MAX_IMAGE_COPYING {
            return self.fill_spread(SPREAD_PAD, state, context, operations, 0.0, spent);
        }
        if *spent as f64 + pieces > MAX_IMAGE_PIECES {
            return None;
        }
        *spent += pieces as i64;
        fill.shading = shading_dictionary(&self.stops, spread, &coords, t0, t1, false).into();
        if !same {
            fill.mask = Some(shading_dictionary(&self.stops, spread, &coords, t0, t1, true).into());
            fill.alpha = 1.0;
        }
        fill.matrix = m;
        // One that is padded for its many copies is a gradient of its own, whose
        // stops are recolored for it alone
        let stops = if spread == self.spread { self.stops.clone() } else { self.stops[..].into() };
        fill.ramp = Some(Ramp { radial: self.radial, spread, coords: own, stops, span_coords: coords, span: [t0, t1] });
        Some(fill)
    }
}

/// The transform in the viewport, around its transform-origin when it has one,
/// for whose lengths the state is
pub(crate) fn transformed(
    transform: &Matrix,
    origin: &str,
    viewport: [f64; 2],
    state: impl FnOnce() -> State,
) -> Matrix {
    if origin.is_empty() {
        return *transform;
    }
    let mut moved = state();
    (moved.viewport, moved.transform, moved.origin) = (viewport, *transform, origin.into());
    moved.transformed()
}

/// The entries of the shading of the stops of a gradient, of the coordinates and the
/// values t0 to t1 of its function: the stops from 0 to 1, and, past
/// them, their copies for a gradient that reflects or repeats, each copy
/// a value of t long. Its tokens are separated by spaces.
pub(crate) fn shading_dictionary(of: &[Stop], spread: u8, coords: &[f64], t0: f64, t1: f64, opacity: bool) -> String {
    struct Piece {
        from: f64,
        s0: Stop,
        s1: Stop,
    }
    let (Some(&first), Some(&last)) = (of.first(), of.last()) else { return String::new() };
    // The stops, from 0 to 1, the first color before the first stop and
    // the last one after the last
    let mut stops = Vec::with_capacity(of.len() + 2);
    if first.offset > 0.0 {
        stops.push(Stop { offset: 0.0, ..first });
    }
    stops.extend_from_slice(of);
    if last.offset < 1.0 {
        stops.push(Stop { offset: 1.0, ..last });
    }
    let mut pieces: Vec<Piece> = Vec::new();
    let mut k = t0;
    while k < t1 {
        if spread == SPREAD_PAD && k != 0.0 {
            let stop = if k > 0.0 { last } else { first };
            pieces.push(Piece { from: k, s0: stop, s1: stop });
            k += 1.0;
            continue;
        }
        let reflected = spread == SPREAD_REFLECT && (k.abs() as i64) % 2 == 1;
        for pair in stops.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if b.offset <= a.offset {
                continue; // A hard edge: the next piece starts in the next color
            }
            if reflected {
                pieces.push(Piece { from: k + 1.0 - b.offset, s0: b, s1: a });
            } else {
                pieces.push(Piece { from: k + a.offset, s0: a, s1: b });
            }
        }
        k += 1.0;
    }
    if spread == SPREAD_REFLECT {
        // The pieces of a reflected copy run backwards: in order of where
        // they start
        let mut i = 0;
        while i < pieces.len() {
            let mut j = i + 1;
            while j < pieces.len() && pieces[j].from < pieces[j - 1].from {
                j += 1;
            }
            pieces[i..j].reverse();
            i = j;
        }
    }
    let mut buf = String::with_capacity(256 + pieces.len() * 96);
    let number = |buf: &mut String, v: f64| {
        append_precise(buf, f(v));
        buf.push(' ');
    };
    // The stop's color, or, for the shading of the opacities, its
    // opacity, in gray
    let value = |buf: &mut String, stop: &Stop| {
        buf.push_str("[ ");
        if opacity {
            number(buf, stop.opacity);
        } else {
            let c = stop.color;
            number(buf, ((c >> 16) & 0xff) as f64 / 255.0);
            number(buf, ((c >> 8) & 0xff) as f64 / 255.0);
            number(buf, (c & 0xff) as f64 / 255.0);
        }
        buf.push_str("] ");
    };
    buf.push_str(if coords.len() == 4 { "/ShadingType 2" } else { "/ShadingType 3" });
    buf.push_str(if opacity { " /ColorSpace /DeviceGray /Coords [ " } else { " /ColorSpace /DeviceRGB /Coords [ " });
    for &v in coords {
        number(&mut buf, v);
    }
    buf.push_str("] /Domain [ ");
    number(&mut buf, t0);
    number(&mut buf, t1);
    buf.push_str("] /Function << /FunctionType 3 /Domain [ ");
    number(&mut buf, t0);
    number(&mut buf, t1);
    buf.push_str("] /Functions [ ");
    for p in &pieces {
        buf.push_str("<< /FunctionType 2 /Domain [ 0 1 ] /C0 ");
        value(&mut buf, &p.s0);
        buf.push_str("/C1 ");
        value(&mut buf, &p.s1);
        buf.push_str("/N 1 >> ");
    }
    buf.push_str("] /Bounds [ ");
    for p in pieces.iter().skip(1) {
        number(&mut buf, p.from);
    }
    buf.push_str("] /Encode [ ");
    for _ in &pieces {
        buf.push_str("0 1 ");
    }
    buf.push_str("] >> /Extend [ true true ]");
    buf
}

/// The bounding box of the shape of the operations, x0, y0, x1 and y1: of its
/// points and of the farthest reach of its curves, not of their control
/// points; None for a shape of no points
pub fn bounds(operations: &[PathOp]) -> Option<(f64, f64, f64, f64)> {
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |x: f64, y: f64| {
        (x0, y0) = (min(x0, x), min(y0, y));
        (x1, y1) = (max(x1, x), max(y1, y));
    };
    let (mut px, mut py) = (0.0, 0.0);
    for op in operations {
        match op.cmd {
            'M' | 'L' => add(op.x, op.y),
            'C' => {
                let (ax, bx) = cubic_reach(px, op.x1, op.x2, op.x);
                let (ay, by) = cubic_reach(py, op.y1, op.y2, op.y);
                add(ax, ay);
                add(bx, by);
            }
            _ => continue,
        }
        (px, py) = (op.x, op.y);
    }
    (x0 <= x1 && y0 <= y1).then_some((x0, y0, x1, y1))
}

/// The least and the greatest value of a cubic Bézier of the four values, at
/// its ends and where its derivative is zero
pub(crate) fn cubic_reach(p0: f64, p1: f64, p2: f64, p3: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (min(p0, p3), max(p0, p3));
    let mut at = |t: f64| {
        let u = 1.0 - t;
        let v = (u * u) * (u * p0) + (3.0 * u) * (u * (t * p1)) + (3.0 * u) * (t * (t * p2)) + (t * t) * (t * p3);
        (lo, hi) = (min(lo, v), max(hi, v));
    };
    // The derivative over 3: a t² + b t + c
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * p0 - 4.0 * p1 + 2.0 * p2;
    let c = p1 - p0;
    if a.abs() < 1e-12 {
        if b != 0.0 {
            let t = -c / b;
            if t > 0.0 && t < 1.0 {
                at(t);
            }
        }
        return (lo, hi);
    }
    let d = b * b - (4.0 * a) * c;
    if d < 0.0 {
        return (lo, hi);
    }
    let s = d.sqrt();
    for t in [(-b + s) / (2.0 * a), (-b - s) / (2.0 * a)] {
        if t > 0.0 && t < 1.0 {
            at(t);
        }
    }
    (lo, hi)
}

/// The points of the operations, their control points too, moved by the
/// matrix: a hull of the shape, reach wider on each side, for how far a
/// gradient goes
fn corners(operations: &[PathOp], reach: f64, m: &Matrix) -> Vec<[f64; 2]> {
    let mut points = Vec::with_capacity(operations.len() * 3);
    let mut point = |x: f64, y: f64| points.push([m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]);
    let mut add = |x: f64, y: f64| {
        if reach == 0.0 {
            point(x, y);
            return;
        }
        point(x - reach, y - reach);
        point(x + reach, y - reach);
        point(x - reach, y + reach);
        point(x + reach, y + reach);
    };
    for op in operations {
        match op.cmd {
            'C' => {
                add(op.x1, op.y1);
                add(op.x2, op.y2);
                add(op.x, op.y);
            }
            'M' | 'L' => add(op.x, op.y),
            _ => {}
        }
    }
    points
}

/// The inverse of a matrix, or the identity for one that flattens
pub(crate) fn inverse(m: &Matrix) -> Matrix {
    let det = determinant(m);
    if det == 0.0 {
        return IDENTITY;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])]
}

/// inverse, or None for one that flattens or whose numbers are too large to be
/// calculated with
pub(crate) fn finite_inverse(m: &Matrix) -> Option<Matrix> {
    let inverse = inverse(m);
    (determinant(m) != 0.0 && inverse.iter().all(|v| v.abs() <= 1e100)).then_some(inverse)
}
