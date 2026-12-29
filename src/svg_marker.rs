//! The markers of an SVG, drawn at the vertices of the paths that name them.

use crate::strings::trim_space;
use crate::svg_image::{
    R, Reader, State, SvgContext, attribute, fit, hypot, multiply, new_state, parse_svg_angle, parse_svg_numbers,
    radians, steady, translate, viewport_length,
};
use crate::svg_path_data::PathOp;
use crate::svg_pattern::short;
use crate::trig;
use crate::xml_parser::NodeId;
use std::rc::Rc;

/// What the attributes of a marker element say, read once however many vertices
/// have it, and the state of the element it is in
pub(crate) struct Marker {
    auto: bool,
    reversed: bool,
    angle: f64,
    user_space: bool,
    width: String,
    height: String,
    view_box: Option<Vec<f64>>,
    aspect: String,
    ref_x: String,
    ref_y: String,
    /// Of the marker element, when one of these is in its units
    font_size: f64,
    around: Rc<State>,
}

/// A vertex of a path: x, y and the angle of the path there, in degrees
pub(crate) type Vertex = (f64, f64, f64);

/// The direction from x, y to the first of the points that is not there, as a
/// curve leaves its start
fn direction(x: f64, y: f64, points: [(f64, f64); 3]) -> (f64, f64) {
    points.into_iter().find(|p| p.0 != x || p.1 != y).map_or((0.0, 0.0), |p| (p.0 - x, p.1 - y))
}

/// The vertices of the path, where its markers are drawn, in its user space,
/// the angle of one in the middle halfway between the directions in and out
pub(crate) fn vertices(operations: &[PathOp]) -> Vec<Vertex> {
    let mut found: Vec<[f64; 6]> = Vec::new(); // x, y, in x, in y, out x, out y
    let (mut x, mut y) = (0.0, 0.0);
    let mut start = 0; // The vertex where the subpath starts
    for op in operations {
        let (into, out);
        if op.cmd == 'M' {
            if !op.inner {
                start = found.len();
                found.push([op.x, op.y, 0.0, 0.0, 0.0, 0.0]);
            } else if !found.is_empty() {
                // The moveto after Z: the next subpath starts at the vertex the Z
                // ends at, which goes on as the command after it does
                start = found.len() - 1;
                (found[start][4], found[start][5]) = (0.0, 0.0);
            }
            (x, y) = (op.x, op.y);
            continue;
        } else if op.cmd == 'C' {
            out = direction(x, y, [(op.x1, op.y1), (op.x2, op.y2), (op.x, op.y)]);
            let back = direction(op.x, op.y, [(op.x2, op.y2), (op.x1, op.y1), (x, y)]);
            into = (-back.0, -back.1);
        } else {
            // A line, or Z, the line back to the start of the subpath
            out = (op.x - x, op.y - y);
            into = out;
        }
        let Some(last) = found.last_mut() else { continue };
        if last[4] == 0.0 && last[5] == 0.0 {
            (last[4], last[5]) = out;
        }
        (x, y) = (op.x, op.y);
        if op.inner {
            // A point inside an elliptical arc, which is one segment of the path
            // data, as SVG 1.1 section 11.6.2 has the vertices
            continue;
        }
        let mut next = [op.x, op.y, into.0, into.1, 0.0, 0.0];
        if op.cmd == 'Z' {
            // The vertex that closes the subpath goes on as its start does, and
            // its start comes from its end
            (next[4], next[5]) = (found[start][4], found[start][5]);
            (found[start][2], found[start][3]) = into;
        }
        found.push(next);
    }
    found.iter().map(|v| (v[0], v[1], angle_of(v))).collect()
}

/// The angle at a vertex, in degrees
fn angle_of(v: &[f64; 6]) -> f64 {
    let into = hypot(v[2], v[3]);
    let out = hypot(v[4], v[5]);
    let (mut dx, mut dy) = (0.0, 0.0);
    if into > 0.0 {
        dx += v[2] / into;
        dy += v[3] / into;
    }
    if out > 0.0 {
        dx += v[4] / out;
        dy += v[5] / out;
    }
    if dx.abs() < 1e-9 && dy.abs() < 1e-9 && into > 0.0 {
        // A path that turns back: halfway between the two
        (dx, dy) = if out > 0.0 && v[2] * 1e-9 < v[4] { (v[3], -v[2]) } else { (-v[3], v[2]) };
    }
    trig::atan2(dy, dx) * 57.29577951308232
}

/// The refX or the refY, which may be a word, for a part of the marker, or a
/// percentage of the viewport it is in
fn marker_point(value: &str, least: &str, most: &str, size: f64, whole: f64, font_size: f64) -> f64 {
    match value {
        "center" => size / 2.0,
        _ if value == least => 0.0,
        _ if value == most => size,
        _ => viewport_length(Some(value), whole, 0.0, font_size),
    }
}

/// The markerWidth or the markerHeight: 3 unless given
fn marker_size(value: &str, whole: f64, font_size: f64) -> f64 {
    if value.is_empty() {
        return 3.0;
    }
    let size = viewport_length(Some(value), whole, 0.0, font_size);
    if size > 0.0 { size } else { 0.0 }
}

impl Reader {
    /// Draws the markers of a path at its vertices: the start marker at the
    /// first, the end marker at the last and the mid marker at the others
    pub(crate) fn draw_markers(&mut self, context: &Rc<SvgContext>, vertices: &[Vertex]) -> R<()> {
        let before = self.out.paths.len();
        let state = context.state.clone();
        let last = vertices.len().wrapping_sub(1);
        for (i, vertex) in vertices.iter().enumerate() {
            if i == 0 {
                self.draw_marker(&state.marker_start, context, vertex, true)?;
            }
            if i > 0 && i < last {
                self.draw_marker(&state.marker_mid, context, vertex, false)?;
            }
            if i == last {
                self.draw_marker(&state.marker_end, context, vertex, false)?;
            }
        }
        for path in &mut self.out.paths[before..] {
            path.outside = true;
        }
        Ok(())
    }

    /// Draws the marker at the vertex: its refX, refY there, turned as its orient
    /// says, and its viewBox fitted to its markerWidth and markerHeight, which
    /// are in units of the stroke width unless its markerUnits are
    /// userSpaceOnUse. A size of nothing draws nothing. What is drawn is clipped
    /// to that viewport, as hidden is the overflow of a marker unless given, and
    /// the viewport is where the viewBox fitted to it leaves it.
    fn draw_marker(&mut self, id: &str, context: &Rc<SvgContext>, vertex: &Vertex, start: bool) -> R<()> {
        if id.is_empty() {
            return Ok(());
        }
        let Some(&node) = self.ids.get(id) else { return Ok(()) };
        if self.doc.nodes[node].local_name() != "marker" || self.reusing.contains(&node) {
            return Ok(());
        }
        let copied = self.rules.set_copied(None);
        let drawn = self.draw_marker_of(node, context, vertex, start);
        self.rules.set_copied(copied);
        drawn
    }

    fn draw_marker_of(&mut self, node: NodeId, context: &Rc<SvgContext>, vertex: &Vertex, start: bool) -> R<()> {
        let state = context.state.clone();
        let read = self.marker_of(node)?;
        let mut angle = read.angle;
        if read.auto {
            angle = vertex.2;
            if start && read.reversed {
                angle = vertex.2 + 180.0;
            }
        }
        let units = if read.user_space { 1.0 } else { state.stroke_width };
        let width = marker_size(&read.width, state.viewport[0], read.font_size);
        let height = marker_size(&read.height, state.viewport[1], read.font_size);
        if width == 0.0 || height == 0.0 {
            return Ok(());
        }
        let (mut sx, mut sy) = (1.0, 1.0);
        let mut viewport = [0.0, 0.0, width, height];
        if let Some(bx) = &read.view_box {
            if bx[2] <= 0.0 || bx[3] <= 0.0 {
                return Ok(()); // A viewBox of no size draws nothing
            }
            let (tx, ty);
            (sx, sy, tx, ty) = fit(bx, width, height, &read.aspect);
            viewport = [bx[0] - tx / sx, bx[1] - ty / sy, width / sx, height / sy];
        }
        let (cos, sin) = (steady(trig::cos(radians(angle))), steady(trig::sin(radians(angle))));
        let mut m = multiply(&state.matrix, &[cos, sin, -sin, cos, vertex.0, vertex.1]);
        m = multiply(&m, &[units * sx, 0.0, 0.0, units * sy, 0.0, 0.0]);
        let ref_x = marker_point(&read.ref_x, "left", "right", viewport[2], state.viewport[0], read.font_size);
        let ref_y = marker_point(&read.ref_y, "top", "bottom", viewport[3], state.viewport[1], read.font_size);
        m = multiply(&m, &translate(-ref_x, -ref_y));
        // The marker inherits from the elements it is in, not from the path
        let base = State {
            paints: state.paints.clone(),
            gradients: state.gradients.clone(),
            patterns: state.patterns.clone(),
            clips: state.clips.clone(),
            choices: state.choices.clone(),
            viewport: state.viewport,
            hidden: false,
            opacity: 1.0,
            matrix: m,
            context: Some(context.clone()),
            ..(*read.around).clone()
        };
        self.stack.push(Rc::new(base));
        self.reusing.insert(node);
        self.marker = Some(viewport);
        let drawn = self.draw(node, true);
        self.reusing.remove(&node);
        self.stack.pop();
        drawn
    }

    /// Reads the marker element
    fn marker_of(&mut self, node: NodeId) -> R<Rc<Marker>> {
        if let Some(marker) = self.markers.get(&node) {
            return Ok(marker.clone());
        }
        let doc = self.doc.clone();
        let attributes = &doc.nodes[node].attributes;
        let get = |name: &str| trim_space(short(attribute(attributes, name).unwrap_or(""))).to_string();
        let orient = get("orient");
        let reversed = orient == "auto-start-reverse";
        let auto = orient == "auto" || reversed;
        let [width, height, ref_x, ref_y] = ["markerWidth", "markerHeight", "refX", "refY"].map(get);
        let font_size = self.font_size_of(node, &[&width, &height, &ref_x, &ref_y])?;
        let elements = self.rules.with_ancestors(node);
        let around = match elements.len().checked_sub(2) {
            Some(parent) => self.inherited(elements[parent])?,
            None => Rc::new(new_state()),
        };
        let numbers = parse_svg_numbers(attribute(attributes, "viewBox").unwrap_or(""));
        let marker = Rc::new(Marker {
            auto,
            reversed,
            angle: if auto { 0.0 } else { parse_svg_angle(&orient).unwrap_or(0.0) },
            user_space: get("markerUnits") == "userSpaceOnUse",
            width,
            height,
            view_box: numbers.filter(|numbers| numbers.len() == 4),
            aspect: get("preserveAspectRatio"),
            ref_x,
            ref_y,
            font_size,
            around,
        });
        self.markers.insert(node, marker.clone());
        Ok(marker)
    }
}
