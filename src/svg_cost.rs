//! What an SVG costs to draw, as the limits count it: 20 an element, and a number of a path or its points, an
//! element a <use> names counted again, a marker again for each vertex it is
//! drawn at, a clip path's elements and numbers again for each element
//! it clips, a mask again for each element it masks, whose numbers are read
//! again for its bounding box, a form and the stops of its gradient for a
//! stroke or a text of a gradient, a form for a group with an opacity, and
//! what the rules of the style sheet for an element take to find and to apply;
//! an SVG that cannot be read costs nothing here, and is refused where it is
//! drawn, but one past the limits of the style sheet is past the room.

use crate::strings::trim_space;
use crate::svg_image::{
    attribute, is_gradient, parse_svg_declarations, parse_svg_opacity, parse_svg_paint, svg_href, svg_url_id,
};
use crate::svg_style::StyleSheet;
use crate::xml_parser::{NodeId, XmlDoc, decode_xml, parse_xml_skipping_doctype};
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
const TEXTS: [&str; 3] = ["text", "tspan", "a"];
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
/// The comparisons of the parts of selectors with elements, and the
/// declarations applied to them, that cost 1
const STYLE_WORK: i64 = 10;
/// How often the rules for a stop are found: for the mean color of its
/// gradient, for the gradient and as an element
const STOP_READS: i64 = 3;
/// The gradients the href of a gradient is followed to, as the engine does
const HREFS: usize = 10;

/// The cost of the SVG, past the room room + 1
pub fn svg_cost(bytes: &[u8], room: i64) -> i64 {
    let Ok(text) = decode_xml(bytes) else { return 0 };
    let Ok(doc) = parse_xml_skipping_doctype(&text) else { return 0 };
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
        drawing: HashSet::new(),
        reusing: HashSet::new(),
    };
    c.collect(doc.root);
    let cost = c.of(doc.root, Within::default(), &Default::default(), false, 1);
    if c.past { room + 1 } else { cost }
}

/// What an element declares: of each slot the element it names, or that it
/// names none, or None for a slot it does not set; whether it has an opacity
/// other than 1, and what the rules for it cost
#[derive(Clone, Default)]
struct Declared {
    slots: [Option<Option<NodeId>>; SLOTS],
    fades: bool,
    styling: i64,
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
}

/// The elements by their ids, the rules of the style sheets, and whether they
/// are past their limits, what each element declares and its own cost,
/// each clip path's, the elements being drawn and those drawn again, as the
/// engine's reader keeps them, and what is left of the limit
struct Cost<'a> {
    doc: &'a XmlDoc,
    room: i64,
    ids: HashMap<&'a str, NodeId>,
    rules: StyleSheet<'a>,
    past: bool,
    decls: Vec<Option<Rc<Declared>>>,
    own: Vec<Option<(i64, i64)>>,
    clips: Vec<Option<(i64, i64)>>,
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
            if name == "d" || name == "points" {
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
        if let Some(d) = &self.decls[node] {
            return d.clone();
        }
        let mut d = Declared::default();
        let n = &self.doc.nodes[node];
        let mut style = None;
        for (name, value) in &n.attributes {
            if name.contains(':') {
                continue;
            }
            self.declare(&mut d, name, value);
            if name == "style" && style.is_none() {
                style = Some(value.as_str());
            }
        }
        let work = self.rules.work();
        let rules = self.rules.for_element(node).unwrap_or_else(|_| {
            self.past = true;
            Vec::new()
        });
        d.styling = (self.rules.work() - work) / STYLE_WORK;
        if n.local_name() == "stop" {
            d.styling *= STOP_READS;
        }
        for (property, value) in rules.iter().flat_map(|declarations| declarations.iter()) {
            self.declare(&mut d, property, value);
        }
        for (property, value) in parse_svg_declarations(style.unwrap_or("")) {
            self.declare(&mut d, &property, &value);
        }
        let d = Rc::new(d);
        self.decls[node] = Some(d.clone());
        d
    }

    /// The slots of the property: the element it names; what is no paint is
    /// left out, as the engine leaves it out
    fn declare(&self, d: &mut Declared, name: &str, value: &str) {
        let value = trim_space(value);
        if value == "inherit" {
            return;
        }
        if name == "opacity" {
            if let Some(opacity) = parse_svg_opacity(value) {
                d.fades = opacity != 1.0;
            }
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
                    CLIP => {
                        n.local_name() == "clipPath"
                            && trim_space(attribute(&n.attributes, "clipPathUnits").unwrap_or(""))
                                != "objectBoundingBox"
                    }
                    MASK => n.local_name() == "mask",
                    FILL | STROKE => is_gradient(n),
                    _ => n.local_name() == "marker",
                };
                if !named {
                    target = None;
                }
            }
            if target.is_none()
                && (slot == FILL || slot == STROKE)
                && !matches!(parse_svg_paint(&HashMap::new(), value), Ok(Some(_)))
            {
                continue;
            }
            d.slots[slot] = Some(target);
        }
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

    /// The cost of what the mask draws, for an element it masks: inside its
    /// region, and of what the elements it is in give it
    fn mask_cost(&mut self, mask: NodeId, depth: usize) -> i64 {
        let mut elements = self.rules.with_ancestors(mask);
        elements.pop(); // The mask itself
        let mut inherited = Inherited::default();
        let mut cost = elements.len() as i64;
        for &e in &elements {
            let d = self.decls_of(e);
            inherited = inherit(&inherited, &d);
            cost += d.styling;
        }
        let within = Within { clip: REGION_COST, ..Within::default() };
        cost + self.of(mask, within, &inherited, true, depth)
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
        // A mask is itself neither clipped nor masked
        let masked = !hidden && name != "mask" && matches!(d.slots[MASK], Some(Some(_)));
        if masked {
            within.masks += 1;
        }
        if !hidden {
            if name != "mask" {
                if let Some(Some(clip_path)) = d.slots[CLIP] {
                    let (c, styling) = self.clip_cost(clip_path);
                    cost += c + styling;
                    within.clip = (within.clip + c).min(self.room + 1);
                }
                // One shape or text is faded with no form
                let marked = MARKED.contains(&name) && inherited[..FILL].iter().any(Option::is_some);
                if d.fades && (marked || !SHAPES.contains(&name) && name != "text" && name != "tspan") {
                    cost += GROUP_COST;
                }
            }
            if SHAPES.contains(&name) {
                cost += within.clip + self.gradient_cost(inherited[STROKE]);
                cost += within.masks * (1 + own.0 + own.1);
            }
            if TEXTS.contains(&name) {
                // Its runs: at most one more than the elements in it
                cost += (1 + n.children.len() as i64) * self.gradient_cost(inherited[FILL]);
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
        if masked
            && let Some(Some(mask)) = d.slots[MASK]
            && cost <= self.room
            && !self.reusing.contains(&mask)
            && !self.drawing.contains(&mask)
        {
            self.reusing.insert(mask);
            cost += self.mask_cost(mask, depth + 1);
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
