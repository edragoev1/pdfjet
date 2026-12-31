//! What an SVG costs to draw, as the limits count it: 20 an element, and a
//! number of a path or its points, an element a <use> names counted again, a
//! marker again for each vertex it is drawn at, a clip path's elements and
//! numbers again for each element it clips, a mask again for each element it
//! masks, whose numbers are read again for its bounding box, a form and the
//! stops of its gradient for a stroke or a text of a gradient, and two forms
//! more for the stroke of a text, two forms for
//! a fill or a stroke of a pattern, those two more for the stroke of a text too,
//! and what is in its tile for each size it is read at, the pixels and the bytes of a picture, what is in
//! an SVG file in it each time that is drawn, a form for a group with
//! an opacity or a filter, two for an element with a blend mode, the steps of
//! the filter, its blurs and the others that work on pixels, and what is in it
//! again, as it is drawn as pixels,
//! all that is in an element once for each of the colors its filter draws it in,
//! and what is copied in new colors again, with the parts of its gradients, its
//! tiles and its pictures, a JPEG as the function that recolors it,
//! a matrix for each letter of a text on a path, or that is turned, spaced or
//! placed by a list, the lines of its decoration, for each letter so placed or
//! for each of its runs, and what the rules of the style sheet for an element take to
//! find and to apply; an SVG that cannot be read costs nothing here, and is
//! refused where it is drawn, but one past the limits of the style sheet is
//! past the room.

use crate::strings::trim_space;
use crate::svg_blend::blend_mode;
use crate::svg_filter::is_color_function;
use crate::svg_image::{
    MAX_SVG_PROPERTY, Reader, attribute, determinant, is_gradient, parse_svg_opacity, parse_svg_paint,
    parse_svg_transform, svg_href, svg_href_value, svg_url_id,
};
use crate::svg_picture::{data_of, is_svg_url, pixels_of};
use crate::svg_recolor::{STOPS_BETWEEN, ids_of};
use crate::svg_style::{StyleSheet, SvgVariables};
use crate::xml_parser::{NodeId, XmlDoc, decode_xml_or_latin, parse_xml_skipping_doctype};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How deep, in elements, use elements and markers, the counting goes, as
/// svgCostDepth; an SVG deeper is over the limit. The engine refuses one that
/// nests more than 48 deep where it draws (9,000 use elements, each of the
/// next, took the counting as deep, past the end of its stack)
const SVG_COST_DEPTH: usize = 100;
/// The elements of path operations, which the clip paths of what they are in
/// are written again for, and those markers are drawn on, at each vertex
const SHAPES: [&str; 7] = ["path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];
const MARKED: [&str; 4] = ["path", "line", "polyline", "polygon"];
const TEMPLATES: [&str; 8] =
    ["defs", "clipPath", "mask", "pattern", "symbol", "marker", "linearGradient", "radialGradient"];
const TEXTS: [&str; 4] = ["text", "tspan", "a", "textPath"];
/// The slots of what an element declares: its three markers and the gradients
/// of its fill and its stroke, which it inherits, then its clip path and its
/// mask, which it does not
const FILL: usize = 3;
const STROKE: usize = 4;
const CLIP: usize = 5;
const MASK: usize = 6;
const INHERITED: usize = 5;
const SLOTS: usize = 7;
/// The clip path of the region of a mask, as clip_cost counts one: an
/// element, and the numbers of its four points
const REGION_COST: i64 = 9;
/// The form of a group with an opacity, as an element
const GROUP_COST: i64 = 20;
/// The forms of an element with a blend mode: its own, and that of the element
/// it is in that isolates it, or of the image
const BLEND_COST: i64 = 40;
/// A step of a filter that blurs: a picture, of up to 2,000,000 pixels
const BLUR_COST: i64 = 100;
/// The least of a step that makes noise, and of each of its octaves: from 1.6 to
/// 4 times the time of a blur
const NOISE_COST: i64 = 200;
const OCTAVE_COST: i64 = 25;
const MAX_OCTAVES: f64 = 9.0;
/// Each number of the kernel of a convolution, beside a blur, and the most of
/// them: from there the pixels are fewer, as the work of an image is limited
const KERNEL_COST: i64 = 4;
const MAX_KERNEL_COST: i64 = 1300;
/// A step that lights, spreads or displaces: up to 1.5 times the time of a blur
const PIXEL_STEP_COST: i64 = 150;
/// The colors of the function that recolors a JPEG, counted as pixels
const JPEG_COLORS: i64 = 17 * 17 * 17;
/// The matrix of a letter on a path, or of one placed by itself in a line
const LETTER_COST: i64 = 2;
/// A line of the decoration of such a letter, which takes half its time, and one
/// of a run: a rectangle, as an element and its four points
const LETTER_LINE_COST: i64 = 1;
const LINE_COST: i64 = 9;
/// The comparisons of the parts of selectors with elements, and the
/// declarations applied to them, that cost 1
const STYLE_WORK: i64 = 10;
/// The forms of a stroke of a text in a gradient or a pattern beside those of
/// the paint: its shape, which masks it, and the group of the paint
const TEXT_STROKE_COST: i64 = 40;
/// How often the rules for a stop are found: for the mean color of its
/// gradient, for the gradient and as an element
const STOP_READS: i64 = 3;
/// The forms of a fill or a stroke of a pattern, its tiling and what is drawn
/// in it, as two elements
const TILING_COST: i64 = 40;
/// The pixels of a PNG, a BMP or a WebP that cost 1: 500,000 are the limit of the PNGs
/// of a document, and of an SVG
const PIXELS: i64 = 50;
/// The bytes of a picture, which the PDF holds too, that cost 1
const PICTURE_BYTES: i64 = 100;
/// The numbers of the four points of a picture
const PICTURE_POINTS: i64 = 8;
/// The gradients the href of a gradient is followed to, and the patterns that
/// of a pattern, as the engine does
const HREFS: usize = 10;

/// The cost of the SVG, past the room room + 1
pub fn svg_cost(bytes: &[u8], room: i64) -> i64 {
    let Ok(text) = decode_xml_or_latin(bytes) else { return 0 };
    let Ok(doc) = parse_xml_skipping_doctype(&text) else { return 0 };
    let doc = Rc::new(doc);
    let n = doc.nodes.len();
    let mut c = Cost {
        doc: &doc,
        room,
        ids: HashMap::new(),
        rules: StyleSheet::of(&doc),
        past: false,
        decls: vec![None; n],
        own: vec![None; n],
        clips: vec![None; n],
        patterns: HashMap::new(),
        parents: vec![None; n],
        reader: RefCell::default(),
        embedded: HashMap::new(),
        tiles: HashSet::new(),
        pictures: HashSet::new(),
        pictured: HashSet::new(),
        filters: RefCell::default(),
        functions: RefCell::default(),
        colorings: HashMap::new(),
        spaces: 0,
        drawing: HashSet::new(),
        reusing: HashSet::new(),
    };
    c.collect(doc.root);
    let cost = c.of(doc.root, Within::default(), &Default::default(), false, 1);
    if c.past { room + 1 } else { cost }
}

/// What an element declares: of each slot the element it names, or that it
/// names none, or None for a slot it does not set; whether it has an opacity
/// other than 1 and a blend mode other than normal, what its filter costs, how
/// much its transform scales it, and what the rules for it cost
#[derive(Clone, Default)]
struct Declared {
    slots: [Option<Option<NodeId>>; SLOTS],
    fades: bool,
    blends: bool,
    /// What its filter costs, 0 for none
    filter: i64,
    recolor: Recolor,
    scale: Option<f64>,
    styling: i64,
    /// Whether its letters, and its words, are spaced, or None for what it is
    /// in says
    spaced: [Option<bool>; 2],
    /// The lines of its decoration: those of what it is in are drawn too
    lines: i64,
    variables: Option<Rc<SvgVariables>>,
}

/// How a filter changes the colors of the element: in how many colors it is
/// drawn, its own too, and a number of the filter, or 0 for none that does
#[derive(Clone, Copy, Default)]
struct Recolor {
    draws: i64,
    number: u64,
}

type Inherited = [Option<NodeId>; INHERITED];

/// What an element is drawn in: hidden or not, the cost of its clip paths for
/// each shape, and how many elements with a mask, each of which reads its
/// numbers again for its bounding box
#[derive(Clone, Copy, Default)]
struct Within {
    hidden: bool,
    clip: i64,
    masks: i64,
    /// The elements with a filter, each of which draws it as pixels
    filters: i64,
    /// A number of the filters it is in that change colors, all together, or 0
    colors: u64,
    /// In a textPath, or an element with a rotate or a textLength: each letter
    /// is placed by itself
    by_letter: bool,
    /// Whether the letters, and the words, are spaced, which places each letter
    /// by itself too
    spaced: [bool; 2],
    /// The most letters that the lists of x, y, dx and dy of what it is in place
    places: i64,
    /// The lines of the decorations of what it is in
    lines: i64,
    space: Space,
}

impl Within {
    /// Takes in what the element says of how the text in it is placed and
    /// decorated
    fn place(&mut self, name: &str, attributes: &[(String, String)], d: &Declared) {
        for (spaced, own) in self.spaced.iter_mut().zip(d.spaced) {
            *spaced = own.unwrap_or(*spaced);
        }
        self.lines += d.lines;
        if !TEXTS.contains(&name) {
            return;
        }
        self.by_letter |= name == "textPath";
        for (name, value) in attributes {
            match name.as_str() {
                "textLength" => self.by_letter = true,
                "rotate" => self.by_letter |= value.bytes().any(|b| (b'1'..=b'9').contains(&b)),
                "x" | "y" | "dx" | "dy" => {
                    let places = svg_numbers(value);
                    if places > 1 {
                        self.places = self.places.max(places);
                    }
                }
                _ => {}
            }
        }
    }

    /// The matrices of the letters of a text of that many, in that many runs, and
    /// the lines of its decoration
    fn letters_cost(&self, letters: i64, runs: i64) -> i64 {
        let all = self.by_letter || self.spaced.contains(&true);
        let placed = if all { letters } else { letters.min(self.places) };
        let lines = if letters > 0 { runs * LINE_COST } else { 0 };
        placed * LETTER_COST + self.lines * (placed * LETTER_LINE_COST + lines)
    }
}

/// Where the tile of a pattern is read once for all the shapes of it: a number
/// for each viewport or marker, and the scale in it, as its bits
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Space {
    number: u64,
    scale: u32,
}

impl Space {
    fn new(number: u64) -> Space {
        Space { number, scale: 1f32.to_bits() }
    }
}

/// The elements by their ids, the rules of the style sheets, and whether they
/// are past their limits, what each element declares and its own cost,
/// each clip path's, the elements being drawn and those drawn again, as the
/// engine's reader keeps them, and what is left of the limit
struct Cost<'a> {
    doc: &'a Rc<XmlDoc>,
    room: i64,
    ids: HashMap<&'a str, NodeId>,
    rules: StyleSheet,
    past: bool,
    decls: Vec<Option<Rc<Declared>>>,
    own: Vec<Option<(i64, i64)>>,
    clips: Vec<Option<(i64, i64)>>,
    /// The patterns asked for, the tiles counted, by the elements of what is
    /// in them and where they are read, the pictures counted, by their hrefs
    /// and by their elements, as an href is long,
    /// and how many spaces there are
    patterns: HashMap<NodeId, Option<(NodeId, bool)>>,
    /// The element each is in
    parents: Vec<Option<NodeId>>,
    /// What reads the filter elements that change colors, once one is asked for
    reader: RefCell<Option<Option<Box<Reader>>>>,
    /// What the SVG files in it cost each time they are drawn, by their hrefs
    embedded: HashMap<&'a str, i64>,
    tiles: HashSet<(NodeId, Space, u64)>,
    pictures: HashSet<(&'a str, u64)>,
    pictured: HashSet<(NodeId, u64)>,
    /// The steps of the filters asked for, what those that work on pixels cost,
    /// and what they do to the colors
    filters: RefCell<HashMap<NodeId, (i64, i64, Recolor)>>,
    /// The numbers of the filter properties that change colors, by their values,
    /// and of the filters in others, by the number of these and their own
    functions: RefCell<HashMap<String, u64>>,
    colorings: HashMap<(u64, u64), u64>,
    spaces: u64,
    drawing: HashSet<NodeId>,
    reusing: HashSet<NodeId>,
}

/// What an element inherits, and what it gives instead
fn inherit(inherited: &Inherited, d: &Declared) -> Inherited {
    std::array::from_fn(|i| d.slots[i].unwrap_or(inherited[i]))
}

impl<'a> Cost<'a> {
    /// Each id its first element, in the order of the document, as the
    /// engine reads it: an id of a prefix too, and no empty one
    fn collect(&mut self, root: NodeId) {
        let mut elements = vec![root];
        while let Some(node) = elements.pop() {
            let n = &self.doc.nodes[node];
            if let Some(id) = attribute(&n.attributes, "id")
                && !id.is_empty()
                && !self.ids.contains_key(id)
            {
                self.ids.insert(id, node);
            }
            for &child in &n.children {
                self.parents[child] = Some(node);
            }
            elements.extend(n.children.iter().rev());
        }
    }

    /// How many numbers the d and the points of the element have, and how
    /// many closings its d
    fn own_cost(&mut self, node: NodeId) -> (i64, i64) {
        if let Some(own) = self.own[node] {
            return own;
        }
        let mut own = (0, 0);
        for (name, value) in &self.doc.nodes[node].attributes {
            let on_path = name == "path" && self.doc.nodes[node].local_name() == "textPath";
            if name == "d" || name == "points" || on_path {
                own.0 += svg_numbers(value);
            }
            if name == "d" {
                own.1 += value.bytes().filter(|&b| b == b'z' || b == b'Z').count() as i64;
            }
        }
        self.own[node] = Some(own);
        own
    }

    /// What the element declares, as elementState sets it: its attributes, the
    /// rules for it, and its style attribute
    fn decls_of(&mut self, node: NodeId) -> Rc<Declared> {
        // Those it is in first, whose variables it inherits: a loop, not recursion
        let mut elements = Vec::new();
        let mut next = Some(node);
        while let Some(element) = next.filter(|&element| self.decls[element].is_none()) {
            elements.push(element);
            next = self.parents[element];
        }
        let mut d = next.and_then(|element| self.decls[element].clone());
        while let Some(element) = elements.pop() {
            let own = Rc::new(self.read_decls(element, d.and_then(|d| d.variables.clone())));
            self.decls[element] = Some(own.clone());
            d = Some(own);
        }
        d.unwrap_or_default()
    }

    fn read_decls(&mut self, node: NodeId, variables: Option<Rc<SvgVariables>>) -> Declared {
        let mut d = Declared { variables, ..Declared::default() };
        let doc = self.doc;
        let n = &doc.nodes[node];
        let transform = attribute(&n.attributes, "transform").and_then(|value| parse_svg_transform(value, None));
        d.scale = transform.map(|m| determinant(&m).abs().sqrt());
        let mut style = None;
        for (name, value) in &n.attributes {
            // The blend mode is a property of CSS, and no attribute
            if name.contains(':') || name == "mix-blend-mode" {
                continue;
            }
            self.declare(&mut d, name, value);
            if name == "style" && style.is_none() {
                style = Some(value.as_str());
            }
        }
        let work = self.rules.work();
        let mut variables = d.variables.take();
        let declarations = self.rules.declarations_for(node, style.unwrap_or(""), &mut variables);
        let mut values = Vec::new();
        for declaration in declarations.unwrap_or_else(|_| {
            self.past = true;
            Vec::new()
        }) {
            match self.rules.value(&declaration.value, variables.as_deref()) {
                Ok(value) => values.extend(value.map(|value| (declaration.name.clone(), value.into_owned()))),
                Err(_) => self.past = true,
            }
        }
        d.variables = variables;
        d.styling = (self.rules.work() - work) / STYLE_WORK;
        if n.local_name() == "stop" {
            d.styling *= STOP_READS;
        }
        for (property, value) in &values {
            self.declare(&mut d, property, value);
        }
        d
    }

    /// The slots of the property: the element it names; what is no paint is
    /// left out, as the engine leaves it out
    fn declare(&self, d: &mut Declared, name: &str, value: &str) {
        let value = trim_space(value);
        if name == "mix-blend-mode" && value.len() <= MAX_SVG_PROPERTY {
            let mode = value.to_lowercase();
            if mode == "inherit" {
                d.blends = true; // As what it is in may be
            } else if let Some(mode) = blend_mode(&mode) {
                d.blends = !mode.is_empty();
            }
            return;
        }
        if value == "inherit" || value.len() > MAX_SVG_PROPERTY {
            return;
        }
        if name == "opacity" {
            if let Some(opacity) = parse_svg_opacity(value) {
                d.fades = opacity != 1.0;
            }
            return;
        }
        if name == "filter" {
            (d.filter, d.recolor) = self.filter_cost(value);
            return;
        }
        let spacing = ["letter-spacing", "word-spacing"].iter().position(|&spacing| spacing == name);
        if let Some(spacing) = spacing {
            // A length that is not 0
            let number = value.split(|c: char| c.is_ascii_alphabetic() || c == '%').next().unwrap_or("");
            if value == "normal" || value == "initial" {
                d.spaced[spacing] = Some(false);
            } else if let Ok(number) = number.parse::<f64>() {
                d.spaced[spacing] = Some(number != 0.0);
            }
            return;
        }
        if name == "text-decoration" || name == "text-decoration-line" {
            let is_line = |line: &&str| value.split_whitespace().any(|field| field == *line);
            d.lines = ["underline", "overline", "line-through"].iter().filter(|line| is_line(line)).count() as i64;
            return;
        }
        let slots: &[usize] = match name {
            "marker" => &[0, 1, 2],
            "marker-start" => &[0],
            "marker-mid" => &[1],
            "marker-end" => &[2],
            "fill" => &[FILL],
            "stroke" => &[STROKE],
            "clip-path" => &[CLIP],
            "mask" => &[MASK],
            _ => &[],
        };
        for &slot in slots {
            let mut target = self.ids.get(svg_url_id(value).as_str()).copied();
            if let Some(t) = target {
                let n = &self.doc.nodes[t];
                let named = match slot {
                    CLIP => n.local_name() == "clipPath",
                    MASK => n.local_name() == "mask",
                    FILL | STROKE => is_gradient(n) || n.local_name() == "pattern",
                    _ => n.local_name() == "marker",
                };
                if !named {
                    target = None;
                }
            }
            if target.is_none() && (slot == FILL || slot == STROKE) && parse_svg_paint(&HashMap::new(), value).is_none()
            {
                continue;
            }
            d.slots[slot] = Some(target);
        }
    }

    /// What a step of a filter costs beside itself: what it takes to work on up to
    /// 2,000,000 pixels, to a blur
    fn step_cost(&self, node: NodeId) -> i64 {
        let n = &self.doc.nodes[node];
        match n.local_name() {
            "feGaussianBlur" | "feDropShadow" => BLUR_COST,
            "feTurbulence" => {
                let octaves: Option<f64> =
                    attribute(&n.attributes, "numOctaves").and_then(|value| trim_space(value).parse().ok());
                NOISE_COST + OCTAVE_COST * octaves.unwrap_or(1.0).clamp(1.0, MAX_OCTAVES) as i64
            }
            "feConvolveMatrix" => {
                let numbers = attribute(&n.attributes, "kernelMatrix").map_or(0, svg_numbers);
                BLUR_COST + (KERNEL_COST * numbers).min(MAX_KERNEL_COST)
            }
            "feDiffuseLighting" | "feSpecularLighting" | "feMorphology" | "feDisplacementMap" => PIXEL_STEP_COST,
            _ => 0,
        }
    }

    /// What the filter of the value costs an element: a form, its steps, and
    /// what those that work on pixels take; and how it changes its colors
    fn filter_cost(&self, value: &str) -> (i64, Recolor) {
        let after = value.find(')').map_or("", |end| &value[end + 1..]);
        if !trim_space(after).is_empty() && value.to_ascii_lowercase().contains("url(") {
            // A list of filters, one after the other: the color of each layer
            // of one is changed by the next
            let (mut cost, mut recolor) = (0, Recolor { draws: 1, number: 0 });
            for one in value.split_inclusive(')') {
                let (own, colors) = self.filter_cost(trim_space(one));
                cost += own;
                if colors.number != 0 {
                    recolor.draws = (recolor.draws * colors.draws).min(self.room + 1);
                    recolor.number = self.function_number(value);
                }
            }
            return (cost, if recolor.number == 0 { Recolor::default() } else { recolor });
        }
        let (steps, pixels, mut recolor);
        let id = svg_url_id(value);
        if id.is_empty() {
            let lower = value.to_ascii_lowercase();
            let count = |name: &str| lower.matches(name).count() as i64;
            (steps, pixels) = (count("("), BLUR_COST * (count("blur") + count("drop-shadow")));
            recolor = Recolor::default();
            if lower.split('(').any(|before| is_color_function(before.rsplit(')').next().unwrap_or(""))) {
                // One after the other, so in one color
                recolor = Recolor { draws: 1, number: self.function_number(&lower) };
            }
        } else {
            let Some(&node) = self.ids.get(id.as_str()) else { return Default::default() };
            let filter = &self.doc.nodes[node];
            if filter.local_name() != "filter" {
                return Default::default();
            }
            // Counted once however many elements have it
            (steps, pixels, recolor) = *self.filters.borrow_mut().entry(node).or_insert_with(|| {
                let is_step = |child: &&NodeId| self.doc.nodes[**child].local_name().starts_with("fe");
                let steps: Vec<i64> =
                    filter.children.iter().filter(is_step).map(|&step| self.step_cost(step)).collect();
                (steps.len() as i64, steps.iter().sum(), self.recolor_of(&id))
            });
        }
        if steps == 0 { Default::default() } else { (GROUP_COST + steps + pixels, recolor) }
    }

    /// The number of a filter property that changes colors. It is even, as those
    /// of the filter elements are odd.
    fn function_number(&self, value: &str) -> u64 {
        let mut functions = self.functions.borrow_mut();
        let next = functions.len() as u64 + 1;
        2 * *functions.entry(value.to_string()).or_insert(next)
    }

    /// How the filter element changes colors: its layers as they are drawn, but
    /// for their floods, whose colors are of no matter here
    fn recolor_of(&self, id: &str) -> Recolor {
        let node = self.ids.get(id).copied().unwrap_or_default();
        let changes = |name: &str| matches!(name, "feColorMatrix" | "feComponentTransfer");
        if !self.doc.nodes[node].children.iter().any(|&child| changes(self.doc.nodes[child].local_name())) {
            return Recolor::default();
        }
        let mut reader = self.reader.borrow_mut();
        let reader = reader.get_or_insert_with(|| Reader::of(self.doc.clone(), false).ok().map(Box::new));
        let filter = reader.as_mut().and_then(|reader| reader.filter_named(id).ok().flatten());
        let layers = filter.map(|filter| filter.layers(1.0, 1.0, false).drawn).unwrap_or_default();
        let colors: HashSet<Vec<u64>> = layers.iter().map(|layer| ids_of(&layer.recolor)).collect();
        if colors.iter().all(Vec::is_empty) {
            return Recolor::default();
        }
        Recolor { draws: colors.len() as i64, number: 2 * node as u64 + 1 }
    }

    /// What a clip path costs each element it is read for and each shape it
    /// clips: 1 for each element in it, and the numbers and the closings of
    /// its d or its points, or of what a use in it shows; and what the rules
    /// for them cost each element it is read for
    fn clip_cost(&mut self, clip_path: NodeId) -> (i64, i64) {
        if let Some(cost) = self.clips[clip_path] {
            return cost;
        }
        let (mut cost, mut styling) = (0, self.decls_of(clip_path).styling);
        for &child in &self.doc.nodes[clip_path].children {
            let c = &self.doc.nodes[child];
            let shape = if c.local_name() == "use" {
                self.ids.get(svg_href(&c.attributes).as_str()).copied()
            } else {
                Some(child)
            };
            let Some(shape) = shape else { continue };
            let own = self.own_cost(shape);
            cost += 1 + own.0 + own.1;
            styling += self.decls_of(child).styling;
            if shape != child {
                styling += self.decls_of(shape).styling;
            }
        }
        self.clips[clip_path] = Some((cost, styling));
        (cost, styling)
    }

    /// What a stroke or a text of one of the gradients costs: a form, as an
    /// element, and the stops of the gradient, or of the first its href names
    /// that has any
    fn gradient_cost(&self, gradient: Option<NodeId>) -> i64 {
        let mut next = gradient;
        for _ in 0..HREFS {
            let Some(n) = next.map(|g| &self.doc.nodes[g]).filter(|n| is_gradient(n)) else { break };
            let stops = n.children.iter().filter(|&&c| self.doc.nodes[c].local_name() == "stop").count();
            if stops > 0 {
                return 20 + stops as i64;
            }
            next = self.ids.get(svg_href(&n.attributes).as_str()).copied();
        }
        0
    }

    /// The element whose children the pattern draws, and whether the scale of its
    /// tile is that of the bounding box of each shape, or None for one of none
    fn pattern_of(&self, node: NodeId) -> Option<(NodeId, bool)> {
        let names = ["patternUnits", "patternContentUnits", "viewBox"];
        let mut given = [None; 3];
        let (mut content, mut next) = (None, Some(node));
        for _ in 0..HREFS {
            let Some(chain) = next.filter(|&n| self.doc.nodes[n].local_name() == "pattern") else { break };
            let element = &self.doc.nodes[chain];
            for (value, name) in given.iter_mut().zip(names) {
                *value = value.or_else(|| attribute(&element.attributes, name).map(trim_space));
            }
            if content.is_none() && !element.children.is_empty() {
                content = Some(chain);
            }
            next = self.ids.get(svg_href(&element.attributes).as_str()).copied();
        }
        let [units, content_units, view_box] = given;
        let scaled = match view_box {
            Some(_) => units != Some("userSpaceOnUse"),
            None => content_units == Some("objectBoundingBox"),
        };
        Some((content?, scaled))
    }

    /// What the fills or the strokes of a pattern cost, the times: their forms,
    /// and what is in the tile, once for the shapes in the same space, or for
    /// each when its scale is that of the shape
    fn pattern_cost(&mut self, paint: Option<NodeId>, times: i64, within: &Within, depth: usize) -> i64 {
        let Some(node) = paint.filter(|&n| self.doc.nodes[n].local_name() == "pattern") else { return 0 };
        let pattern = match self.patterns.get(&node) {
            Some(pattern) => *pattern,
            None => {
                let pattern = self.pattern_of(node);
                self.patterns.insert(node, pattern);
                pattern
            }
        };
        let Some((content, scaled_by_shape)) = pattern else { return 0 };
        if self.reusing.contains(&content) || self.drawing.contains(&content) {
            return 0;
        }
        let forms = times * TILING_COST;
        let tiles =
            if scaled_by_shape { times } else { self.tiles.insert((content, within.space, within.colors)) as i64 };
        if tiles == 0 || forms > self.room {
            return forms;
        }
        self.reusing.insert(content);
        let cost = self.apart_cost(content, 0, within.colors, depth);
        self.reusing.remove(&content);
        forms + tiles * cost
    }

    /// What the picture of the element costs the first time it is in the colors:
    /// its pixels, read and compressed again, or the function that recolors a
    /// JPEG, and its bytes
    fn picture_cost(&mut self, node: NodeId, colors: u64) -> i64 {
        let href = svg_href_value(&self.doc.nodes[node].attributes);
        if is_svg_url(href) {
            // The elements of the file in it, each time it is drawn
            if let Some(&cost) = self.embedded.get(href) {
                return cost;
            }
            let cost = data_of(href).map_or(0, |buf| svg_cost(&buf, self.room));
            self.embedded.insert(href, cost);
            return cost;
        }
        if !self.pictured.insert((node, colors)) {
            return 0;
        }
        if !self.pictures.insert((href, colors)) {
            return 0;
        }
        let Some(buf) = data_of(href) else { return 0 };
        let Some(mut pixels) = pixels_of(&buf) else { return 0 };
        if pixels == 0 && colors != 0 {
            pixels = JPEG_COLORS;
        }
        pixels / PIXELS + buf.len() as i64 / PICTURE_BYTES
    }

    /// The cost of what a mask or a pattern draws, in a clip path of the cost and
    /// in the colors, and of what the elements it is in give it
    fn apart_cost(&mut self, node: NodeId, clip: i64, colors: u64, depth: usize) -> i64 {
        let mut elements = self.rules.with_ancestors(node);
        elements.pop(); // The element itself
        let mut inherited = Inherited::default();
        let mut cost = elements.len() as i64;
        let mut within = Within { clip, colors, ..Within::default() };
        for &e in &elements {
            let d = self.decls_of(e);
            within.place("", &[], &d);
            inherited = inherit(&inherited, &d);
            cost += d.styling;
        }
        self.spaces += 1;
        within.space = Space::new(self.spaces);
        cost + self.of(node, within, &inherited, true, depth)
    }

    /// The cost of the element, in what it is drawn in, the markers and the
    /// gradients it inherits, used or not, at a depth. A use of an element
    /// being drawn, or drawn again, costs nothing more, as it draws nothing.
    /// Past the room it stops, at room + 1
    fn of(&mut self, node: NodeId, within: Within, inherited: &Inherited, used: bool, depth: usize) -> i64 {
        if depth > SVG_COST_DEPTH {
            return self.room + 1;
        }
        self.drawing.insert(node);
        let doc = self.doc;
        let n = &doc.nodes[node];
        let name = n.local_name();
        let own = self.own_cost(node);
        let d = self.decls_of(node);
        if self.past {
            return self.room + 1;
        }
        let mut cost = 20 + own.0 + d.styling;
        let mut within = within;
        within.hidden |= TEMPLATES.contains(&name) && !used;
        let hidden = within.hidden;
        let inherited = inherit(inherited, &d);
        // A mask or a pattern is itself neither clipped, masked nor faded
        let apart = name == "mask" || name == "pattern";
        if matches!(name, "svg" | "symbol" | "marker") {
            self.spaces += 1;
            within.space = Space::new(self.spaces);
        } else if !apart && let Some(scaled) = d.scale {
            let scale = f64::from(f32::from_bits(within.space.scale)) * scaled;
            within.space.scale = (scale as f32).to_bits();
        }
        let masked = !hidden && !apart && matches!(d.slots[MASK], Some(Some(_)));
        if masked {
            within.masks += 1;
        }
        within.place(name, &n.attributes, &d);
        let mut draws = 1;
        if !hidden {
            if !apart {
                if let Some(Some(clip_path)) = d.slots[CLIP] {
                    let (c, styling) = self.clip_cost(clip_path);
                    cost += c + styling;
                    within.clip = (within.clip + c).min(self.room + 1);
                }
                if d.filter > 0 && !matches!(name, "tspan" | "textPath") {
                    cost += d.filter;
                    within.filters += 1;
                    if d.recolor.number != 0 {
                        draws = d.recolor.draws;
                        let next = self.colorings.len() as u64 + 1;
                        within.colors = *self.colorings.entry((within.colors, d.recolor.number)).or_insert(next);
                    }
                }
                if d.blends && !matches!(name, "marker" | "tspan" | "textPath") {
                    cost += BLEND_COST;
                }
                // One shape or text is faded with no form
                let marked = MARKED.contains(&name) && inherited[..FILL].iter().any(Option::is_some);
                if d.fades
                    && (marked || !SHAPES.contains(&name) && !matches!(name, "text" | "tspan" | "textPath" | "image"))
                {
                    cost += GROUP_COST;
                }
            }
            // Drawn as pixels in each filter, and copied in new colors
            let again = within.filters + i64::from(within.colors != 0);
            if within.colors != 0 && (SHAPES.contains(&name) || TEXTS.contains(&name)) {
                for slot in [FILL, STROKE] {
                    // The parts of its gradient between the stops
                    cost += self.gradient_cost(inherited[slot]) * STOPS_BETWEEN as i64;
                }
            }
            if SHAPES.contains(&name) {
                cost += within.clip + self.gradient_cost(inherited[STROKE]);
                cost += (within.masks + again) * (1 + own.0 + own.1);
                for slot in [FILL, STROKE] {
                    cost += self.pattern_cost(inherited[slot], 1, &within, depth + 1);
                }
            }
            if name == "image" {
                // Itself, and sliced to its size
                cost += within.clip + PICTURE_POINTS + REGION_COST + within.masks * (1 + PICTURE_POINTS);
                cost += self.picture_cost(node, within.colors);
            }
            if TEXTS.contains(&name) {
                // Its runs: at most one more than the elements in it
                let runs = 1 + n.children.len() as i64;
                cost += runs * self.gradient_cost(inherited[FILL]);
                cost += self.pattern_cost(inherited[FILL], runs, &within, depth + 1);
                let stroke = runs * self.gradient_cost(inherited[STROKE])
                    + self.pattern_cost(inherited[STROKE], runs, &within, depth + 1);
                if stroke > 0 {
                    cost += stroke + runs * TEXT_STROKE_COST;
                }
                let letters = n.text.chars().count() as i64;
                cost += again * letters + within.letters_cost(letters, runs);
            }
        }
        if name == "use"
            && cost <= self.room
            && let Some(&target) = self.ids.get(svg_href(&n.attributes).as_str())
            && !self.drawing.contains(&target)
            && !self.reusing.contains(&target)
        {
            self.reusing.insert(target);
            cost += self.of(target, within, &inherited, true, depth + 1);
            self.reusing.remove(&target);
        }
        if !hidden && MARKED.contains(&name) {
            // Start and end once, mid at each vertex between: fewer than
            // the numbers and closings of a path, half the numbers of points
            let mid = match name {
                "line" => 0,
                "path" => own.0 + own.1,
                _ => own.0 / 2,
            };
            for (i, times) in [1, mid, 1].into_iter().enumerate() {
                if let Some(marker) = inherited[i] {
                    if cost > self.room || times == 0 || self.reusing.contains(&marker) {
                        continue;
                    }
                    self.reusing.insert(marker);
                    cost += times * self.of(marker, within, &Default::default(), true, depth + 1);
                    self.reusing.remove(&marker);
                }
            }
        }
        for &child in &n.children {
            if cost > self.room {
                break;
            }
            cost += self.of(child, within, &inherited, false, depth + 1);
        }
        self.drawing.remove(&node);
        // In each of the colors of its filter
        cost = cost.min(self.room + 1) * draws;
        if masked
            && let Some(Some(mask)) = d.slots[MASK]
            && cost <= self.room
            && !self.reusing.contains(&mask)
            && !self.drawing.contains(&mask)
        {
            self.reusing.insert(mask);
            cost += self.apart_cost(mask, REGION_COST, 0, depth + 1);
            self.reusing.remove(&mask);
        }
        cost.min(self.room + 1)
    }
}

fn svg_numbers(text: &str) -> i64 {
    let b = text.as_bytes();
    let digit = |i: usize| i < b.len() && b[i].is_ascii_digit();
    let (mut n, mut i) = (0, 0);
    while i < b.len() {
        if !digit(i) && !(b[i] == b'.' && digit(i + 1)) {
            i += 1;
            continue;
        }
        n += 1;
        while digit(i) {
            i += 1;
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while digit(i) {
                i += 1;
            }
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            let mut j = i + 1;
            if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                j += 1;
            }
            if digit(j) {
                i = j;
                while digit(i) {
                    i += 1;
                }
            }
        }
    }
    n
}
