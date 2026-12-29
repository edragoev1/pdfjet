//! The filters of an SVG file, a filter element or the functions of a filter
//! property: read into steps, and the steps into layers of planes, what is
//! drawn and how its alpha is made from that of the element.
//!
//! The numbers are those of Go's svgfilter.go, each operation in its order.

use crate::strings::trim_space;
use crate::svg_blend::{BlendMode, blend_mode};
use crate::svg_image::{
    NONE, R, Reader, State, attribute, lower_each, new_state, parse_svg_numbers, parse_svg_opacity, set_property,
    svg_text_length, svg_url_id,
};
use crate::svg_path_data::parse_go_float;
use crate::svg_pattern::short;
use crate::svg_pixels::PixelStep;
use crate::svg_recolor::{
    ColorMatrix, ColorStep, Steps, channel, channel_of, color_function, hue_rotation, saturation, transfer_tables,
};
use crate::xml_parser::{NodeId, XmlDoc, XmlNode};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// A filter element, or the functions of a filter property: its steps, in
/// their order, the last of which is what is drawn
#[derive(Clone, Default)]
pub struct Filter {
    pub(crate) steps: Vec<Step>,
    /// filterUnits="userSpaceOnUse"
    pub(crate) user_space: bool,
    /// Of the filter element, when its x, y, width or height is in its units
    pub(crate) font_size: f64,
    /// primitiveUnits="objectBoundingBox"
    pub(crate) in_box: bool,
    /// It is drawn as pixels whatever its layers are
    pub(crate) exact: bool,
    /// A feBlend of it has a mode that is not normal
    pub(crate) blends: bool,
    /// Functions, which have no x, y, width and height
    pub(crate) unbounded: bool,
    pub(crate) x: String,
    pub(crate) y: String,
    pub(crate) w: String,
    pub(crate) h: String,
}

/// An input of a step: a step before it, or one of the others
#[derive(Clone, Copy)]
pub(crate) enum Input {
    Step(usize),
    Graphic,
    Alpha,
}

/// A primitive of a filter
#[derive(Clone)]
pub(crate) struct Step {
    pub(crate) name: String,
    pub(crate) inputs: Vec<Input>,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) color: i64,
    pub(crate) alpha: f64,
    /// color-interpolation-filters="linearRGB", as it is unless given
    pub(crate) linear: bool,
    pub(crate) operator: String,
    /// Of feBlend
    pub(crate) blend: BlendMode,
    pub(crate) k: [f64; 4],
    /// Of feColorMatrix and feComponentTransfer, or None for one that is not
    /// drawn
    pub(crate) matrix: Option<ColorMatrix>,
    /// What it does to the colors, or None for nothing
    recolor: Option<Rc<ColorStep>>,
    pub(crate) pixels: Rc<PixelStep>,
    /// The filter it is of, of one of several that has a region
    pub(crate) region: Option<Rc<Filter>>,
}

impl Step {
    fn new(name: &str, input: Input) -> Step {
        Step {
            name: name.to_string(),
            inputs: vec![input],
            x: 0.0,
            y: 0.0,
            color: 0,
            alpha: 1.0,
            linear: false,
            operator: String::new(),
            blend: "",
            k: [0.0; 4],
            matrix: None,
            recolor: None,
            pixels: Rc::default(),
            region: None,
        }
    }
}

/// The most steps of a filter, and the most layers, that are drawn: of a filter
/// with more, the element is drawn as it is
const MAX_STEPS: usize = 64;
const MAX_LAYERS: usize = 16;

/// The channels of sRGB, 0 to 255, in linear RGB, 0 to 65535
pub(crate) static LINEARIZED: LazyLock<[u16; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let mut c = i as f64 / 255.0;
        if c <= 0.04045 {
            c /= 12.92;
        } else {
            c = libm::pow((c + 0.055) / 1.055, 2.4);
        }
        (c * 65535.0 + 0.5).floor() as u16
    })
});

/// The channel of sRGB closest to that of linear RGB
pub(crate) fn from_linear(value: u32) -> u32 {
    let table = &*LINEARIZED;
    let (mut low, mut high) = (0, 255);
    while low < high {
        let middle = (low + high) / 2;
        if u32::from(table[middle]) + u32::from(table[middle + 1]) < 2 * value {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low as u32
}

/// A filter property, and what else its functions depend on: the color, its
/// alpha and the size of the font
pub(crate) type FunctionsKey = (String, i64, [u64; 2]);

impl Reader {
    /// The filter of the element whose state it is, read once, or None for none,
    /// or for one that is not there or is not drawn
    pub(crate) fn filter_of(&mut self, state: &State) -> R<Option<Rc<Filter>>> {
        let after = state.filter.find(')').map_or(&state.filter[..], |end| &state.filter[end + 1..]);
        let id = svg_url_id(&state.filter);
        if !id.is_empty() && trim_space(after).is_empty() {
            return self.filter_named(&id);
        }
        if state.filter.is_empty() {
            return Ok(None);
        }
        let key = (state.filter.to_string(), state.color, [state.color_alpha, state.font_size].map(f64::to_bits));
        if let Some(filter) = self.functions.get(&key) {
            return Ok(filter.clone());
        }
        let filter =
            if lower_each(&state.filter).contains("url(") { self.filter_list(state)? } else { filter_functions(state) };
        let filter = filter.map(Rc::new);
        self.functions.insert(key, filter.clone());
        Ok(filter)
    }

    /// The filter element of the id, read once, or None for one that is not
    /// there or is not drawn
    pub(crate) fn filter_named(&mut self, id: &str) -> R<Option<Rc<Filter>>> {
        if let Some(filter) = self.filters.get(id) {
            return Ok(filter.clone());
        }
        self.filters.insert(id.to_string(), None); // It may name an element that has it
        let node = self.ids.get(id).copied().filter(|&node| self.doc.nodes[node].local_name() == "filter");
        let filter = match node {
            Some(node) => self.read_filter(node)?.map(Rc::new),
            None => None,
        };
        self.filters.insert(id.to_string(), filter.clone());
        Ok(filter)
    }

    /// The filter of a filter property that names filters by their urls among its
    /// functions, or several of them: the steps of all, one after the other, or
    /// None when one of them is none
    fn filter_list(&mut self, state: &State) -> R<Option<Filter>> {
        let mut all = Filter { unbounded: true, exact: true, ..Filter::default() };
        let mut text = &state.filter[..];
        while !trim_space(text).is_empty() {
            let (mut depth, mut end) = (0, 0);
            for byte in text.bytes() {
                end += 1;
                if byte == b'(' {
                    depth += 1;
                } else if byte == b')' {
                    depth -= 1;
                    if depth <= 0 {
                        break;
                    }
                }
            }
            let one = trim_space(&text[..end]);
            text = &text[end..];
            if depth != 0 {
                return Ok(None); // A parenthesis is not closed, or not opened
            }
            let id = svg_url_id(one);
            let filter = if !id.is_empty() {
                let Some(filter) = self.filter_named(&id)? else { continue }; // One that is not there does nothing
                filter
            } else if !lower_each(one).contains("url(") {
                let Some(filter) = self.filter_of(&State { filter: one.into(), ..state.clone() })? else {
                    return Ok(None);
                };
                filter
            } else {
                return Ok(None); // In a function
            };
            let before = all.steps.len();
            if before + filter.steps.len() + 1 > MAX_STEPS {
                return Ok(None);
            }
            let mut shape = Input::Alpha;
            if before > 0 && !filter.unbounded {
                // The alpha of what the one before draws
                shape = Input::Step(before);
                let mut matrix = [0.0; 20];
                matrix[18] = 1.0;
                let mut step = Step::new("feColorMatrix", Input::Step(before - 1));
                step.matrix = Some(matrix);
                step.pixels = Rc::new(PixelStep { matrix: Some(matrix), ..PixelStep::default() });
                all.steps.push(step);
            }
            let first = all.steps.len();
            for step in &filter.steps {
                let mut step = step.clone();
                for input in &mut step.inputs {
                    *input = match *input {
                        Input::Step(input) => Input::Step(first + input),
                        Input::Alpha => shape,
                        Input::Graphic if before > 0 => Input::Step(before - 1),
                        Input::Graphic => Input::Graphic,
                    };
                }
                if !filter.unbounded {
                    step.region = Some(filter.clone());
                }
                all.steps.push(step);
            }
        }
        Ok((!all.steps.is_empty()).then_some(all)) // An empty filter in a list does nothing
    }

    /// A filter element read, or None for one with too many steps. One of none
    /// draws nothing.
    fn read_filter(&mut self, node: NodeId) -> R<Option<Filter>> {
        const SPACE: &str = "color-interpolation-filters";
        const NAMES: [&str; 3] = [SPACE, "flood-color", "flood-opacity"];
        let value = |node: &XmlNode, name: &str| -> String {
            trim_space(short(attribute(&node.attributes, name).unwrap_or(""))).to_string()
        };
        let doc = self.doc.clone();
        let element = &doc.nodes[node];
        let mut filter = Filter {
            user_space: value(element, "filterUnits") == "userSpaceOnUse",
            in_box: value(element, "primitiveUnits") == "objectBoundingBox",
            x: value(element, "x"),
            y: value(element, "y"),
            w: value(element, "width"),
            h: value(element, "height"),
            ..Filter::default()
        };
        filter.font_size = self.font_size_of(node, &[&filter.x, &filter.y, &filter.w, &filter.h])?;
        let given = self.properties(node, &NAMES)?;
        let mut named: HashMap<String, usize> = HashMap::new();
        for &id in &element.children {
            let child = &doc.nodes[id];
            let name = child.local_name();
            if !name.starts_with("fe") {
                continue;
            }
            if filter.steps.len() == MAX_STEPS {
                return Ok(None);
            }
            let mut own = self.properties(id, &NAMES)?;
            for name in ["flood-color", "flood-opacity"] {
                if own.get(name).is_some_and(|value| value == "inherit") {
                    own.insert(name, given.get(name).cloned().unwrap_or_default());
                }
            }
            // The step before, or the element itself
            let last = filter.steps.len().checked_sub(1).map_or(Input::Graphic, Input::Step);
            let input = |node: &XmlNode, name: &str| match value(node, name).as_str() {
                "SourceGraphic" => Input::Graphic,
                "SourceAlpha" => Input::Alpha,
                other => named.get(other).map_or(last, |&step| Input::Step(step)),
            };
            let number = |name: &str, given: f64| {
                parse_go_float(&value(child, name), false).filter(|v| v.abs() <= 1e6).unwrap_or(given)
            };
            let mut step = Step::new(name, input(child, "in"));
            if matches!(name, "feFlood" | "feTurbulence" | "feImage") {
                step.inputs.clear();
            }
            let linear = own.get(SPACE).filter(|v| !v.is_empty() && *v != "inherit").or(given.get(SPACE));
            step.linear = linear.is_none_or(|v| v != "sRGB");
            match name {
                "feFlood" => (step.color, step.alpha) = flood_color(&own),
                "feDropShadow" => {
                    (step.color, step.alpha) = flood_color(&own);
                    (step.x, step.y) = (number("dx", 2.0), number("dy", 2.0));
                    (step.k[0], step.k[1]) = pair_of(&value(child, "stdDeviation"), 2.0);
                }
                "feGaussianBlur" => (step.x, step.y) = pair_of(&value(child, "stdDeviation"), 0.0),
                "feMorphology" => {
                    (step.x, step.y) = pair_of(&value(child, "radius"), 0.0);
                    step.operator = value(child, "operator");
                }
                "feOffset" => (step.x, step.y) = (number("dx", 0.0), number("dy", 0.0)),
                "feBlend" => {
                    step.inputs.push(input(child, "in2"));
                    step.blend = blend_mode(&value(child, "mode")).unwrap_or("");
                    filter.blends |= !step.blend.is_empty();
                }
                "feDisplacementMap" => step.inputs.push(input(child, "in2")),
                "feComposite" => {
                    step.inputs.push(input(child, "in2"));
                    step.operator = value(child, "operator");
                    step.k = ["k1", "k2", "k3", "k4"].map(|name| number(name, 0.0));
                }
                "feMerge" => {
                    let nodes = child.children.iter().map(|&id| &doc.nodes[id]);
                    let nodes = nodes.filter(|n| n.local_name() == "feMergeNode");
                    step.inputs = nodes.map(|n| input(n, "in")).collect();
                }
                "feColorMatrix" => {
                    let values = attribute(&child.attributes, "values").unwrap_or("");
                    step.matrix = color_matrix(&value(child, "type"), values);
                    step.recolor = step.matrix.and_then(|matrix| ColorStep::new(&matrix, None, step.linear));
                }
                "feComponentTransfer" => {
                    let matrix = transfer_matrix(&doc, child);
                    let tables = transfer_tables(&doc, child, &matrix, step.linear);
                    step.recolor = ColorStep::new(&matrix, tables, step.linear);
                    step.matrix = Some(matrix);
                }
                _ => {}
            }
            step.pixels = Rc::new(self.read_pixel_step(id, name, step.matrix)?);
            filter.steps.push(step);
            let result = value(child, "result");
            if !result.is_empty() {
                named.insert(result, filter.steps.len() - 1);
            }
        }
        Ok(Some(filter))
    }
}

/// The flood-color, black unless given, and its opacity
fn flood_color(properties: &HashMap<&str, String>) -> (i64, f64) {
    let mut state = new_state();
    set_property(&mut state, "fill", properties.get("flood-color").map_or("", |color| color));
    let mut alpha = state.fill_alpha;
    if let Some(opacity) = properties.get("flood-opacity").and_then(|v| parse_svg_opacity(v)) {
        alpha *= opacity;
    }
    if state.fill == NONE { (0, 0.0) } else { (state.fill, alpha) }
}

/// The one or two numbers of a stdDeviation or a radius, those given for none,
/// and 0 for one below it
pub(crate) fn pair_of(value: &str, given: f64) -> (f64, f64) {
    let Some(numbers) = parse_svg_numbers(value).filter(|n| n.len() == 1 || n.len() == 2) else {
        return (given, given);
    };
    let (x, y) = (numbers[0], numbers[numbers.len() - 1]);
    if x >= 0.0 && y >= 0.0 && x.is_finite() && y.is_finite() { (x, y) } else { (0.0, 0.0) }
}

/// The matrix of an feColorMatrix, or None for one that makes an alpha of the
/// colors, or that cannot be read
fn color_matrix(kind: &str, values: &str) -> Option<ColorMatrix> {
    if values.len() > 2000 {
        return None;
    }
    let one = |given: f64| {
        if trim_space(values).is_empty() {
            return Some(given);
        }
        parse_svg_numbers(values).filter(|v| v.len() == 1 && v[0].abs() <= 1e6).map(|v| v[0])
    };
    match kind {
        "luminanceToAlpha" => return None,
        "saturate" => return one(1.0).map(|s| saturation(s, 0.213, 0.072)),
        "hueRotate" => return one(0.0).map(hue_rotation),
        _ => {} // One that is none is a matrix
    }
    let matrix: ColorMatrix = parse_svg_numbers(values)?.try_into().ok()?;
    matrix.iter().all(|v| v.abs() <= 1e6).then_some(matrix)
}

/// The matrix that keeps each channel, but the alpha times the one given
fn fading_matrix(alpha: f64) -> ColorMatrix {
    let mut matrix = [0.0; 20];
    (matrix[0], matrix[6], matrix[12], matrix[18]) = (1.0, 1.0, 1.0, alpha);
    matrix
}

/// What an feComponentTransfer does as the matrix of an feColorMatrix, its
/// functions that are not straight lines left out: those of the colors are in
/// transfer_tables, and one of the alpha is not drawn
fn transfer_matrix(doc: &XmlDoc, node: &XmlNode) -> ColorMatrix {
    let mut matrix = fading_matrix(1.0);
    for child in node.children.iter().map(|&id| &doc.nodes[id]) {
        let row = match child.local_name() {
            "feFuncR" => 0,
            "feFuncG" => 1,
            "feFuncB" => 2,
            "feFuncA" => 3,
            _ => continue,
        };
        let get = |name: &str| attribute(&child.attributes, name).unwrap_or("");
        let (mut slope, mut intercept) = (1.0, 0.0);
        match trim_space(get("type")) {
            "linear" => {
                slope = parse_go_float(short(get("slope")), false).unwrap_or(slope);
                intercept = parse_go_float(short(get("intercept")), false).unwrap_or(intercept);
            }
            "table" => {
                if let Some(v) = parse_svg_numbers(short(get("tableValues"))).filter(|v| v.len() == 2) {
                    (slope, intercept) = (v[1] - v[0], v[0]);
                }
            }
            _ => {}
        }
        if slope.abs() <= 1e6 && intercept.abs() <= 1e6 {
            matrix[6 * row] = slope;
            matrix[5 * row + 4] = intercept;
        }
    }
    matrix
}

/// The filter of the functions of a filter property, or None for none, or when
/// one of them cannot be read
pub(crate) fn filter_functions(state: &State) -> Option<Filter> {
    let mut filter = Filter { unbounded: true, ..Filter::default() };
    let lower = lower_each(&state.filter);
    let mut text = lower.as_str();
    while filter.steps.len() < MAX_STEPS {
        let Some(open) = text.find('(') else { break };
        let name = trim_space(&text[..open]);
        let (mut depth, mut end) = (1, open + 1);
        for byte in text[open + 1..].bytes() {
            depth += match byte {
                b'(' => 1,
                b')' => -1,
                _ => 0,
            };
            end += 1;
            if depth == 0 {
                break;
            }
        }
        if depth > 0 {
            break;
        }
        let value = trim_space(short(&text[open + 1..end - 1]));
        text = &text[end..];
        let input = filter.steps.len().checked_sub(1).map_or(Input::Graphic, Input::Step);
        let mut step = Step::new("", input);
        match name {
            "blur" => {
                step.name = "feGaussianBlur".into();
                let length = svg_text_length(value, state);
                if length > 0.0 {
                    (step.x, step.y) = (length, length);
                }
            }
            "drop-shadow" => {
                let (mut lengths, mut paint) = (Vec::new(), Vec::new());
                for part in shadow_parts(value) {
                    let length = svg_text_length(part, state);
                    if length.is_nan() { paint.push(part) } else { lengths.push(length) }
                }
                if lengths.len() < 2 || lengths.len() > 3 || paint.len() > 1 {
                    return None;
                }
                step.name = "feDropShadow".into();
                (step.x, step.y) = (lengths[0], lengths[1]);
                if let Some(&blur) = lengths.get(2) {
                    step.k[0] = if blur > 0.0 { blur } else { 0.0 };
                    step.k[1] = step.k[0];
                }
                (step.color, step.alpha) = (state.color, state.color_alpha);
                if let Some(&paint) = paint.first()
                    && paint != "currentcolor"
                {
                    let color = HashMap::from([("flood-color", paint.to_string())]);
                    (step.color, step.alpha) = flood_color(&color);
                }
            }
            "opacity" => {
                let opacity = parse_svg_opacity(value)?;
                step.name = "feColorMatrix".into();
                step.matrix = Some(fading_matrix(opacity));
            }
            _ => {
                let matrix = color_function(name, value)?;
                step.name = "feColorMatrix".into();
                step.recolor = ColorStep::new(&matrix, None, false);
                step.matrix = Some(matrix);
            }
        }
        step.pixels = Rc::new(PixelStep { matrix: step.matrix, ..PixelStep::default() });
        filter.steps.push(step);
    }
    (!filter.steps.is_empty()).then_some(filter)
}

/// Whether the function of a filter property, by its name, changes colors
pub(crate) fn is_color_function(name: &str) -> bool {
    color_function(trim_space(name), "").is_some()
}

/// The parts of a drop-shadow: those between the spaces that are not in the
/// parentheses of a color
fn shadow_parts(value: &str) -> Vec<&str> {
    let mut depth = 0;
    let between = |c: char| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && matches!(c, ' ' | '\t' | '\n' | '\r')
    };
    value.split(between).filter(|part| !part.is_empty()).collect()
}

/// How the alpha of a layer is made from that of the element, or, of a layer in
/// the colors of the element, all of its channels. Planes are shared by those
/// made of them.
pub(crate) struct Plane {
    pub(crate) kind: Kind,
    pub(crate) a: Option<Rc<Plane>>,
    pub(crate) b: Option<Rc<Plane>>,
    /// How far it is moved, blurred or spread, in the user space
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) k: [f64; 4],
    pub(crate) linear: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// The element
    Source,
    /// The filter's box, whole
    Flood,
    /// a, moved
    Offset,
    /// a, blurred
    Blur,
    /// a, grown, or with k[0] shrunk
    Spread,
    /// k[0] times a plus k[1], from 0 to 1
    Scale,
    /// a where b is
    In,
    /// a where b is not
    Out,
    /// k[0]ab + k[1]a + k[2]b + k[3]
    Arithmetic,
}

/// A part of what a filter draws, the first at the bottom: the element, in its
/// colors, or its shape in one color
#[derive(Clone)]
pub(crate) struct Layer {
    pub(crate) plane: Rc<Plane>,
    /// In the colors of the element
    pub(crate) graphic: bool,
    /// What is done to these, one after the other
    pub(crate) recolor: Steps,
    pub(crate) color: i64,
    /// How it is mixed with the layers under it, or ""
    pub(crate) blend: BlendMode,
    /// In colors that are not known: it is not drawn, but its shape may be
    unknown: bool,
}

fn plane_of(kind: Kind, a: Option<&Rc<Plane>>, b: Option<&Rc<Plane>>, k: [f64; 4]) -> Rc<Plane> {
    Rc::new(Plane { kind, a: a.cloned(), b: b.cloned(), x: 0.0, y: 0.0, k, linear: false })
}

fn layer_of(plane: Rc<Plane>, color: i64) -> Layer {
    Layer { plane, graphic: false, recolor: Vec::new(), color, blend: "", unknown: false }
}

fn each(layers: &[Layer], change: impl Fn(&Rc<Plane>) -> Rc<Plane>) -> Vec<Layer> {
    layers.iter().map(|layer| Layer { plane: change(&layer.plane), ..layer.clone() }).collect()
}

/// The layers over the others
fn over(under: &[Layer], layers: &[Layer]) -> Vec<Layer> {
    [under, layers].concat()
}

/// The layers in the shape, or out of it
fn cut(kind: Kind, layers: &[Layer], shape: Option<&Rc<Plane>>) -> Vec<Layer> {
    match shape {
        Some(_) => each(layers, |a| plane_of(kind, Some(a), shape, [0.0; 4])),
        None if kind == Kind::In => Vec::new(),
        None => layers.to_vec(),
    }
}

/// What a filter draws, as layers
pub(crate) struct Layers {
    pub(crate) drawn: Vec<Layer>,
    /// The layers are all that the filter is
    pub(crate) exact: bool,
    /// It mixes their colors in linear RGB, which a PDF does not
    pub(crate) mixes: bool,
    /// Otherwise the element is drawn as it is
    pub(crate) ok: bool,
}

impl Filter {
    /// What the filter draws of an element whose bounding box is of the width
    /// and height; opaque is for an element that nothing shows through
    pub(crate) fn layers(&self, width: f64, height: f64, opaque: bool) -> Layers {
        let source = plane_of(Kind::Source, None, None, [0.0; 4]);
        let flood = plane_of(Kind::Flood, None, None, [0.0; 4]);
        let mut results: Vec<Vec<Layer>> = Vec::with_capacity(self.steps.len());
        let mut partly = false; // Something of it is not drawn
        let (mut exact, mut mixes) = (!self.exact, false);
        let (scale_x, scale_y) = if self.in_box { (width, height) } else { (1.0, 1.0) };
        for step in &self.steps {
            let of = |input: Option<&Input>| match input {
                Some(Input::Graphic) => {
                    vec![Layer { graphic: true, ..layer_of(source.clone(), 0) }]
                }
                Some(Input::Alpha) => vec![layer_of(source.clone(), 0)],
                Some(&Input::Step(step)) => results[step].clone(),
                None => Vec::new(),
            };
            let (input, input2) = (of(step.inputs.first()), of(step.inputs.get(1)));
            let (x, y) = (step.x * scale_x, step.y * scale_y);
            exact &= !step.pixels.given;
            let result = match step.name.as_str() {
                "feOffset" => {
                    exact &= !has_flood(&input);
                    each(&input, |a| moved(a, x, y))
                }
                "feGaussianBlur" => {
                    exact &= !has_flood(&input) && input.len() < 2;
                    each(&input, |a| blurred(a, x, y, step.linear))
                }
                "feMorphology" if x == 0.0 && y == 0.0 => input, // It does nothing
                "feMorphology" => {
                    exact &= !has_flood(&input);
                    let shrink = if step.operator == "dilate" { 0.0 } else { 1.0 };
                    each(&input, |a| {
                        Rc::new(Plane {
                            kind: Kind::Spread,
                            a: Some(a.clone()),
                            b: None,
                            x,
                            y,
                            k: [shrink, 0.0, 0.0, 0.0],
                            linear: false,
                        })
                    })
                }
                "feFlood" => {
                    exact &= self.steps.len() > 1;
                    if step.alpha > 0.0 {
                        vec![layer_of(scaled(&flood, step.alpha, 0.0), step.color)]
                    } else {
                        Vec::new()
                    }
                }
                "feDropShadow" => {
                    let mut result = Vec::new();
                    if let Some(shape) = shape_of(&input) {
                        let shape = blurred(&shape, step.k[0] * scale_x, step.k[1] * scale_y, false);
                        result.push(layer_of(scaled(&moved(&shape, x, y), step.alpha, 0.0), step.color));
                        mixes |= step.linear && !opaque;
                    }
                    result.extend(input);
                    result
                }
                "feMerge" => {
                    let mut result = Vec::new();
                    for input in &step.inputs {
                        let over = of(Some(input));
                        mixes |= !result.is_empty() && step.linear && !(opaque && is_solid(&over));
                        result.extend(over);
                        if result.len() > MAX_LAYERS {
                            break; // Drawn as pixels
                        }
                    }
                    result
                }
                "feBlend" => {
                    let mut result = over(&input2, &input);
                    let solid = step.blend.is_empty() && opaque && is_solid(&input);
                    mixes |= !input2.is_empty() && step.linear && !solid;
                    if !step.blend.is_empty() {
                        // The input is blended as one, not each of its layers
                        exact &= input.len() < 2 && input.iter().all(|layer| layer.blend.is_empty());
                        for layer in result.iter_mut().skip(input2.len()).filter(|layer| layer.blend.is_empty()) {
                            layer.blend = step.blend;
                        }
                    }
                    result
                }
                "feColorMatrix" | "feComponentTransfer" => match &step.matrix {
                    None => {
                        partly = true;
                        input
                    }
                    Some(matrix) => {
                        let fades = matrix[18] > 0.0 && matrix[18] < 1.0;
                        let mixed = matrix[15] != 0.0 || matrix[16] != 0.0 || matrix[17] != 0.0;
                        let alpha = step.pixels.transfer.as_ref().and_then(|transfer| transfer[0].as_ref());
                        let bent = alpha.is_some_and(|alpha| !alpha.is_line());
                        exact &= input.iter().all(|layer| !(layer.graphic && mixed || bent));
                        let recolored = |(k, layer): (usize, &Layer)| {
                            let mut layer = layer.clone();
                            // What is under another layer does not show through
                            // it once it fades
                            if fades && let Some(above) = shape_of(&input[k + 1..]) {
                                layer.plane = plane_of(Kind::Out, Some(&layer.plane), Some(&above), [0.0; 4]);
                            }
                            layer.recolored(matrix, step.recolor.as_ref(), step.linear)
                        };
                        input.iter().enumerate().map(recolored).collect()
                    }
                },
                "feComposite" => {
                    let (shape, shape2) = (shape_of(&input), shape_of(&input2));
                    exact &= input.len() < 2 && (step.operator != "xor" || input2.len() < 2);
                    let mixed = !input2.is_empty() && step.linear && !(opaque && is_solid(&input));
                    match step.operator.as_str() {
                        "in" => cut(Kind::In, &input, shape2.as_ref()),
                        "out" => cut(Kind::Out, &input, shape2.as_ref()),
                        "atop" => {
                            mixes |= mixed;
                            over(&input2, &cut(Kind::In, &input, shape2.as_ref()))
                        }
                        "xor" => {
                            over(&cut(Kind::Out, &input2, shape.as_ref()), &cut(Kind::Out, &input, shape2.as_ref()))
                        }
                        "lighter" => {
                            exact = false;
                            input
                        }
                        "arithmetic" => {
                            let empty = scaled(&flood, 0.0, 0.0);
                            let (a, b) = (shape.unwrap_or(empty.clone()), shape2.unwrap_or(empty));
                            let plane = if step.k == [0.0, -1.0, 1.0, 0.0] {
                                // An inner shadow: where the second is and the
                                // first is not
                                plane_of(Kind::In, Some(&scaled(&a, -1.0, 1.0)), Some(&b), [0.0; 4])
                            } else {
                                plane_of(Kind::Arithmetic, Some(&a), Some(&b), step.k)
                            };
                            vec![Layer { unknown: true, ..layer_of(plane, 0) }]
                        }
                        _ => {
                            mixes |= mixed;
                            over(&input2, &input)
                        }
                    }
                }
                "feDisplacementMap" | "feConvolveMatrix" => {
                    partly = true; // What they change is drawn as it is
                    input
                }
                _ => {
                    partly = true;
                    Vec::new()
                }
            };
            if result.len() > MAX_LAYERS {
                return Layers { drawn: Vec::new(), exact: false, mixes: false, ok: self.exact };
            }
            results.push(result);
        }
        let mut drawn = results.pop().unwrap_or_default();
        let count = drawn.len();
        drawn.retain(|layer| !layer.unknown);
        partly |= drawn.len() < count;
        for layer in &mut drawn {
            layer.plane = ordered(&layer.plane);
        }
        let ok = drawn.iter().any(|layer| layer.graphic) || !partly;
        Layers { drawn, exact: exact && !partly, mixes, ok }
    }
}

/// Whether one of the layers is of the region of the filter, whose edges are
/// seen once it is moved or blurred
fn has_flood(layers: &[Layer]) -> bool {
    layers.iter().any(|layer| is_flooded(&layer.plane))
}

fn is_flooded(plane: &Rc<Plane>) -> bool {
    let mut next = Some(plane);
    while let Some(plane) = next {
        match plane.kind {
            Kind::Scale if plane.k[0] == 0.0 => return plane.k[1] > 0.0,
            Kind::Flood => return true,
            Kind::Scale if plane.k[1] > 0.0 => return true,
            Kind::Arithmetic if plane.k[3] > 0.0 => return true,
            Kind::In => return false,
            _ => next = plane.a.as_ref(),
        }
    }
    false
}

/// Whether the layers are the element as it is, or one made like it, whose edges
/// alone are mixed with what is under them
fn is_solid(layers: &[Layer]) -> bool {
    layers.iter().all(|layer| layer.graphic && matches!(layer.plane.kind, Kind::Source | Kind::Offset))
}

/// The alpha of the layers together, or None for none
fn shape_of(layers: &[Layer]) -> Option<Rc<Plane>> {
    let mut shape: Option<Rc<Plane>> = None;
    for layer in layers {
        shape = Some(match shape {
            None => layer.plane.clone(),
            Some(shape) if Rc::ptr_eq(&shape, &layer.plane) => shape,
            // One over the other: a + b - ab
            Some(shape) => plane_of(Kind::Arithmetic, Some(&layer.plane), Some(&shape), [-1.0, 1.0, 1.0, 0.0]),
        });
    }
    shape
}

/// The plane moved, itself when it is not
fn moved(plane: &Rc<Plane>, x: f64, y: f64) -> Rc<Plane> {
    if x == 0.0 && y == 0.0 || plane.kind == Kind::Flood {
        return plane.clone();
    }
    Rc::new(Plane { kind: Kind::Offset, a: Some(plane.clone()), b: None, x, y, k: [0.0; 4], linear: false })
}

/// The plane blurred, itself when it is not
fn blurred(plane: &Rc<Plane>, x: f64, y: f64, linear: bool) -> Rc<Plane> {
    if x == 0.0 && y == 0.0 || plane.kind == Kind::Flood {
        return plane.clone();
    }
    Rc::new(Plane { kind: Kind::Blur, a: Some(plane.clone()), b: None, x, y, k: [0.0; 4], linear })
}

/// The plane times k plus c, itself when that is the same
fn scaled(plane: &Rc<Plane>, k: f64, c: f64) -> Rc<Plane> {
    if k == 1.0 && c == 0.0 {
        return plane.clone();
    }
    plane_of(Kind::Scale, Some(plane), None, [k, c, 0.0, 0.0])
}

/// The plane with what cuts it to another, or out of it, done last, where a
/// faint one is made fainter after that: the shape of the element then cuts it
/// as sharply as a path is drawn
fn ordered(plane: &Rc<Plane>) -> Rc<Plane> {
    let fades = plane.kind == Kind::Scale && plane.k[1] == 0.0 && (0.0..=1.0).contains(&plane.k[0]);
    if let Some(a) = plane.a.as_ref().filter(|_| fades) {
        let cut = ordered(a);
        if let (Kind::In | Kind::Out, Some(a)) = (cut.kind, &cut.a) {
            return plane_of(cut.kind, Some(&scaled(a, plane.k[0], 0.0)), cut.b.as_ref(), [0.0; 4]);
        }
    }
    plane.clone()
}

impl Layer {
    /// The layer with its color, and its alpha, by the matrix of an
    /// feColorMatrix, and by what that does to the colors. Those of the element
    /// itself are changed as it is drawn, but for a matrix that makes them all
    /// one.
    fn recolored(mut self, m: &ColorMatrix, step: Option<&Rc<ColorStep>>, linear: bool) -> Layer {
        let one = !step.is_some_and(|step| step.has_tables())
            && (0..3).all(|row| m[5 * row..5 * row + 4].iter().all(|&v| v == 0.0));
        let source = self.graphic || self.unknown;
        if source && !one {
            if self.graphic {
                self.recolor.extend(step.cloned());
            }
            self.plane = scaled(&self.plane, m[18], m[19]);
            return self;
        }
        if one {
            self.blend = ""; // The same color as what is under it
        }
        if source {
            // The alpha is that of the element, whatever its colors
            (self.graphic, self.unknown) = (false, false);
            self.recolor.clear();
            self.plane = scaled(&self.plane, m[18], m[19]);
        } else {
            let of = |i: usize, shift: u32| m[15 + i] * channel(self.color >> shift & 0xFF, linear);
            self.plane = scaled(&self.plane, m[18], of(0, 16) + of(1, 8) + of(2, 0) + m[19]);
        }
        if one {
            self.color = [4, 9, 14].iter().fold(0, |c, &k| c << 8 | i64::from(channel_of(m[k], linear)));
        } else if let Some(step) = step {
            self.color = step.of(self.color);
        }
        self
    }
}
