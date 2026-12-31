//! What an element of an SVG draws with: its properties, those it inherits,
//! and their values read as an SVG and CSS write them.

use crate::color_names::color_of;
use crate::font::f;
use crate::strings::{fields, trim_space};
use crate::svg_blend::blend_mode;
use crate::svg_gradient::{Gradient, fraction};
use crate::svg_image::{Choice, Clip, parse_length, viewport_length};
use crate::svg_path_data::{PathOp, is_svg_space, parse_go_float, svg_points};
use crate::svg_pattern::Pattern;
use crate::svg_style::SvgVariables;
use crate::svg_text_path::Curve;
use crate::trig;
use crate::xml_parser::NodeId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

pub const NONE: i64 = -1;
pub(crate) const BLACK: i64 = 0;
pub(crate) const MITER: i64 = 0;
/// The stroke-miterlimit of SVG unless given; that of a PDF is 10
pub const SVG_MITER_LIMIT: f64 = 4.0;

/// The lines of a text-decoration
pub(crate) const UNDERLINE: u8 = 1;
pub(crate) const OVERLINE: u8 = 2;
pub(crate) const LINE_THROUGH: u8 = 4;

/// Where the line of a text is, of its dominant-baseline
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Baseline {
    Alphabetic,
    Middle,
    Central,
    Hanging,
    Bottom,
    Top,
    Mathematical,
}

/// The matrices of transforms are [a b c d e f], which take x, y to
/// a*x + c*y + e, b*x + d*y + f, as SVG writes them
pub type Matrix = [f64; 6];
pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The lines of the text-decoration of an element, and the paint they have
#[derive(Clone, Debug)]
pub(crate) struct TextLine {
    pub(crate) kinds: u8,
    pub(crate) fill: i64,
    pub(crate) alpha: f64,
    /// Whether it is painted as the text of the element is, and not in a color
    pub(crate) own: bool,
}

/// What an element of an SVG file draws with: the properties it inherits from
/// its parent, changed by its own attributes, the rules of the style sheet for
/// its classes and its style attribute, in that order, and the transform from
/// its user space to that of the svg element
#[derive(Clone)]
pub(crate) struct State {
    pub(crate) fill: i64, // NONE is none
    pub(crate) stroke: i64,
    /// currentColor: the color property, as it is where it is used
    pub(crate) fill_current: bool,
    pub(crate) stroke_current: bool,
    pub(crate) color: i64,
    /// The alpha of the fill color, as #f008 or rgba() has one
    pub(crate) fill_alpha: f64,
    pub(crate) stroke_alpha: f64,
    pub(crate) color_alpha: f64,
    /// In the user space of the element
    pub(crate) stroke_width: f64,
    pub(crate) even_odd: bool,
    pub(crate) clip_even_odd: bool,
    pub(crate) line_cap: i64,
    pub(crate) line_join: i64,
    pub(crate) miter_limit: f64,
    pub(crate) fill_opacity: f64,
    pub(crate) stroke_opacity: f64,
    /// The opacities of the element and its ancestors, multiplied
    pub(crate) opacity: f64,
    /// The opacity of the element itself, not inherited
    pub(crate) own_opacity: f64,
    pub(crate) matrix: Matrix,
    /// The width and the height of the viewport, in user units
    pub(crate) viewport: [f64; 2],
    /// In <defs> and the like, or under display="none": not drawn
    pub(crate) hidden: bool,
    /// display="none", of the element itself, not inherited
    pub(crate) undisplayed: bool,
    /// vector-effect="non-scaling-stroke", not inherited
    pub(crate) non_scaling: bool,
    /// Of what is in a marker or a use: the element it is drawn for, or None
    pub(crate) context: Option<Rc<SvgContext>>,
    /// Whose bounding box the gradient or the pattern of the fill is in, or None
    pub(crate) fill_context: Option<Rc<SvgContext>>,
    pub(crate) stroke_context: Option<Rc<SvgContext>>,
    /// visibility: not painted, but its children may be
    pub(crate) invisible: bool,
    /// stroke-dasharray, in the user space; None is a solid line
    pub(crate) dash_array: Option<Rc<[f64]>>,
    pub(crate) dash_offset: f64,
    /// paint-order: the stroke drawn before the fill
    pub(crate) stroke_first: bool,
    /// How many of the fill and the stroke are drawn after the markers
    pub(crate) markers_at: i64,
    /// image-rendering, of a picture whose pixels stay squares
    pub(crate) pixelated: bool,
    /// color-interpolation="linearRGB", of a gradient or a mask
    pub(crate) linear: bool,
    pub(crate) font_size: f64,
    pub(crate) font_weight: f64,
    /// The size and the weight of the parent, which em, %, bolder and lighter
    /// are relative to, whatever the element gave before them
    pub(crate) parent_font_size: f64,
    pub(crate) parent_font_weight: f64,
    pub(crate) italic: bool,
    /// The family of the bundled fonts its names stand for
    pub(crate) font_family: usize,
    pub(crate) letter_spacing: f64,
    pub(crate) word_spacing: f64,
    /// xml:space="preserve", or a white-space of pre
    pub(crate) keeps_spaces: bool,
    /// The baseline-shifts of a tspan and of those around it, upwards
    pub(crate) shift: f64,
    pub(crate) own_shift: f64,
    /// The text-decoration of the element itself, not inherited
    pub(crate) decoration: u8,
    /// The text-decorations of the element and those around it
    pub(crate) lines: Rc<Vec<TextLine>>,
    /// 0 start, 1 middle, 2 end
    pub(crate) text_anchor: i64,
    pub(crate) baseline: Baseline,
    /// The ids of the markers, inherited; "" for none
    pub(crate) marker_start: Rc<str>,
    pub(crate) marker_mid: Rc<str>,
    pub(crate) marker_end: Rc<str>,
    /// The id of the clip path of the element itself, not inherited
    pub(crate) clip_path: String,
    /// The id of its mask, not inherited
    pub(crate) mask: String,
    /// Its filter, as written, not inherited; "" for none
    pub(crate) filter: String,
    /// The mix-blend-mode and the isolation of the element itself, not
    /// inherited
    pub(crate) blend: String,
    pub(crate) isolation: String,
    /// mask-type="alpha", of a mask element, not inherited
    pub(crate) mask_alpha: bool,
    /// Of the element itself, not inherited
    pub(crate) transform: Matrix,
    /// transform-origin, as written, not inherited
    pub(crate) origin: String,
    /// Which is in the bounding box of the shape
    pub(crate) origin_in_box: bool,
    /// The first one, not inherited
    pub(crate) mask_mode: String,
    /// Of the svg element of the file
    pub(crate) background: i64,
    pub(crate) background_alpha: f64,
    /// The variables of CSS it has or inherits, or None
    pub(crate) variables: Option<Rc<SvgVariables>>,
    /// The overflow of the element, not inherited unless it says inherit; ""
    /// unless given
    pub(crate) overflow: String,
    /// The clip paths of the element and of its ancestors
    pub(crate) clips: Vec<Clip>,
    /// The children of the switches it is in, and its tests of systemLanguage
    pub(crate) choices: Vec<Choice>,
    /// The colors of the gradients, by id, shared by every state
    pub(crate) paints: Rc<HashMap<String, i64>>,
    /// The gradients, by id, shared by every state, and those the fill and
    /// the stroke are, or None
    pub(crate) gradients: Rc<HashMap<String, Rc<Gradient>>>,
    pub(crate) fill_gradient: Option<Rc<Gradient>>,
    pub(crate) stroke_gradient: Option<Rc<Gradient>>,
    /// The same of the patterns; the paint is the color after the url, if any
    pub(crate) patterns: Rc<HashMap<String, Rc<Pattern>>>,
    pub(crate) fill_pattern: Option<Rc<Pattern>>,
    pub(crate) stroke_pattern: Option<Rc<Pattern>>,
}

/// What a marker or a use is drawn for: the element whose fill and stroke are
/// the context-fill and the context-stroke of what is in it
pub(crate) struct SvgContext {
    pub(crate) state: Rc<State>,
    /// Its bounding box, in its user space, or None when it is not known
    pub(crate) bx: RefCell<Option<Vec<PathOp>>>,
    /// The element a use names, until its box is
    pub(crate) uses: Cell<Option<NodeId>>,
}

impl SvgContext {
    pub(crate) fn new(state: Rc<State>, bx: Option<Vec<PathOp>>, uses: Option<NodeId>) -> SvgContext {
        SvgContext { state, bx: RefCell::new(bx), uses: Cell::new(uses) }
    }
}

/// The state of the svg element before its attributes: an SVG fills black,
/// strokes nothing, and a stroke is one unit wide
pub(crate) fn new_state() -> State {
    State {
        fill: BLACK,
        stroke: NONE,
        fill_current: false,
        stroke_current: false,
        color: BLACK,
        fill_alpha: 1.0,
        stroke_alpha: 1.0,
        color_alpha: 1.0,
        stroke_width: 1.0,
        even_odd: false,
        clip_even_odd: false,
        line_cap: 0,
        line_join: MITER,
        miter_limit: SVG_MITER_LIMIT,
        fill_opacity: 1.0,
        stroke_opacity: 1.0,
        opacity: 1.0,
        own_opacity: 1.0,
        matrix: IDENTITY,
        viewport: [0.0, 0.0],
        hidden: false,
        undisplayed: false,
        non_scaling: false,
        context: None,
        fill_context: None,
        stroke_context: None,
        invisible: false,
        dash_array: None,
        dash_offset: 0.0,
        stroke_first: false,
        markers_at: 0,
        pixelated: false,
        linear: false,
        font_size: 16.0,
        font_weight: 400.0,
        parent_font_size: 0.0,
        parent_font_weight: 0.0,
        italic: false,
        font_family: BUNDLED_SANS,
        letter_spacing: 0.0,
        word_spacing: 0.0,
        keeps_spaces: false,
        shift: 0.0,
        own_shift: 0.0,
        decoration: 0,
        lines: Rc::default(),
        text_anchor: 0,
        baseline: Baseline::Alphabetic,
        marker_start: "".into(),
        marker_mid: "".into(),
        marker_end: "".into(),
        clip_path: String::new(),
        mask: String::new(),
        filter: String::new(),
        blend: String::new(),
        isolation: String::new(),
        mask_alpha: false,
        transform: IDENTITY,
        origin: String::new(),
        origin_in_box: false,
        mask_mode: String::new(),
        background: 0,
        background_alpha: 0.0,
        variables: None,
        overflow: String::new(),
        clips: Vec::new(),
        choices: Vec::new(),
        paints: Rc::default(),
        gradients: Rc::default(),
        fill_gradient: None,
        stroke_gradient: None,
        patterns: Rc::default(),
        fill_pattern: None,
        stroke_pattern: None,
    }
}

pub const BUNDLED_SANS: usize = 0;
pub const BUNDLED_SERIF: usize = 1;
pub const BUNDLED_MONO: usize = 2;

const BUNDLED_FONT_NAMES: [&[&str]; 3] = [
    &[
        "sans-serif", "helvetica", "arial", "system-ui", "-apple-system", "blinkmacsystemfont", "segoe ui", "roboto",
        "verdana", "tahoma", "trebuchet ms", "open sans", "noto sans", "liberation sans", "dejavu sans",
        "ibm plex sans", "inter",
    ],
    &[
        "serif", "times", "times new roman", "georgia", "garamond", "cambria", "palatino", "book antiqua",
        "liberation serif", "dejavu serif", "noto serif", "source serif 4", "source serif pro", "ibm plex serif",
    ],
    &[
        "monospace", "courier", "courier new", "consolas", "menlo", "monaco", "ui-monospace", "sfmono-regular",
        "lucida console", "liberation mono", "dejavu sans mono", "jetbrains mono", "ibm plex mono", "source code pro",
        "cascadia mono", "cascadia code",
    ],
];

fn bundled_family_of(font_family: &str) -> usize {
    for part in font_family.split(',') {
        let mut name = lower_each(trim_space(part));
        let b = name.as_bytes();
        if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] {
            name = trim_space(&name[1..name.len() - 1]).to_string();
        }
        for (family, names) in BUNDLED_FONT_NAMES.iter().enumerate() {
            if names.contains(&name.as_str()) {
                return family;
            }
        }
    }
    BUNDLED_SANS
}

/// Each character lower-cased by itself, as strings.ToLower
pub(crate) fn lower_each(text: &str) -> String {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// How long the value of a property may be, in bytes. A longer one is left out,
/// as it is read again for each element that has it: a rule with a fill of 1 MB
/// and 20,000 elements took 22 s
pub(crate) const MAX_SVG_PROPERTY: usize = 4096;

/// A declaration of a style attribute or of a rule
#[derive(Clone, Debug)]
pub(crate) struct Declaration {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) important: bool,
}

/// The declarations of a style attribute or of a rule, name: value; each, but
/// for those too long. The names of properties are in any case, and those of
/// variables, which start with --, as they are written.
pub(crate) fn parse_svg_declarations(text: &str) -> Vec<Rc<Declaration>> {
    let mut declarations = Vec::new();
    for declaration in without_comments(text).split(';') {
        let Some((name, value)) = declaration.split_once(':') else { continue };
        let name = trim_space(name);
        let name = if name.starts_with("--") { name.to_string() } else { lower_each(name) };
        let mut value = trim_space(value);
        let mut important = false;
        if let Some(mark) = value.rfind('!')
            && trim_space(&value[mark + 1..]).eq_ignore_ascii_case("important")
        {
            value = trim_space(&value[..mark]);
            important = true;
        }
        if !name.is_empty() && !value.is_empty() && value.len() <= MAX_SVG_PROPERTY {
            declarations.push(Rc::new(Declaration { name, value: value.to_string(), important }));
        }
    }
    declarations
}

/// The text of CSS without its comments, a space for each. One that is not
/// closed runs to the end of the text.
pub(crate) fn without_comments(mut text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("/*") {
        return text.into();
    }
    let mut uncommented = String::new();
    while let Some(start) = text.find("/*") {
        uncommented += &text[..start];
        let Some(end) = text[start + 2..].find("*/") else { return uncommented.into() };
        uncommented.push(' ');
        text = &text[start + 2 + end + 2..];
    }
    uncommented += text;
    uncommented.into()
}

/// Sets a property of the state, of a presentation attribute, a rule or a style
/// attribute. Properties that PDFjet does not draw, and values it cannot read,
/// are left as they are inherited.
pub(crate) fn set_property(state: &mut State, name: &str, value: &str) {
    let value = trim_space(value);
    if value.len() > MAX_SVG_PROPERTY {
        return;
    }
    if name == "overflow" {
        state.overflow = lower_each(value); // Read by element_state, inherit too
        return;
    }
    // Read by element_state, inherit too, and a value that is none is left out
    if name == "mix-blend-mode" {
        let value = lower_each(value);
        if value == "inherit" || blend_mode(&value).is_some() {
            state.blend = value;
        }
        return;
    }
    if name == "isolation" {
        state.isolation = lower_each(value);
        return;
    }
    if value == "inherit" {
        // The parent's value, not one the element gave before. The other
        // properties keep what they are.
        if name == "font-size" {
            state.font_size = state.parent_font_size;
        } else if name == "font-weight" {
            state.font_weight = state.parent_font_weight;
        }
        return;
    }
    match name {
        "fill" | "stroke" => {
            if value == "context-fill" || value == "context-stroke" {
                state.take_paint(name == "stroke", value == "context-stroke");
                return;
            }
            let Some((paint, alpha, current)) = parse_svg_paint(&state.paints, value) else { return };
            let (mut gradient, mut pattern) = (None, None);
            if is_url(value) {
                let id = svg_url_id(value);
                gradient = state.gradients.get(&id).cloned();
                pattern = state.patterns.get(&id).cloned();
            }
            if name == "fill" {
                state.fill_context = None;
                (state.fill, state.fill_alpha, state.fill_current) = (paint, alpha, current);
                (state.fill_gradient, state.fill_pattern) = (gradient, pattern);
            } else {
                state.stroke_context = None;
                (state.stroke, state.stroke_alpha, state.stroke_current) = (paint, alpha, current);
                (state.stroke_gradient, state.stroke_pattern) = (gradient, pattern);
            }
        }
        "color" => {
            if let Some(color) = parse_svg_color(value) {
                (state.color, state.color_alpha) = color;
            }
        }
        "stroke-width" => {
            if let Some(width) = state.length(value, state.diagonal()).filter(|&w| w >= 0.0) {
                state.stroke_width = f(width);
            }
        }
        "fill-rule" => state.even_odd = value == "evenodd" || value != "nonzero" && state.even_odd,
        "clip-rule" => state.clip_even_odd = value == "evenodd" || value != "nonzero" && state.clip_even_odd,
        "stroke-linecap" => match value {
            "butt" => state.line_cap = 0,
            "round" => state.line_cap = 1,
            "square" => state.line_cap = 2,
            _ => {}
        },
        "stroke-linejoin" => match value {
            "miter" | "miter-clip" | "arcs" => state.line_join = MITER,
            "round" => state.line_join = 1,
            "bevel" => state.line_join = 2,
            _ => {}
        },
        "stroke-miterlimit" => {
            // Below 1 is an error in SVG, and a PDF has to be able to hold it
            if let Some(limit) = parse_go_float(value, true).filter(|&l| l >= 1.0 && is_writable(l)) {
                state.miter_limit = limit;
            }
        }
        "opacity" | "fill-opacity" | "stroke-opacity" => {
            let Some(alpha) = parse_svg_opacity(value) else { return };
            match name {
                "opacity" => state.own_opacity = alpha,
                "fill-opacity" => state.fill_opacity = alpha,
                _ => state.stroke_opacity = alpha,
            }
        }
        "display" => state.undisplayed = value == "none",
        "visibility" => match value {
            "hidden" | "collapse" => state.invisible = true,
            "visible" => state.invisible = false,
            _ => {}
        },
        "stroke-dasharray" => state.dash_array = state.parse_dash_array(value),
        "stroke-dashoffset" => {
            if let Some(offset) = state.length(value, state.diagonal()) {
                state.dash_offset = f(offset);
            }
        }
        "paint-order" => set_paint_order(state, value),
        "image-rendering" => state.pixelated = matches!(value, "pixelated" | "crisp-edges" | "optimizeSpeed"),
        "color-interpolation" => state.linear = value == "linearRGB",
        "background" | "background-color" => {
            if let Some(color) = parse_svg_color(value) {
                (state.background, state.background_alpha) = color;
            }
        }
        "mask-mode" => {
            let modes: Vec<&str> = value.split(',').map(trim_space).collect();
            if modes.iter().all(|mode| matches!(*mode, "alpha" | "luminance" | "match-source")) {
                state.mask_mode = modes[0].to_string();
            }
        }
        "font-size" => {
            if let Some(size) = parse_svg_font_size(value, state.parent_font_size) {
                state.font_size = size;
            }
        }
        "font-weight" => {
            if let Some(weight) = parse_svg_font_weight(value, state.parent_font_weight) {
                state.font_weight = weight;
            }
        }
        "font-style" => {
            if value == "italic" || value.starts_with("oblique") {
                state.italic = true;
            } else if value == "normal" {
                state.italic = false;
            }
        }
        "font-family" => state.font_family = bundled_family_of(value),
        "font" => set_font(state, value),
        "text-anchor" => match value {
            "start" => state.text_anchor = 0,
            "middle" => state.text_anchor = 1,
            "end" => state.text_anchor = 2,
            _ => {}
        },
        "letter-spacing" | "word-spacing" => {
            let normal = (value == "normal").then_some(0.0);
            let Some(spacing) = normal.or_else(|| state.length(value, state.font_size)) else { return };
            if name == "letter-spacing" {
                state.letter_spacing = spacing;
            } else {
                state.word_spacing = spacing;
            }
        }
        "xml:space" => state.keeps_spaces = value == "preserve",
        "white-space" => match value {
            "pre" | "pre-wrap" | "break-spaces" | "preserve" => state.keeps_spaces = true,
            "normal" | "nowrap" | "pre-line" | "collapse" => state.keeps_spaces = false,
            _ => {}
        },
        "baseline-shift" => match value {
            "baseline" => state.own_shift = 0.0,
            "sub" => state.own_shift = -0.2 * state.parent_font_size,
            "super" => state.own_shift = 0.33 * state.parent_font_size,
            _ => {
                if let Some(shift) = state.length(value, state.font_size) {
                    state.own_shift = shift;
                }
            }
        },
        "text-decoration" | "text-decoration-line" => {
            let kind = |field: &str| match field {
                "underline" => UNDERLINE,
                "overline" => OVERLINE,
                "line-through" => LINE_THROUGH,
                _ => 0,
            };
            state.decoration = fields(value).into_iter().fold(0, |kinds, field| kinds | kind(field));
        }
        "dominant-baseline" | "alignment-baseline" => {
            state.baseline = match value {
                "middle" => Baseline::Middle,
                "central" => Baseline::Central,
                "hanging" => Baseline::Hanging,
                "auto" | "alphabetic" | "baseline" => Baseline::Alphabetic,
                "ideographic" | "text-after-edge" | "after-edge" | "text-bottom" => Baseline::Bottom,
                "text-before-edge" | "before-edge" | "text-top" => Baseline::Top,
                "mathematical" => Baseline::Mathematical,
                _ => return,
            }
        }
        "marker-start" => state.marker_start = svg_url_id(value).into(),
        "marker-mid" => state.marker_mid = svg_url_id(value).into(),
        "marker-end" => state.marker_end = svg_url_id(value).into(),
        "marker" => {
            state.marker_start = svg_url_id(value).into();
            state.marker_mid = state.marker_start.clone();
            state.marker_end = state.marker_start.clone();
        }
        "clip-path" => state.clip_path = svg_url_id(value),
        "mask" => state.mask = svg_url_id(value),
        "filter" => state.filter = if value == "none" { String::new() } else { value.into() },
        "transform" => {
            // One it cannot read is none
            if let Some(matrix) = parse_svg_transform(value, Some(&state.viewport)) {
                state.transform = matrix;
            } else if value == "none" {
                state.transform = IDENTITY;
            }
        }
        "vector-effect" => state.non_scaling = value == "non-scaling-stroke",
        "transform-origin" => state.origin = value.into(),
        "transform-box" => state.origin_in_box = value == "fill-box",
        "mask-type" => state.mask_alpha = value == "alpha",
        _ => {}
    }
}

fn set_paint_order(state: &mut State, value: &str) {
    let mut order = fields(value);
    for (i, name) in order.iter().enumerate() {
        let known = matches!(*name, "fill" | "stroke" | "markers") || *name == "normal" && order.len() == 1;
        if !known || order[..i].contains(name) {
            return; // An error
        }
    }
    // Those that are not named come after the others, in the usual order
    for name in ["fill", "stroke", "markers"] {
        if !order.contains(&name) {
            order.push(name);
        }
    }
    order.retain(|name| *name != "normal");
    let index = |name: &str| order.iter().position(|of| *of == name).unwrap_or(0) as i64;
    state.stroke_first = index("stroke") < index("fill");
    state.markers_at = 2 - index("markers");
}

impl State {
    /// Makes the fill or the stroke that of the path that has the marker the
    /// element is in, or none
    fn take_paint(&mut self, stroke: bool, from_stroke: bool) {
        // The gradient or the pattern is in the bounding box of the same element
        let mut bx = self.context.clone();
        let (mut paint, mut alpha, mut gradient, mut pattern) = (NONE, 1.0, None, None);
        if let Some(context) = &self.context {
            let from = &context.state;
            let (own, current) = if from_stroke {
                (paint, alpha) = (from.stroke, from.stroke_alpha);
                (gradient, pattern) = (from.stroke_gradient.clone(), from.stroke_pattern.clone());
                (&from.stroke_context, from.stroke_current)
            } else {
                (paint, alpha) = (from.fill, from.fill_alpha);
                (gradient, pattern) = (from.fill_gradient.clone(), from.fill_pattern.clone());
                (&from.fill_context, from.fill_current)
            };
            if own.is_some() {
                bx = own.clone();
            }
            if current {
                (paint, alpha, gradient, pattern) = (from.color, from.color_alpha, None, None);
            }
        }
        if stroke {
            (self.stroke, self.stroke_alpha, self.stroke_current) = (paint, alpha, false);
            (self.stroke_gradient, self.stroke_pattern, self.stroke_context) = (gradient, pattern, bx);
        } else {
            (self.fill, self.fill_alpha, self.fill_current) = (paint, alpha, false);
            (self.fill_gradient, self.fill_pattern, self.fill_context) = (gradient, pattern, bx);
        }
    }

    /// Makes the property what it is in the other state, and returns false for
    /// one that is not inherited, or not one of a state
    pub(crate) fn copy_property(&mut self, from: &State, name: &str) -> bool {
        match name {
            "fill" => {
                (self.fill, self.fill_alpha, self.fill_current) = (from.fill, from.fill_alpha, from.fill_current);
                (self.fill_gradient, self.fill_pattern) = (from.fill_gradient.clone(), from.fill_pattern.clone());
                self.fill_context = from.fill_context.clone();
            }
            "stroke" => {
                (self.stroke, self.stroke_alpha) = (from.stroke, from.stroke_alpha);
                self.stroke_current = from.stroke_current;
                self.stroke_gradient = from.stroke_gradient.clone();
                self.stroke_pattern = from.stroke_pattern.clone();
                self.stroke_context = from.stroke_context.clone();
            }
            "color" => (self.color, self.color_alpha) = (from.color, from.color_alpha),
            "stroke-width" => self.stroke_width = from.stroke_width,
            "fill-rule" => self.even_odd = from.even_odd,
            "clip-rule" => self.clip_even_odd = from.clip_even_odd,
            "stroke-linecap" => self.line_cap = from.line_cap,
            "stroke-linejoin" => self.line_join = from.line_join,
            "baseline-shift" => self.own_shift = from.own_shift,
            "image-rendering" => self.pixelated = from.pixelated,
            "color-interpolation" => self.linear = from.linear,
            "paint-order" => (self.stroke_first, self.markers_at) = (from.stroke_first, from.markers_at),
            "stroke-miterlimit" => self.miter_limit = from.miter_limit,
            "fill-opacity" => self.fill_opacity = from.fill_opacity,
            "stroke-opacity" => self.stroke_opacity = from.stroke_opacity,
            "visibility" => self.invisible = from.invisible,
            "stroke-dasharray" => self.dash_array = from.dash_array.clone(),
            "stroke-dashoffset" => self.dash_offset = from.dash_offset,
            "font-size" => self.font_size = from.font_size,
            "font-weight" => self.font_weight = from.font_weight,
            "font-style" => self.italic = from.italic,
            "font-family" => self.font_family = from.font_family,
            "text-anchor" => self.text_anchor = from.text_anchor,
            "letter-spacing" => self.letter_spacing = from.letter_spacing,
            "word-spacing" => self.word_spacing = from.word_spacing,
            "marker-start" => self.marker_start = from.marker_start.clone(),
            "marker-mid" => self.marker_mid = from.marker_mid.clone(),
            "marker-end" => self.marker_end = from.marker_end.clone(),
            "opacity" => self.own_opacity = from.own_opacity,
            _ => return false,
        }
        true
    }

    /// Makes the dashes those of a path whose length is the pathLength it is
    /// given
    pub(crate) fn fit_dashes(&mut self, operations: &[PathOp], path_length: &str) {
        let Some(given) = parse_svg_length(path_length) else { return };
        if given == 0.0 {
            self.dash_array = None; // The dashes are without end
            return;
        }
        let Some(curve) = Curve::new(operations).filter(|_| given > 0.0) else { return };
        let scale = f(curve.length / given);
        self.dash_array = self.dash_array.as_ref().map(|dashes| dashes.iter().map(|&d| f(d * scale)).collect());
        self.dash_offset = f(self.dash_offset * scale);
    }

    /// Whether what the element draws outside its viewport is cut off: hidden
    /// and scroll are, as a page has no scrolling
    pub(crate) fn clips_overflow(&self) -> bool {
        self.overflow != "visible" && self.overflow != "auto"
    }

    /// The alpha the fill is drawn with: its opacities and the alpha of its
    /// color
    pub(crate) fn drawn_fill_alpha(&self) -> f64 {
        let alpha = if self.fill_current { self.color_alpha } else { self.fill_alpha };
        f(f(self.fill_opacity * self.opacity) * alpha)
    }

    /// The alpha the stroke is drawn with
    pub(crate) fn drawn_stroke_alpha(&self) -> f64 {
        let alpha = if self.stroke_current { self.color_alpha } else { self.stroke_alpha };
        f(f(self.stroke_opacity * self.opacity) * alpha)
    }

    /// A stroke-dasharray: the lengths of the dashes and the gaps, as many again
    /// when they are an odd number. It is None, a solid line, for none, for a
    /// length below zero or one it cannot read, and for lengths that are all
    /// zero.
    fn parse_dash_array(&self, value: &str) -> Option<Rc<[f64]>> {
        if value == "none" {
            return None;
        }
        let mut lengths = Vec::new();
        for field in fields(&value.replace(',', " ")) {
            lengths.push(f(self.length(field, self.diagonal()).filter(|&length| length >= 0.0)?));
        }
        let sum = lengths.iter().fold(0.0, |sum, length| f(sum + length));
        if lengths.is_empty() || sum == 0.0 {
            return None;
        }
        let count = lengths.len();
        let n = if count % 2 != 0 { 2 * count } else { count };
        Some((0..n).map(|i| lengths[i % count]).collect())
    }

    /// A length of the element, in user units: a percentage is of the whole, and
    /// an em, an ex and a rem are of the font size. None for one it cannot read,
    /// or that is not finite as a float32.
    pub(crate) fn length(&self, value: &str, whole: f64) -> Option<f64> {
        svg_length(value, whole, self.font_size)
    }

    /// What a percentage that is neither of a width nor of a height is of: the
    /// diagonal of the viewport over the square root of 2
    pub(crate) fn diagonal(&self) -> f64 {
        let [w, h] = self.viewport;
        (w * w + h * h).sqrt() / std::f64::consts::SQRT_2
    }

    /// viewport_length for the font size of the element
    pub(crate) fn viewport_length(&self, value: &str, whole: f64, given: f64) -> f64 {
        viewport_length(Some(value), whole, given, self.font_size)
    }

    /// The width or the height of the svg element in points, which may be in the
    /// units of its font size too
    pub(crate) fn root_length(&self, value: &str) -> f64 {
        if is_in_font_units(value) {
            return f(self.length(value, 0.0).unwrap_or(0.0));
        }
        parse_length(value)
    }

    /// Whether the value of a property that is an attribute too is one to use for
    /// it: a length that can be read, and auto for the sizes that have it. The
    /// attribute stays for any other, such as a calc(). An svg element in another
    /// has the sizes of its attributes alone, as in a browser, and that of the file
    /// those of its style unless they are of the page around it.
    pub(crate) fn gives_geometry(&self, name: &str, value: &str, is_svg: bool, is_root: bool) -> bool {
        let value = trim_space(value);
        let size = matches!(name, "width" | "height");
        if is_svg && (!is_root || !size || value == "auto" || value.ends_with('%')) {
            return false;
        }
        if value == "auto" {
            return size || matches!(name, "rx" | "ry");
        }
        let may_be_negative = matches!(name, "x" | "y" | "cx" | "cy");
        self.length(value, 100.0).is_some_and(|length| length >= 0.0 || may_be_negative)
    }

    /// The transform of the element around its transform-origin
    pub(crate) fn transformed(&self) -> Matrix {
        if self.origin.is_empty() || self.transform == IDENTITY {
            return self.transform;
        }
        let (x, y) = self.origin_of(&self.origin);
        multiply(&translate(x, y), &multiply(&self.transform, &translate(-x, -y)))
    }

    /// The point of the transform-origin, 0, 0 for one it cannot read: one or
    /// two lengths or percentages of the viewport, or words
    pub(crate) fn origin_of(&self, value: &str) -> (f64, f64) {
        let mut parts = fields(value);
        if parts.is_empty() || parts.len() > 3 {
            return (0.0, 0.0);
        }
        if parts.len() == 1 {
            if parts[0] == "top" || parts[0] == "bottom" {
                parts.insert(0, "center");
            } else {
                parts.push("center");
            }
        }
        if matches!(parts[0], "top" | "bottom") || matches!(parts[1], "left" | "right") {
            parts.swap(0, 1);
        }
        let read = |i: usize| {
            let part = match parts[i] {
                "left" | "top" => "0%",
                "center" => "50%",
                "right" | "bottom" => "100%",
                part => part,
            };
            self.length(part, self.viewport[i])
        };
        match (read(0), read(1)) {
            (Some(x), Some(y)) => (x, y),
            _ => (0.0, 0.0),
        }
    }
}

/// Whether the value starts as url(#id) does
pub(crate) fn is_url(value: &str) -> bool {
    value.len() > 4 && value.as_bytes()[..4].eq_ignore_ascii_case(b"url(")
}

/// The id of a reference, url(#id), with or without quotes, and "" for none or
/// for a value of another kind
pub(crate) fn svg_url_id(value: &str) -> String {
    let value = trim_space(value);
    if !is_url(value) {
        return String::new();
    }
    let Some(end) = value.find(')') else { return String::new() };
    let mut id = trim_space(&value[4..end]);
    let b = id.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] {
        id = trim_space(&id[1..id.len() - 1]);
    }
    if id.len() < 2 || !id.starts_with('#') {
        return String::new();
    }
    id[1..].to_string()
}

/// The font sizes of the keywords, as a browser has them
fn svg_font_size(name: &str) -> Option<f64> {
    Some(match name {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" => 24.0,
        "xx-large" => 32.0,
        "xxx-large" => 48.0,
        _ => return None,
    })
}

/// A font-size: a length, a number of em or a percentage of the font size of
/// the parent, or a keyword; None for a size it cannot read or one below zero
fn parse_svg_font_size(value: &str, parent: f64) -> Option<f64> {
    if let Some(size) = svg_font_size(value) {
        return Some(size);
    }
    let size = match value {
        "larger" => return Some(f(parent * f(1.2))),
        "smaller" => return Some(f(parent / f(1.2))),
        _ => {
            if let Some(number) = value.strip_suffix("rem") {
                f(parse_svg_factor(number)? * 16.0)
            } else if let Some(number) = value.strip_suffix("ex") {
                f(f(parse_svg_factor(number)? * parent) / 2.0)
            } else if let Some(number) = value.strip_suffix("em") {
                f(parse_svg_factor(number)? * parent)
            } else if let Some(number) = value.strip_suffix('%') {
                f(f(parse_svg_factor(number)? * parent) / 100.0)
            } else {
                parse_svg_length(value)?
            }
        }
    };
    (size >= 0.0 && size.is_finite()).then_some(size)
}

fn parse_svg_factor(text: &str) -> Option<f64> {
    parse_go_float(trim_space(text), true).map(f)
}

fn parse_svg_font_weight(value: &str, parent: f64) -> Option<f64> {
    match value {
        "normal" => return Some(400.0),
        "bold" => return Some(700.0),
        "bolder" => {
            return Some(if parent < 350.0 {
                400.0
            } else if parent < 550.0 {
                700.0
            } else {
                900.0
            });
        }
        "lighter" => {
            return Some(if parent < 550.0 {
                100.0
            } else if parent < 750.0 {
                400.0
            } else {
                700.0
            });
        }
        _ => {}
    }
    let w = parse_svg_factor(value)?;
    if !(1.0..=1000.0).contains(&w) {
        return None;
    }
    Some((w + 0.5).floor())
}

fn set_font(state: &mut State, value: &str) {
    let (mut weight, mut italic) = (400.0, false);
    let fs = fields(value);
    for (i, field) in fs.iter().enumerate() {
        let slash = field.find('/');
        let size = slash.map_or(*field, |s| &field[..s]);
        if !size.is_empty()
            && !size.as_bytes()[size.len() - 1].is_ascii_digit()
            && let Some(font_size) = parse_svg_font_size(size, state.parent_font_size)
        {
            state.font_size = font_size;
            state.font_weight = weight;
            state.italic = italic;
            let mut from = i + 1;
            if slash.is_none() && from < fs.len() && fs[from].starts_with('/') {
                from += if fs[from] == "/" { 2 } else { 1 };
            }
            state.font_family = bundled_family_of(&if from < fs.len() { fs[from..].join(" ") } else { String::new() });
            return;
        }
        if *field == "italic" || *field == "oblique" {
            italic = true;
            continue;
        }
        if let Some(w) = parse_svg_font_weight(field, state.parent_font_weight) {
            weight = w;
        }
    }
}

/// A paint: its color, its alpha and whether it is currentColor. A url of a
/// gradient is the mean of its stops; one of anything else is the color after
/// it, or none. None is for a value that leaves the paint as it is inherited.
pub(crate) fn parse_svg_paint(paints: &HashMap<String, i64>, value: &str) -> Option<(i64, f64, bool)> {
    let mut value = value;
    if is_url(value) {
        let end = value.find(')')?;
        let id = svg_url_id(&value[..=end]);
        if let Some(&gradient) = (!id.is_empty()).then(|| paints.get(&id)).flatten() {
            return Some((gradient, 1.0, false));
        }
        value = trim_space(&value[end + 1..]);
        if value.is_empty() {
            value = "none";
        }
    }
    if value.eq_ignore_ascii_case("none") {
        return Some((NONE, 1.0, false));
    }
    if value.eq_ignore_ascii_case("currentcolor") {
        return Some((0, 1.0, true));
    }
    parse_svg_color(value).map(|(color, alpha)| (color, alpha, false))
}

fn parse_hex(hex: &[u8]) -> Option<i64> {
    let digits = hex.strip_prefix(b"+").or_else(|| hex.strip_prefix(b"-")).unwrap_or(hex);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    i64::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()
}

/// A color and its alpha: #rgb, #rgba, #rrggbb, #rrggbbaa, rgb() of three
/// numbers or percentages, hsl(), with an alpha after them in either, or a name;
/// None for a color it does not know
pub(crate) fn parse_svg_color(value: &str) -> Option<(i64, f64)> {
    if let Some(hex) = value.strip_prefix('#') {
        let mut hex = hex.as_bytes().to_vec();
        if hex.len() == 3 || hex.len() == 4 {
            hex = hex.iter().flat_map(|&b| [b, b]).collect();
        }
        if hex.len() != 6 && hex.len() != 8 {
            return None;
        }
        let color = parse_hex(&hex[..6])?;
        let alpha = if hex.len() == 8 { f(parse_hex(&hex[6..])?.max(0) as f64 / 255.0) } else { 1.0 };
        return Some((color, alpha));
    }
    let lower = lower_each(value);
    let hsl = lower.starts_with("hsl(") || lower.starts_with("hsla(");
    if hsl || lower.starts_with("rgb(") || lower.starts_with("rgba(") {
        let (open, end) = (lower.find('(')?, lower.find(')')?);
        if end < open {
            return None;
        }
        let parts: Vec<&str> =
            lower[open + 1..end].split([',', '/', ' ', '\t', '\n', '\r']).filter(|p| !p.is_empty()).collect();
        if parts.len() < 3 {
            return None;
        }
        let alpha = parts.get(3).and_then(|part| parse_svg_opacity(part)).unwrap_or(1.0);
        if hsl {
            return parse_svg_hsl(&parts).map(|rgb| (rgb, alpha));
        }
        let mut rgb: i64 = 0;
        let mut percents = 0;
        for part in &parts[..3] {
            let (number, scale) = match part.strip_suffix('%') {
                Some(number) => (number, 2.55),
                None => (*part, 1.0),
            };
            percents += usize::from(scale != 1.0);
            let number = parse_float64(number).filter(|n| n.is_finite())?;
            rgb = (rgb << 8) | (number * scale).round().clamp(0.0, 255.0) as i64;
        }
        // Not numbers and percentages
        return (percents == 0 || percents == 3).then_some((rgb, alpha));
    }
    color_of(&lower).map(|color| (color, 1.0))
}

/// The color of the hue, the saturation and the lightness of hsl(), by the
/// formula of CSS Color 4
fn parse_svg_hsl(parts: &[&str]) -> Option<i64> {
    let hue = parse_svg_hue(parts[0])?;
    let s = parse_svg_percentage(parts[1])?;
    let l = parse_svg_percentage(parts[2])?;
    let a = s * l.min(1.0 - l);
    let mut rgb = 0i64;
    for n in [0.0, 8.0, 4.0] {
        let k = (n + hue / 30.0) % 12.0;
        let channel = l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        rgb = (rgb << 8) | (channel * 255.0).round().clamp(0.0, 255.0) as i64;
    }
    Some(rgb)
}

/// A hue, in degrees unless it has a unit, from 0 to 360
fn parse_svg_hue(text: &str) -> Option<f64> {
    let hue = parse_svg_angle(text)? % 360.0;
    Some(if hue < 0.0 { hue + 360.0 } else { hue })
}

/// An angle, in degrees unless it has a unit, in degrees
pub(crate) fn parse_svg_angle(text: &str) -> Option<f64> {
    let units = [("deg", 1.0), ("grad", 0.9), ("rad", 57.29577951308232), ("turn", 360.0)];
    let unit = units.iter().find_map(|&(suffix, scale)| Some((text.strip_suffix(suffix)?, scale)));
    let (number, scale) = unit.unwrap_or((text, 1.0));
    Some(parse_float64(number)? * scale).filter(|angle| angle.is_finite()) // Or too large for its unit
}

/// A saturation or a lightness, with or without its percent sign, between 0
/// and 1
fn parse_svg_percentage(text: &str) -> Option<f64> {
    let n = parse_float64(text.strip_suffix('%').unwrap_or(text)).filter(|n| n.is_finite())?;
    Some((n / 100.0).clamp(0.0, 1.0))
}

/// An opacity, a number or a percentage, between 0 and 1
pub(crate) fn parse_svg_opacity(value: &str) -> Option<f64> {
    let (v, scale) = match value.strip_suffix('%') {
        Some(v) => (v, 0.01),
        None => (value, 1.0),
    };
    let n = parse_float64(trim_space(v)).filter(|n| !n.is_nan())?;
    Some(f((n * scale).clamp(0.0, 1.0)))
}

/// The units of a length in an SVG file, in its user units, pixels, of which an
/// inch has 96
fn user_units() -> [(&'static str, f64); 7] {
    [
        ("px", 1.0),
        ("pt", f(96.0 / 72.0)),
        ("pc", 16.0),
        ("in", 96.0),
        ("mm", f(96.0 / 25.4)),
        ("cm", f(96.0 / 2.54)),
        ("Q", f(96.0 / 101.6)),
    ]
}

/// The number of the length, its unit taken off, and the size of its unit, 1
/// for a length without one
pub(crate) fn unit_of<'a>(value: &'a str, units: &[(&str, f64)]) -> (&'a str, f64) {
    let value = trim_space(value);
    let unit = units.iter().find_map(|(suffix, size)| Some((trim_space(value.strip_suffix(suffix)?), *size)));
    unit.unwrap_or((value, 1.0))
}

pub(crate) fn is_writable(v: f64) -> bool {
    v.abs() < 2147483648.0
}

/// A length in user units, with or without a unit; an empty value is 0, as an
/// omitted attribute
pub(crate) fn parse_svg_length(value: &str) -> Option<f64> {
    let (number, scale) = unit_of(value, &user_units());
    let number = if number.is_empty() { 0.0 } else { parse_go_float(number, true)? };
    number.is_finite().then(|| f(number * scale))
}

/// State::length for a font size
pub(crate) fn svg_length(value: &str, whole: f64, font_size: f64) -> Option<f64> {
    let value = trim_space(value);
    let (number, unit) = if let Some(number) = value.strip_suffix('%') {
        (number, whole / 100.0)
    } else if let Some(number) = value.strip_suffix("rem") {
        (number, 16.0)
    } else if let Some(number) = value.strip_suffix("em") {
        (number, font_size)
    } else if let Some(number) = value.strip_suffix("ex") {
        (number, font_size / 2.0)
    } else {
        return parse_svg_length(value).filter(|length| !value.is_empty() && !length.is_infinite());
    };
    let length = parse_float64(trim_space(number))? * unit;
    (length.abs() <= f64::from(f32::MAX)).then_some(length)
}

/// Whether the length is in the units of a font size
pub(crate) fn is_in_font_units(value: &str) -> bool {
    let value = trim_space(value);
    value.ends_with("em") || value.ends_with("ex")
}

/// A coordinate or a size of a shape, 0 for one it cannot read, a percentage
/// among them
pub(crate) fn parse_svg_coordinate(value: Option<&str>) -> f64 {
    parse_svg_length(value.unwrap_or("")).unwrap_or(0.0)
}

pub(crate) fn parse_float64(text: &str) -> Option<f64> {
    parse_go_float(text, false)
}

pub(crate) fn parse_svg_numbers(text: &str) -> Option<Vec<f64>> {
    let mut numbers = Vec::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, numbers: &mut Vec<f64>| -> bool {
        if buf.is_empty() {
            return true;
        }
        let n = parse_go_float(buf, false);
        buf.clear();
        match n {
            Some(n) if n.is_finite() => {
                numbers.push(n);
                true
            }
            _ => false,
        }
    };
    for ch in text.chars() {
        if is_svg_space(ch) || ch == ',' {
            if !flush(&mut buf, &mut numbers) {
                return None;
            }
        } else if ((ch == '-' || ch == '+') && !buf.ends_with(['e', 'E'])) || (ch == '.' && buf.contains('.')) {
            if !flush(&mut buf, &mut numbers) {
                return None;
            }
            buf.push(ch);
        } else {
            buf.push(ch);
        }
    }
    if flush(&mut buf, &mut numbers) { Some(numbers) } else { None }
}

pub fn multiply(m: &Matrix, n: &Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

pub(crate) fn translate(x: f64, y: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

pub fn transform_point(m: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (f(m[0] * x + m[2] * y + m[4]), f(m[1] * x + m[3] * y + m[5]))
}

pub(crate) fn transform_all(m: &Matrix, ops: &mut [PathOp]) {
    if *m == IDENTITY {
        return;
    }
    for op in ops {
        (op.x, op.y) = transform_point(m, op.x, op.y);
        if op.cmd == 'C' {
            (op.x1, op.y1) = transform_point(m, op.x1, op.y1);
            (op.x2, op.y2) = transform_point(m, op.x2, op.y2);
        }
    }
}

pub(crate) fn determinant(m: &Matrix) -> f64 {
    m[0] * m[3] - m[1] * m[2]
}

/// A sine, a cosine or a tangent to 14 decimals: the last bits are not the same in
/// every language and on every computer, and may say whether what a transform
/// makes flat has a size at all
pub(crate) fn steady(value: f64) -> f64 {
    (value * 1e14 + 0.5).floor() / 1e14
}

/// The radians of an angle of a transform
pub(crate) fn radians(degrees: f64) -> f64 {
    (degrees * PI) / 180.0
}

/// The matrix of a transform, the list of its matrix, translate, scale, rotate,
/// skewX and skewY, applied from the last to the first, and those of CSS alone:
/// translateX and Y, scaleX and Y, and skew, lengths in px and the other units
/// or, of the viewport, in percent, and angles in deg, grad, rad and turn. The
/// transform attribute, which is read with no viewport, has numbers alone. None
/// is for a list PDFjet cannot read, which is drawn as if the element had none.
pub(crate) fn parse_svg_transform(text: &str, viewport: Option<&[f64; 2]>) -> Option<Matrix> {
    let mut matrix = IDENTITY;
    let mut rest = trim_space(text);
    let spaces = [' ', '\t', '\r', '\n'];
    while !rest.is_empty() {
        let (open, end) = (rest.find('(')?, rest.find(')')?);
        if end < open {
            return None;
        }
        let name = trim_space(&rest[..open]);
        let args = parse_arguments(name, &rest[open + 1..end], viewport)?;
        rest = rest[end + 1..].trim_start_matches(spaces);
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start_matches(spaces);
            if rest.is_empty() {
                return None;
            }
        }
        let of_css = name.ends_with('Y') && name != "skewY" || matches!(name, "translateX" | "scaleX" | "skew");
        if viewport.is_none() && of_css {
            return None;
        }
        let flat = |angle: f64| angle.abs() % 180.0 == 90.0;
        let tan = |angle: f64| steady(trig::tan(radians(angle)));
        let m = match (name, &args[..]) {
            ("matrix", &[a, b, c, d, e, f]) => [a, b, c, d, e, f],
            ("translate" | "translateX", &[x]) => translate(x, 0.0),
            ("translateY", &[y]) => translate(0.0, y),
            ("translate", &[x, y]) => translate(x, y),
            ("scale", &[s]) => [s, 0.0, 0.0, s, 0.0, 0.0],
            ("scaleX", &[x]) => [x, 0.0, 0.0, 1.0, 0.0, 0.0],
            ("scaleY", &[y]) => [1.0, 0.0, 0.0, y, 0.0, 0.0],
            ("scale", &[x, y]) => [x, 0.0, 0.0, y, 0.0, 0.0],
            ("rotate", &[angle] | &[angle, _, _]) => {
                let (cos, sin) = (steady(trig::cos(radians(angle))), steady(trig::sin(radians(angle))));
                let m = [cos, sin, -sin, cos, 0.0, 0.0];
                if let &[_, x, y] = &args[..] {
                    multiply(&translate(x, y), &multiply(&m, &translate(-x, -y)))
                } else {
                    m
                }
            }
            // A skew of 90 degrees flattens everything: not a transform
            ("skewX" | "skewY" | "skew", &[first, ..]) if flat(first) || flat(args[args.len() - 1]) => return None,
            ("skewX" | "skew", &[x]) => [1.0, 0.0, tan(x), 1.0, 0.0, 0.0],
            ("skewY", &[y]) => [1.0, tan(y), 0.0, 1.0, 0.0, 0.0],
            ("skew", &[x, y]) => [1.0, tan(y), tan(x), 1.0, 0.0, 0.0],
            _ => return None,
        };
        matrix = multiply(&matrix, &m);
    }
    Some(matrix)
}

/// The arguments of a function of a transform: numbers, or, for those of CSS,
/// lengths and angles with their units
fn parse_arguments(name: &str, text: &str, viewport: Option<&[f64; 2]>) -> Option<Vec<f64>> {
    let Some(viewport) = viewport else {
        let (numbers, ok) = svg_points(text);
        return ok.then_some(numbers);
    };
    if let Some(args) = parse_svg_numbers(text) {
        return Some(args);
    }
    let parts = text.split(|ch| ch == ',' || is_svg_space(ch)).filter(|part| !part.is_empty());
    let read = |(i, field): (usize, &str)| {
        if name.starts_with("translate") {
            let whole = viewport[usize::from(i == 1 || name == "translateY")];
            new_state().length(field, whole)
        } else if name.starts_with("skew") || name == "rotate" && i == 0 {
            parse_svg_angle(field)
        } else if name.starts_with("scale") {
            Some(fraction(field, f64::NAN)).filter(|value| !value.is_nan())
        } else {
            None
        }
    };
    parts.enumerate().map(read).collect()
}
