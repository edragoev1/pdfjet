//! An SVG read into the paths PDFjet draws of it, in float32 where the
//! numbers of a PDF are.

use crate::color_names::color_of;
use crate::font::{Font, FontId, f};
use crate::strings::{fields, quote, quote_bytes, trim_space};
use crate::svg_blend::{BlendMode, Compositing, blend_mode};
use crate::svg_filter::{Filter, filter_functions, read_filter};
use crate::svg_filter_draw::ElementFilter;
use crate::svg_gradient::{Gradient, GradientFill, bounds, fraction, gradients_of, inverse};
use crate::svg_path_data::{PathOp, after_exponent, is_svg_space, new_path_op, parse_go_float};
use crate::svg_pattern::{Pattern, PatternFill, Tile, TileKey, read_patterns, scale_of, short, tile_scale};
use crate::svg_picture::{MAX_SVG_PIXELS, Picture, PictureData, data_of, given_length, picture_of, pixels_of};
use crate::svg_recolor::RecoloredPictures;
use crate::svg_style::StyleSheet;
use crate::svg_text_path::{Curve, Letter, TextCurve, pieces_are_writable};
use crate::trig;
use crate::xml_parser::{NodeId, XmlDoc};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::rc::Rc;

pub const NONE: i64 = -1;
pub(crate) const BLACK: i64 = 0;
const CAP_NAMES: [&str; 3] = ["butt", "round", "square"];
const MITER: i64 = 0;
pub const SVG_MITER_LIMIT: f64 = 4.0;
const SVG_PIXEL: f64 = 0.75;

fn svg_units() -> [(&'static str, f64); 6] {
    [("px", 1.0), ("pt", 1.0), ("pc", 12.0), ("in", 72.0), ("mm", f(72.0 / 25.4)), ("cm", f(72.0 / 2.54))]
}

pub type Matrix = [f64; 6];
pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

const TEMPLATES: [&str; 8] =
    ["defs", "clipPath", "mask", "pattern", "symbol", "marker", "linearGradient", "radialGradient"];
const DRAWN: [&str; 14] = [
    "a", "circle", "ellipse", "g", "image", "line", "path", "polygon", "polyline", "rect", "svg", "switch", "text",
    "use",
];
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
const MAX_SVG_DEPTH: usize = 48;
const KAPPA: f64 = 0.5522847498307936;

/// A <switch>: the languages of each child, and the child chosen
pub struct Switch {
    pub languages: Vec<Option<Vec<String>>>,
    pub chosen: i64,
}

#[derive(Clone)]
pub struct Choice {
    pub of: Rc<RefCell<Switch>>,
    pub child: usize,
}

#[derive(Clone)]
pub struct State {
    pub fill: i64,
    pub stroke: i64,
    pub fill_current: bool,
    pub stroke_current: bool,
    pub color: i64,
    pub fill_alpha: f64,
    pub stroke_alpha: f64,
    pub color_alpha: f64,
    pub stroke_width: f64,
    pub even_odd: bool,
    pub clip_even_odd: bool,
    pub line_cap: i64,
    pub line_join: i64,
    pub miter_limit: f64,
    pub fill_opacity: f64,
    pub stroke_opacity: f64,
    pub opacity: f64,
    pub own_opacity: f64,
    pub matrix: Matrix,
    pub viewport: [f64; 2],
    pub hidden: bool,
    pub invisible: bool,
    pub dash_array: Option<Vec<f64>>,
    pub dash_offset: f64,
    pub stroke_first: bool,
    pub marker_start: String,
    pub marker_mid: String,
    pub marker_end: String,
    pub clip_path: String,
    /// The id of the mask of the element itself, not inherited
    pub mask: String,
    /// mask-type="alpha", of a mask element, not inherited
    pub mask_alpha: bool,
    /// The filter of the element itself, as written, not inherited, "" for none
    pub filter: String,
    pub overflow: String,
    /// The mix-blend-mode and the isolation of the element itself, not
    /// inherited
    pub(crate) blend: String,
    pub(crate) isolation: String,
    pub clips: Vec<Clip>,
    pub choices: Vec<Choice>,
    pub paints: Rc<HashMap<String, i64>>,
    /// The gradients, by id, shared by every state, and those the fill and
    /// the stroke are, or None
    pub gradients: Rc<HashMap<String, Rc<Gradient>>>,
    pub fill_gradient: Option<Rc<Gradient>>,
    pub stroke_gradient: Option<Rc<Gradient>>,
    /// The same of the patterns; the paint is the color after the url, if any
    pub(crate) patterns: Rc<HashMap<String, Rc<Pattern>>>,
    pub(crate) fill_pattern: Option<Rc<Pattern>>,
    pub(crate) stroke_pattern: Option<Rc<Pattern>>,
    pub font_size: f64,
    pub font_weight: f64,
    pub parent_font_size: f64,
    pub parent_font_weight: f64,
    pub italic: bool,
    pub font_family: usize,
    pub text_anchor: i64,
    pub baseline: i64,
}

pub fn new_state() -> State {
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
        invisible: false,
        dash_array: None,
        dash_offset: 0.0,
        stroke_first: false,
        marker_start: String::new(),
        marker_mid: String::new(),
        marker_end: String::new(),
        clip_path: String::new(),
        mask: String::new(),
        mask_alpha: false,
        filter: String::new(),
        overflow: String::new(),
        blend: String::new(),
        isolation: String::new(),
        clips: Vec::new(),
        choices: Vec::new(),
        paints: Rc::new(HashMap::new()),
        gradients: Rc::new(HashMap::new()),
        fill_gradient: None,
        stroke_gradient: None,
        patterns: Rc::new(HashMap::new()),
        fill_pattern: None,
        stroke_pattern: None,
        font_size: 16.0,
        font_weight: 400.0,
        parent_font_size: 0.0,
        parent_font_weight: 0.0,
        italic: false,
        font_family: BUNDLED_SANS,
        text_anchor: 0,
        baseline: 0,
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

fn svg_font_size(name: &str) -> Option<f64> {
    Some(match name {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" => 24.0,
        "xx-large" => 32.0,
        _ => return None,
    })
}

fn parse_svg_font_size(value: &str, parent: f64) -> Option<f64> {
    if let Some(s) = svg_font_size(value) {
        return Some(s);
    }
    let size = if value.ends_with("em") && !value.ends_with("rem") {
        f(parse_svg_factor(&value[..value.len() - 2])? * parent)
    } else if let Some(v) = value.strip_suffix('%') {
        f(f(parse_svg_factor(v)? * parent) / 100.0)
    } else {
        parse_svg_length(value)?
    };
    if size < 0.0 || !size.is_finite() {
        return None;
    }
    Some(size)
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
    pub dash_array: Option<Vec<f64>>,
    pub dash_offset: f64,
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
    pub paths: Vec<Rc<RefCell<SvgPath>>>,
    pub opacity: f64,
    pub mask: Option<Vec<Rc<RefCell<SvgPath>>>>,
    pub mask_alpha: bool,
}

/// The paths shared, for a group and the image, which scales them
pub(crate) fn shared(paths: Vec<SvgPath>) -> Vec<Rc<RefCell<SvgPath>>> {
    paths.into_iter().map(|path| Rc::new(RefCell::new(path))).collect()
}

impl SvgPath {
    /// Whether it is in the children chosen of the switches it is in
    pub(crate) fn is_chosen(&self) -> bool {
        are_chosen(&self.choices)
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
}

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
        stroke_first: false,
        clips: Vec::new(),
        choices: Vec::new(),
    }
}

pub struct SvgDrawing {
    pub paths: Vec<SvgPath>,
    pub clipped: bool,
}

fn parse_float_lenient(value: &str) -> Option<f64> {
    let v = trim_space(value);
    if v.is_empty() { Some(0.0) } else { parse_go_float(v, true) }
}

fn strip_unit(value: &str) -> (&str, f64) {
    let text = trim_space(value);
    for (suffix, points) in svg_units() {
        if let Some(t) = text.strip_suffix(suffix) {
            return (trim_space(t), points);
        }
    }
    (text, 1.0)
}

fn parse_length(value: &str) -> f64 {
    let (text, scale) = strip_unit(value);
    match parse_go_float(text, true) {
        Some(n) if n.is_finite() => f(n * scale),
        _ => 0.0,
    }
}

fn has_unit(value: &str) -> bool {
    let text = trim_space(value);
    svg_units().iter().any(|(s, _)| *s != "px" && text.ends_with(s))
}

fn is_writable(v: f64) -> bool {
    v.abs() < 2147483648.0
}

pub fn parse_svg_length(value: &str) -> Option<f64> {
    let (text, scale) = strip_unit(value);
    let n = parse_float_lenient(text)?;
    if !n.is_finite() {
        return None;
    }
    Some(f(n * scale))
}

fn parse_svg_coordinate(value: Option<&str>) -> f64 {
    let v = value.unwrap_or("");
    match parse_svg_length(v) {
        Some(l) if !trim_space(v).ends_with('%') => l,
        _ => 0.0,
    }
}

fn parse_float64(text: &str) -> Option<f64> {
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
        } else if ((ch == '-' || ch == '+') && !after_exponent(&buf)) || (ch == '.' && buf.contains('.')) {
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

fn parse_hex(value: &str, hex: &[u8]) -> Result<i64, String> {
    let ok = {
        let d = hex.strip_prefix(b"+").or_else(|| hex.strip_prefix(b"-")).unwrap_or(hex);
        !d.is_empty() && d.iter().all(|b| b.is_ascii_hexdigit())
    };
    if !ok {
        return Err(format!(
            "invalid color {}: strconv.ParseInt: parsing {}: invalid syntax",
            quote(value),
            quote_bytes(hex)
        ));
    }
    let s = std::str::from_utf8(hex).unwrap();
    Ok(i64::from_str_radix(s.trim_start_matches('+'), 16).unwrap_or(0))
}

/// A color and its alpha, or None for none; an error for #… of bad digits
pub(crate) fn parse_svg_color(value: &str) -> Result<Option<(i64, f64)>, String> {
    if let Some(h) = value.strip_prefix('#') {
        let mut hex = h.as_bytes().to_vec();
        if hex.len() == 3 || hex.len() == 4 {
            hex = hex.iter().flat_map(|&b| [b, b]).collect();
        }
        if hex.len() != 6 && hex.len() != 8 {
            return Ok(None);
        }
        let c = parse_hex(value, &hex[..6])?;
        let mut alpha = 1.0;
        if hex.len() == 8 {
            alpha = f((parse_hex(value, &hex[6..])?.max(0)) as f64 / 255.0);
        }
        return Ok(Some((c, alpha)));
    }
    let lower = value.to_lowercase();
    let hsl = lower.starts_with("hsl(") || lower.starts_with("hsla(");
    if hsl || lower.starts_with("rgb(") || lower.starts_with("rgba(") {
        let open = lower.find('(').unwrap();
        let Some(end) = lower.find(')') else { return Ok(None) };
        if end < open {
            return Ok(None);
        }
        let parts: Vec<&str> =
            lower[open + 1..end].split([',', '/', ' ', '\t', '\n', '\r']).filter(|p| !p.is_empty()).collect();
        if parts.len() < 3 {
            return Ok(None);
        }
        let mut alpha = 1.0;
        if parts.len() > 3 {
            alpha = parse_svg_opacity(parts[3]).unwrap_or(1.0);
        }
        if hsl {
            return Ok(parse_svg_hsl(&parts).map(|rgb| (rgb, alpha)));
        }
        let mut rgb: i64 = 0;
        for part in &parts[..3] {
            let (p, scale) = match part.strip_suffix('%') {
                Some(p) => (p, 2.55),
                None => (*part, 1.0),
            };
            let Some(n) = parse_float64(p).filter(|n| n.is_finite()) else { return Ok(None) };
            let channel = (n * scale).round();
            rgb = (rgb << 8) | channel.clamp(0.0, 255.0) as i64;
        }
        return Ok(Some((rgb, alpha)));
    }
    Ok(color_of(&lower).map(|c| (c, 1.0)))
}

fn parse_svg_hsl(parts: &[&str]) -> Option<i64> {
    let hue = parse_svg_hue(parts[0])?;
    let s = parse_svg_percentage(parts[1])?;
    let l = parse_svg_percentage(parts[2])?;
    let a = s * l.min(1.0 - l);
    let mut rgb = 0i64;
    for n in [0.0, 8.0, 4.0] {
        let k = (n + hue / 30.0) % 12.0;
        // Between -1 and 1; 1 where it is no number, as min and max made it
        let t = (k - 3.0).min(9.0 - k);
        let channel = l - a * if t.is_nan() { 1.0 } else { t.clamp(-1.0, 1.0) };
        rgb = (rgb << 8) | (channel * 255.0).round().clamp(0.0, 255.0) as i64;
    }
    Some(rgb)
}

fn parse_svg_hue(text: &str) -> Option<f64> {
    let mut text = text;
    let mut scale = 1.0;
    for (suffix, factor) in [("deg", 1.0), ("grad", 0.9), ("rad", 57.29577951308232), ("turn", 360.0)] {
        if let Some(t) = text.strip_suffix(suffix) {
            text = t;
            scale = factor;
            break;
        }
    }
    let n = parse_float64(text).filter(|n| n.is_finite())?;
    let mut hue = (n * scale) % 360.0;
    if hue.is_nan() {
        return None;
    }
    if hue < 0.0 {
        hue += 360.0;
    }
    Some(hue)
}

fn parse_svg_percentage(text: &str) -> Option<f64> {
    let n = parse_float64(text.strip_suffix('%').unwrap_or(text)).filter(|n| n.is_finite())?;
    Some((n / 100.0).clamp(0.0, 1.0))
}

pub(crate) fn svg_url_id(value: &str) -> String {
    let value = trim_space(value);
    if !value.starts_with("url(") {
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

/// A paint: its color, its alpha and whether it is currentColor
pub(crate) fn parse_svg_paint(paints: &HashMap<String, i64>, value: &str) -> Result<Option<(i64, f64, bool)>, String> {
    let mut value = value.to_string();
    if value.starts_with("url(") {
        let Some(end) = value.find(')') else { return Ok(None) };
        let id = svg_url_id(&value[..end + 1]);
        if let Some(&g) = (!id.is_empty()).then(|| paints.get(&id)).flatten() {
            return Ok(Some((g, 1.0, false)));
        }
        value = trim_space(&value[end + 1..]).to_string();
        if value.is_empty() {
            value = "none".into();
        }
    }
    match value.to_lowercase().as_str() {
        "none" => return Ok(Some((NONE, 1.0, false))),
        "currentcolor" => return Ok(Some((0, 1.0, true))),
        _ => {}
    }
    Ok(parse_svg_color(&value)?.map(|(c, a)| (c, a, false)))
}

pub(crate) fn parse_svg_opacity(value: &str) -> Option<f64> {
    let (v, scale) = match value.strip_suffix('%') {
        Some(v) => (v, 0.01),
        None => (value, 1.0),
    };
    let n = parse_float64(trim_space(v))?;
    if n.is_nan() {
        return None;
    }
    Some(f((n * scale).clamp(0.0, 1.0)))
}

fn parse_svg_dash_array(value: &str) -> Option<Vec<f64>> {
    if value == "none" {
        return None;
    }
    let mut lengths = Vec::new();
    for field in fields(&value.replace(',', " ")) {
        if field.ends_with('%') {
            return None;
        }
        let l = parse_svg_length(field)?;
        if l < 0.0 {
            return None;
        }
        lengths.push(l);
    }
    let mut sum = 0.0;
    for &l in &lengths {
        sum = f(sum + l);
    }
    if lengths.is_empty() || sum == 0.0 {
        return None;
    }
    let count = lengths.len();
    let n = if count % 2 != 0 { 2 * count } else { count };
    Some((0..n).map(|i| lengths[i % count]).collect())
}

/// How long the value of a property may be, in bytes. A longer one is left out,
/// as it is read again for each element that has it: a rule with a fill of 1 MB
/// and 20,000 elements took 22 s
pub(crate) const MAX_SVG_PROPERTY: usize = 4096;

pub(crate) fn set_property(state: &mut State, name: &str, value: &str) -> Result<(), String> {
    let value = trim_space(value);
    if value.len() > MAX_SVG_PROPERTY {
        return Ok(());
    }
    if name == "overflow" {
        state.overflow = value.to_lowercase();
        return Ok(());
    }
    // Read by element_state, inherit too, and a value that is none is left out
    if name == "mix-blend-mode" {
        let value = value.to_lowercase();
        if value == "inherit" || blend_mode(&value).is_some() {
            state.blend = value;
        }
        return Ok(());
    }
    if name == "isolation" {
        state.isolation = value.to_lowercase();
        return Ok(());
    }
    if value == "inherit" {
        if name == "font-size" {
            state.font_size = state.parent_font_size;
        } else if name == "font-weight" {
            state.font_weight = state.parent_font_weight;
        }
        return Ok(());
    }
    match name {
        "font-size" => {
            if let Some(s) = parse_svg_font_size(value, state.parent_font_size) {
                state.font_size = s;
            }
        }
        "font-weight" => {
            if let Some(w) = parse_svg_font_weight(value, state.parent_font_weight) {
                state.font_weight = w;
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
        "dominant-baseline" | "alignment-baseline" => match value {
            "middle" | "central" => state.baseline = 1,
            "hanging" | "text-before-edge" => state.baseline = 2,
            "auto" | "alphabetic" | "baseline" => state.baseline = 0,
            _ => {}
        },
        "fill" | "stroke" => {
            let paint = parse_svg_paint(&state.paints, value).map_err(|e| format!("invalid SVG {name}: {e}"))?;
            if let Some((c, a, current)) = paint {
                let (mut gradient, mut pattern) = (None, None);
                if value.starts_with("url(") {
                    let id = svg_url_id(value);
                    gradient = state.gradients.get(&id).cloned();
                    pattern = state.patterns.get(&id).cloned();
                }
                if name == "fill" {
                    (state.fill, state.fill_alpha, state.fill_current) = (c, a, current);
                    state.fill_gradient = gradient;
                    state.fill_pattern = pattern;
                } else {
                    (state.stroke, state.stroke_alpha, state.stroke_current) = (c, a, current);
                    state.stroke_gradient = gradient;
                    state.stroke_pattern = pattern;
                }
            }
        }
        "color" => {
            let c = parse_svg_color(value).map_err(|e| format!("invalid SVG color: {e}"))?;
            if let Some((c, a)) = c {
                (state.color, state.color_alpha) = (c, a);
            }
        }
        "stroke-width" => {
            if value.ends_with('%') {
                return Ok(());
            }
            if let Some(w) = parse_svg_length(value).filter(|&w| w >= 0.0) {
                state.stroke_width = w;
            }
        }
        "fill-rule" | "clip-rule" => {
            let even_odd = match value {
                "evenodd" => Some(true),
                "nonzero" => Some(false),
                _ => None,
            };
            if let Some(e) = even_odd {
                if name == "fill-rule" {
                    state.even_odd = e;
                } else {
                    state.clip_even_odd = e;
                }
            }
        }
        "stroke-linecap" => {
            if let Some(c) = CAP_NAMES.iter().position(|&n| n == value) {
                state.line_cap = c as i64;
            }
        }
        "stroke-linejoin" => match value {
            "miter" | "miter-clip" | "arcs" => state.line_join = MITER,
            "round" => state.line_join = 1,
            "bevel" => state.line_join = 2,
            _ => {}
        },
        "stroke-miterlimit" => {
            if let Some(l) = parse_svg_length(value).filter(|&l| l >= 1.0 && is_writable(l)) {
                state.miter_limit = l;
            }
        }
        "opacity" | "fill-opacity" | "stroke-opacity" => {
            let Some(alpha) = parse_svg_opacity(value) else { return Ok(()) };
            match name {
                "opacity" => state.own_opacity = alpha,
                "fill-opacity" => state.fill_opacity = alpha,
                _ => state.stroke_opacity = alpha,
            }
        }
        "display" => {
            if value == "none" {
                state.hidden = true;
            }
        }
        "visibility" => match value {
            "hidden" | "collapse" => state.invisible = true,
            "visible" => state.invisible = false,
            _ => {}
        },
        "stroke-dasharray" => state.dash_array = parse_svg_dash_array(value),
        "stroke-dashoffset" => {
            if value.ends_with('%') {
                return Ok(());
            }
            if let Some(o) = parse_svg_length(value) {
                state.dash_offset = o;
            }
        }
        "paint-order" => {
            let order = fields(value);
            let stroke = order.iter().position(|&o| o == "stroke");
            let fill = order.iter().position(|&o| o == "fill");
            state.stroke_first = stroke.is_some() && (fill.is_none() || stroke < fill);
        }
        "marker-start" => state.marker_start = svg_url_id(value),
        "marker-mid" => state.marker_mid = svg_url_id(value),
        "marker-end" => state.marker_end = svg_url_id(value),
        "marker" => {
            state.marker_start = svg_url_id(value);
            state.marker_mid = state.marker_start.clone();
            state.marker_end = state.marker_start.clone();
        }
        "clip-path" => state.clip_path = svg_url_id(value),
        "filter" => {
            // The url alone, as each state has its own copy
            let url = value.find(')').filter(|_| !svg_url_id(value).is_empty());
            let value = url.map_or(value, |end| &value[..=end]);
            state.filter = if value == "none" { String::new() } else { value.into() };
        }
        "mask" => state.mask = svg_url_id(value),
        "mask-type" => state.mask_alpha = value == "alpha",
        _ => {}
    }
    Ok(())
}

fn clips_overflow(state: &State) -> bool {
    state.overflow != "visible" && state.overflow != "auto"
}

fn drawn_fill_alpha(state: &State) -> f64 {
    let alpha = if state.fill_current { state.color_alpha } else { state.fill_alpha };
    f(f(state.fill_opacity * state.opacity) * alpha)
}

fn drawn_stroke_alpha(state: &State) -> f64 {
    let alpha = if state.stroke_current { state.color_alpha } else { state.stroke_alpha };
    f(f(state.stroke_opacity * state.opacity) * alpha)
}

pub(crate) fn parse_svg_declarations(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for declaration in text.split(';') {
        let Some(colon) = declaration.find(':') else { continue };
        let name = trim_space(&declaration[..colon]);
        let mut value = trim_space(&declaration[colon + 1..]);
        if let Some(v) = value.strip_suffix("!important") {
            value = v;
        }
        let value = trim_space(value);
        if !name.is_empty() && !value.is_empty() && value.len() <= MAX_SVG_PROPERTY {
            out.push((name.to_string(), value.to_string()));
        }
    }
    out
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

pub(crate) fn parse_svg_transform(text: &str) -> Option<Matrix> {
    let mut matrix = IDENTITY;
    // The rest a slice of the text, not a copy of it for each function (a
    // long transform's copies took time that grew with its square)
    let mut rest: &str = trim_space(text);
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let end = rest.find(')')?;
        if end < open {
            return None;
        }
        let name = trim_space(&rest[..open]);
        let args = parse_svg_numbers(&rest[open + 1..end])?;
        rest = rest[end + 1..].trim_start_matches([' ', '\t', '\r', '\n', ',']);
        let n = args.len();
        let m: Matrix = if name == "matrix" && n == 6 {
            [args[0], args[1], args[2], args[3], args[4], args[5]]
        } else if name == "translate" && (n == 1 || n == 2) {
            [1.0, 0.0, 0.0, 1.0, args[0], if n == 2 { args[1] } else { 0.0 }]
        } else if name == "scale" && (n == 1 || n == 2) {
            [args[0], 0.0, 0.0, if n == 2 { args[1] } else { args[0] }, 0.0, 0.0]
        } else if name == "rotate" && (n == 1 || n == 3) {
            let angle = (args[0] * PI) / 180.0;
            let (cos, sin) = (trig::cos(angle), trig::sin(angle));
            let mut m = [cos, sin, -sin, cos, 0.0, 0.0];
            if n == 3 {
                m = multiply(
                    &[1.0, 0.0, 0.0, 1.0, args[1], args[2]],
                    &multiply(&m, &[1.0, 0.0, 0.0, 1.0, -args[1], -args[2]]),
                );
            }
            m
        } else if (name == "skewX" || name == "skewY") && n == 1 && args[0].abs() % 180.0 == 90.0 {
            return None;
        } else if name == "skewX" && n == 1 {
            [1.0, 0.0, trig::tan((args[0] * PI) / 180.0), 1.0, 0.0, 0.0]
        } else if name == "skewY" && n == 1 {
            [1.0, trig::tan((args[0] * PI) / 180.0), 0.0, 1.0, 0.0, 0.0]
        } else {
            return None;
        };
        matrix = multiply(&matrix, &m);
    }
    Some(matrix)
}

/// The attributes of no namespace, in their order, borrowed from the element
fn svg_attributes(attrs: &[(String, String)]) -> Vec<(&str, &str)> {
    attrs.iter().filter(|(n, _)| !n.contains(':')).map(|(n, v)| (n.as_str(), v.as_str())).collect()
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

/// The state of an element whose parent has the given one: its presentation
/// attributes, in their order, then the rules of the style sheet for it, the
/// least specific first, then its style attribute, and its transform
fn element_state(
    parent: &State,
    rules: &mut StyleSheet,
    node: NodeId,
    attributes: &[(&str, &str)],
) -> Result<State, String> {
    let mut state = parent.clone();
    state.parent_font_size = parent.font_size;
    state.parent_font_weight = parent.font_weight;
    state.own_opacity = 1.0;
    state.clip_path = String::new();
    state.mask = String::new();
    state.mask_alpha = false;
    state.filter = String::new();
    state.overflow = String::new();
    state.blend = String::new();
    state.isolation = String::new();
    for (name, value) in attributes {
        // Properties of CSS, which are no attributes
        if !matches!(*name, "mix-blend-mode" | "isolation") {
            set_property(&mut state, name, value)?;
        }
    }
    let get = |name: &str| attributes.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
    for declarations in rules.for_element(node)? {
        for (name, value) in declarations.iter() {
            set_property(&mut state, name, value)?;
        }
    }
    for (name, value) in parse_svg_declarations(get("style").unwrap_or("")) {
        set_property(&mut state, &name, &value)?;
    }
    if state.overflow == "inherit" {
        state.overflow = if parent.overflow.is_empty() { "visible".into() } else { parent.overflow.clone() };
    }
    if state.blend == "inherit" {
        state.blend = parent.blend.clone();
    }
    if state.isolation == "inherit" {
        state.isolation = parent.isolation.clone();
    }
    state.opacity = f(state.opacity * state.own_opacity);
    if let Some(t) = get("transform")
        && let Some(m) = parse_svg_transform(t)
    {
        state.matrix = multiply(&parent.matrix, &m);
    }
    Ok(state)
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

fn radius(value: Option<&str>) -> Option<f64> {
    let v = trim_space(value.unwrap_or(""));
    if v.is_empty() || v == "auto" {
        return None;
    }
    parse_svg_length(v).filter(|&l| l >= 0.0 && !v.ends_with('%'))
}

pub(crate) fn shape_operations(name: &str, attrs: &HashMap<&str, &str>) -> Result<Vec<PathOp>, String> {
    let number = |n: &str| parse_svg_coordinate(attrs.get(n).copied());
    let mut b = Builder::default();
    match name {
        "path" => {
            let data = attrs.get("d").copied().unwrap_or("");
            let ops = crate::svg_path_data::to_pdf(&crate::svg_path_data::get_operations(data))
                .map_err(|e| format!("invalid path data {}: {e}", quote(data)))?;
            if !ops.is_empty() && ops[0].cmd != 'M' {
                return Ok(Vec::new());
            }
            return Ok(ops);
        }
        "rect" => {
            let (x, y, w, h) = (number("x"), number("y"), number("width"), number("height"));
            if w <= 0.0 || h <= 0.0 {
                return Ok(Vec::new());
            }
            let rx0 = radius(attrs.get("rx").copied());
            let ry0 = radius(attrs.get("ry").copied());
            let rx = rx0.or(ry0).unwrap_or(0.0);
            let ry = ry0.unwrap_or(rx);
            let rx = rx.min(w / 2.0);
            let ry = ry.min(h / 2.0);
            if rx <= 0.0 || ry <= 0.0 {
                b.rectangle(x, y, w, h);
                return Ok(b.operations);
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
            let (rx, ry) = (number("rx"), number("ry"));
            if rx > 0.0 && ry > 0.0 {
                b.ellipse(number("cx"), number("cy"), rx, ry);
            }
        }
        "line" => {
            b.move_to(number("x1"), number("y1"));
            b.line_to(number("x2"), number("y2"));
        }
        "polyline" | "polygon" => {
            let Some(points) = parse_svg_numbers(attrs.get("points").copied().unwrap_or("")).filter(|p| p.len() >= 4)
            else {
                return Ok(Vec::new());
            };
            b.move_to(points[0], points[1]);
            let mut i = 2;
            while i + 1 < points.len() {
                b.line_to(points[i], points[i + 1]);
                i += 2;
            }
            if name == "polygon" {
                b.close_path();
            }
        }
        _ => {}
    }
    Ok(b.operations)
}

fn area(ops: &[PathOp]) -> f64 {
    let mut sum = 0.0;
    let (mut x0, mut y0, mut x, mut y) = (0.0, 0.0, 0.0, 0.0);
    let mut line = |px: f64, py: f64, x: &mut f64, y: &mut f64| {
        sum += *x * py - px * *y;
        *x = px;
        *y = py;
    };
    for op in ops {
        if op.cmd == 'M' {
            line(x0, y0, &mut x, &mut y);
            x0 = op.x;
            y0 = op.y;
            x = x0;
            y = y0;
            continue;
        }
        if op.cmd == 'C' {
            line(op.x1, op.y1, &mut x, &mut y);
            line(op.x2, op.y2, &mut x, &mut y);
        }
        line(op.x, op.y, &mut x, &mut y);
    }
    line(x0, y0, &mut x, &mut y);
    sum
}

pub(crate) fn reversed(ops: &[PathOp]) -> Vec<PathOp> {
    let mut result = Vec::new();
    let mut start = 0;
    for end in 1..=ops.len() {
        if end < ops.len() && ops[end].cmd != 'M' {
            continue;
        }
        let last = &ops[end - 1];
        result.push(new_path_op('M', last.x, last.y));
        let mut i = end - 1;
        while i > start {
            let op = &ops[i];
            let before = &ops[i - 1];
            if op.cmd == 'C' {
                let mut c = new_path_op('C', before.x, before.y);
                c.x1 = op.x2;
                c.y1 = op.y2;
                c.x2 = op.x1;
                c.y2 = op.y1;
                result.push(c);
            } else {
                result.push(new_path_op('L', before.x, before.y));
            }
            i -= 1;
        }
        start = end;
    }
    result
}

pub(crate) fn fit(bx: &[f64], w: f64, h: f64, aspect: &str) -> (f64, f64, f64, f64) {
    let (mut sx, mut sy, mut tx, mut ty) = (w / bx[2], h / bx[3], 0.0, 0.0);
    let mut fs = fields(aspect);
    if fs.first() == Some(&"defer") {
        fs.remove(0);
    }
    let mut align = fs.first().copied().unwrap_or("xMidYMid");
    if align != "none" {
        sx = sx.min(sy);
        if fs.len() > 1 && fs[1] == "slice" {
            sx = (w / bx[2]).max(h / bx[3]);
        }
        sy = sx;
        if align.len() != 8 {
            align = "xMidYMid";
        }
        let b = align.as_bytes();
        let part = |from: usize, to: usize| String::from_utf8_lossy(&b[from..to]).into_owned();
        tx = align_offset(&part(1, 4), 1.0) * (w - bx[2] * sx);
        ty = align_offset(&part(5, 8), 1.0) * (h - bx[3] * sy);
    }
    (sx, sy, tx, ty)
}

fn align_offset(align: &str, space: f64) -> f64 {
    match align {
        "Min" => 0.0,
        "Max" => space,
        _ => f(space / 2.0),
    }
}

pub(crate) fn viewport_length(value: Option<&str>, whole: f64, given: f64) -> f64 {
    let text = trim_space(value.unwrap_or(""));
    if text.is_empty() {
        return given;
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

fn direction(x: f64, y: f64, points: &[f64]) -> (f64, f64) {
    let mut i = 0;
    while i + 1 < points.len() {
        if points[i] != x || points[i + 1] != y {
            return (points[i] - x, points[i + 1] - y);
        }
        i += 2;
    }
    (0.0, 0.0)
}

fn vertices(ops: &[PathOp]) -> Vec<(f64, f64, f64)> {
    let mut found: Vec<[f64; 6]> = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let mut start = 0;
    for op in ops {
        let (into, out);
        if op.cmd == 'M' && op.inner {
            if !found.is_empty() {
                start = found.len() - 1;
                found[start][4] = 0.0;
                found[start][5] = 0.0;
            }
            x = op.x;
            y = op.y;
            continue;
        } else if op.cmd == 'M' {
            start = found.len();
            found.push([op.x, op.y, 0.0, 0.0, 0.0, 0.0]);
            x = op.x;
            y = op.y;
            continue;
        } else if op.cmd == 'C' {
            out = direction(x, y, &[op.x1, op.y1, op.x2, op.y2, op.x, op.y]);
            let back = direction(op.x, op.y, &[op.x2, op.y2, op.x1, op.y1, x, y]);
            into = (-back.0, -back.1);
        } else {
            out = (op.x - x, op.y - y);
            into = out;
        }
        if found.is_empty() {
            continue;
        }
        let last = found.last_mut().unwrap();
        if last[4] == 0.0 && last[5] == 0.0 {
            last[4] = out.0;
            last[5] = out.1;
        }
        if op.inner {
            x = op.x;
            y = op.y;
            continue;
        }
        found.push([op.x, op.y, into.0, into.1, 0.0, 0.0]);
        if op.cmd == 'Z' {
            let (s4, s5) = (found[start][4], found[start][5]);
            let closing = found.last_mut().unwrap();
            closing[4] = s4;
            closing[5] = s5;
        }
        x = op.x;
        y = op.y;
    }
    found
        .iter()
        .map(|v| {
            let in_len = hypot(v[2], v[3]);
            let out_len = hypot(v[4], v[5]);
            let (mut dx, mut dy) = (0.0, 0.0);
            if in_len > 0.0 {
                dx += v[2] / in_len;
                dy += v[3] / in_len;
            }
            if out_len > 0.0 {
                dx += v[4] / out_len;
                dy += v[5] / out_len;
            }
            if dx == 0.0 && dy == 0.0 && in_len > 0.0 {
                dx = v[2];
                dy = v[3];
            }
            (v[0], v[1], trig::atan2(dy, dx) * 57.29577951308232)
        })
        .collect()
}

fn marker_size(value: Option<&str>) -> f64 {
    if trim_space(value.unwrap_or("")).is_empty() {
        return 3.0;
    }
    let s = parse_svg_coordinate(value);
    if s > 0.0 { s } else { 0.0 }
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
fn svg_without_text(data: &str) -> String {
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
    crate::xml_parser::decode_xml(bytes).map_err(|e| format!("parsing SVG: {e}"))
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

fn rune_count(text: &str) -> i64 {
    text.chars().count() as i64
}

fn depth_error() -> String {
    format!("The SVG nests elements, use elements and markers more than {MAX_SVG_DEPTH} deep.")
}

/// A text's x, y, dx and dy that an element gives, NaN for none, and the
/// choices of the element, as svgTextMove
#[derive(Clone)]
pub struct TextMove {
    pub at: [f64; 4],
    pub choices: Vec<Choice>,
}

fn new_pending() -> [f64; 4] {
    [f64::NAN, f64::NAN, 0.0, 0.0]
}

fn apply_move(m: &TextMove, pending: &mut [f64; 4]) {
    for (i, &v) in m.at.iter().enumerate() {
        if !v.is_nan() {
            pending[i] = v;
        }
    }
}

/// A run of a text, of one element, as svgTextRun
#[derive(Clone)]
pub struct TextRun {
    pub text: String,
    /// Where the run starts, if it says, or NaN: a new chunk
    pub x: f64,
    pub y: f64,
    /// How far it moves from where the run before it ends
    pub dx: f64,
    pub dy: f64,
    pub font_size: f64,
    pub weight: f64,
    pub italic: bool,
    pub family: usize,
    /// 0 start, 1 middle, 2 end
    pub anchor: i64,
    /// 0 alphabetic, 1 middle, 2 hanging
    pub baseline: i64,
    pub fill: i64,
    pub stroke: i64,
    pub fill_alpha: f64,
    pub stroke_alpha: f64,
    /// In the user space of the text element
    pub stroke_width: f64,
    /// The gradient the fill is, or None
    pub fill_gradient: Option<Rc<Gradient>>,
    /// The gradient the stroke is, or None
    pub stroke_gradient: Option<Rc<Gradient>>,
    /// The same of a pattern, without where its tiles are
    pub(crate) fill_pattern: Option<PatternFill>,
    pub(crate) stroke_pattern: Option<PatternFill>,
    pub stroke_first: bool,
    pub miter_limit: f64,
    pub line_join: i64,
    /// It keeps its place in the text, and a clip path leaves it out
    pub invisible: bool,
    pub choices: Vec<Choice>,
    /// The moves of the elements that start at the run
    pub moves: Option<Vec<TextMove>>,
    /// The text as read, of a text with languages
    pub read: String,
    pub px: f64,
    pub py: f64,
    pub width: f64,
    pub font: Option<FontId>,
    /// Of the characters in a textPath: its path, where px and py are along it
    /// and off it, and the letters on it, once they are placed
    pub(crate) curve: Option<Rc<TextCurve>>,
    pub(crate) letters: Vec<Letter>,
}

/// svgStrokeReach: how far a stroke is outside its path: its miter joins reach as
/// far as their limit, and square caps by their corner; a limit far above the
/// usual ones counts as 10
pub(crate) fn stroke_reach(width: f64, miter_limit: f64) -> f64 {
    width / 2.0 * miter_limit.clamp(1.5, 10.0)
}

fn are_chosen(choices: &[Choice]) -> bool {
    choices.iter().all(|c| c.of.borrow().chosen == c.child as i64)
}

/// The text of a text element, as svgText: its runs, in the user space of
/// the element, as its matrix places it
pub struct SvgText {
    pub matrix: Matrix,
    /// Of the svg element it is in, in user units, for its gradients
    viewport: [f64; 2],
    pub runs: Vec<TextRun>,
    moves: Option<Vec<TextMove>>,
    languages: bool,
    /// All the runs, of a text with languages, which choose picks from
    all: Option<Vec<TextRun>>,
    /// The textPath being read, or None
    curve: Option<Rc<TextCurve>>,
}

impl SvgText {
    fn new(matrix: Matrix, viewport: [f64; 2]) -> SvgText {
        SvgText { matrix, viewport, runs: Vec::new(), moves: None, languages: false, all: None, curve: None }
    }

    pub fn clips(&self) -> bool {
        self.runs.iter().any(run_clips)
    }

    /// The text, once it is placed, with what is made of each of its runs. Those
    /// of the other languages are made too, as Go counts them, but not kept.
    pub(crate) fn with_runs(&self, mut made: impl FnMut(&TextRun) -> TextRun) -> SvgText {
        let runs = self.runs.iter().map(&mut made).collect();
        for run in self.all.iter().flatten().filter(|run| !are_chosen(&run.choices)) {
            made(run);
        }
        let (matrix, viewport) = (self.matrix, self.viewport);
        SvgText { matrix, viewport, runs, moves: None, languages: self.languages, all: None, curve: None }
    }

    fn operations(&self) -> i64 {
        self.runs.iter().map(|r| 1 + rune_count(&r.text)).sum()
    }

    fn keep_runs(&mut self) {
        let mut all = self.all.take().unwrap_or_default();
        all.extend(self.runs.iter().cloned());
        for run in &mut all {
            run.read = run.text.clone();
        }
        for run in &mut self.runs {
            run.read = run.text.clone();
        }
        self.all = Some(all);
    }

    /// Its runs faded by the opacity of its element, those of every language
    fn fade(&mut self, opacity: f64) {
        for run in self.runs.iter_mut().chain(self.all.iter_mut().flatten()) {
            run.fill_alpha = f(run.fill_alpha * opacity);
            run.stroke_alpha = f(run.stroke_alpha * opacity);
        }
    }

    /// choose: the runs in the language of the PDF, the moves of those left
    /// out kept for the next
    pub fn choose(&mut self) {
        let Some(all) = &self.all else { return };
        let mut runs = Vec::new();
        let mut pending = new_pending();
        for run in all {
            for m in run.moves.iter().flatten() {
                if are_chosen(&m.choices) {
                    apply_move(m, &mut pending);
                }
            }
            if !are_chosen(&run.choices) {
                continue;
            }
            let mut run = run.clone();
            run.text = run.read.clone();
            [run.x, run.y, run.dx, run.dy] = pending;
            pending = new_pending();
            runs.push(run);
        }
        self.runs = runs;
        self.collapse_spaces();
    }

    /// collapseSpaces: the white space of the text one space, none at its
    /// start and its end
    fn collapse_spaces(&mut self) {
        let mut space = true;
        for run in &mut self.runs {
            let mut buf = String::with_capacity(run.text.len());
            for ch in run.text.chars() {
                if ch == '\n' || ch == '\r' || ch == '\t' || ch == ' ' {
                    if !space {
                        buf.push(' ');
                    }
                    space = true;
                } else {
                    buf.push(ch);
                    space = false;
                }
            }
            run.text = buf;
        }
        for run in self.runs.iter_mut().rev() {
            if run.text.ends_with(' ') {
                run.text.pop();
                break;
            }
            if !run.text.is_empty() {
                break;
            }
        }
    }

    /// place: where each run is drawn, in chunks that start where an x or a
    /// y is given, each anchored as its first run with text says; its runs'
    /// fonts set first. A textPath is a chunk too, whose x is along its path,
    /// whose dy is off it, and whose y is none; the text after it goes on from
    /// the end of the path.
    pub fn place(&mut self, fonts: &[Font]) {
        let (mut x, mut y) = (0.0f64, 0.0f64);
        let mut chunk = 0;
        // A run before has characters, and how far dy moved the text before the
        // first of them
        let (mut drawn, mut down) = (false, 0.0);
        let mut curve: Option<Rc<TextCurve>> = None;
        for i in 0..self.runs.len() {
            let run = &self.runs[i];
            let moves = run.curve.as_ref().map(Rc::as_ptr) != curve.as_ref().map(Rc::as_ptr);
            if i == 0 || !run.x.is_nan() || (!run.y.is_nan() && run.curve.is_none()) || moves {
                self.anchor(chunk, i);
                chunk = i;
            }
            let run = &mut self.runs[i];
            if moves {
                match (&run.curve, &curve) {
                    (Some(next), _) => {
                        y = down;
                        if drawn {
                            (x, y) = (0.0, 0.0);
                        }
                        x += next.start;
                    }
                    (None, Some(before)) => (x, y) = before.curve.end,
                    (None, None) => {}
                }
                curve = run.curve.clone();
            }
            if !run.x.is_nan() {
                x = run.x;
                if let Some(curve) = &curve {
                    x += curve.start;
                }
            }
            if !run.y.is_nan() && curve.is_none() {
                y = run.y;
            }
            down += run.dy;
            drawn = drawn || !run.text.is_empty();
            x += run.dx;
            y += run.dy;
            run.width = match run.font {
                Some(font) => fonts[font].string_width(run.font_size, &runes_of(&run.text)),
                None => 0.0,
            };
            run.px = f(x);
            run.py = f(y);
            if run.baseline == 1 {
                run.py = f(run.py + f(f(0.35) * run.font_size));
            } else if run.baseline == 2 {
                run.py = f(run.py + f(f(0.8) * run.font_size));
            }
            x += run.width;
        }
        self.anchor(chunk, self.runs.len());
        for run in &mut self.runs {
            if let Some(font) = run.font {
                run.place_on_curve(&fonts[font]);
            }
        }
    }

    fn anchor(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let mut anchor = self.runs[from].anchor;
        for run in &self.runs[from..to] {
            if !run.text.is_empty() {
                anchor = run.anchor;
                break;
            }
        }
        if anchor == 0 {
            return;
        }
        let mut width = 0.0;
        for run in &self.runs[from..to] {
            width = f(width + run.width);
        }
        let shift = if anchor == 1 { f(-width / 2.0) } else { -width };
        for run in &mut self.runs[from..to] {
            run.px = f(run.px + shift);
        }
    }

    /// How a run of the text is drawn in the gradient: the color and the
    /// alpha, those given unless the gradient is one color, and the gradient
    /// itself, or None when it is one color or cannot be drawn. The bounding
    /// box of a gradient in objectBoundingBox units is that of the whole text
    /// element, from the ascent to the descent of its fonts, once its runs are
    /// placed. reach and spent are as in Gradient::stroke.
    pub(crate) fn gradient(
        &self,
        fonts: &[Font],
        gradient: &Gradient,
        color: i64,
        alpha: f64,
        reach: f64,
        spent: &mut i64,
    ) -> (i64, f64, Option<GradientFill>) {
        let mut state = new_state();
        state.matrix = self.matrix;
        state.viewport = self.viewport;
        let Some(fill) = gradient.stroke(&state, &self.bounds(fonts), reach, spent) else {
            return (color, alpha, None);
        };
        let alpha = f(alpha * fill.alpha);
        if fill.solid {
            return (fill.color, alpha, None);
        }
        (color, alpha, Some(fill))
    }

    /// How a run of the text is drawn in the pattern of it, or None when it
    /// cannot be. The bounding box is as for a gradient.
    pub(crate) fn pattern(&self, fonts: &[Font], fill: &PatternFill) -> Option<PatternFill> {
        let (cell, matrix) = fill.pattern.place(&self.matrix, self.viewport, &self.bounds(fonts))?;
        Some(PatternFill { cell, matrix, ..fill.clone() })
    }

    /// Two corners of the bounding box of the text, once its runs are placed
    fn bounds(&self, fonts: &[Font]) -> Vec<PathOp> {
        let mut first = true;
        let (mut x0, mut y0, mut x1, mut y1) = (0.0, 0.0, 0.0, 0.0);
        for run in &self.runs {
            let Some(font) = run.font else { continue };
            if run.text.is_empty() || run.font_size.is_nan() || run.font_size <= 0.0 {
                continue;
            }
            let size = run.font_size;
            for (x, y) in run.corners(fonts[font].get_ascent(size), fonts[font].get_descent(size)) {
                if first || x < x0 {
                    x0 = x;
                }
                if first || y < y0 {
                    y0 = y;
                }
                if first || x > x1 {
                    x1 = x;
                }
                if first || y > y1 {
                    y1 = y;
                }
                first = false;
            }
        }
        let mut b = Builder::default();
        b.move_to(x0, y0);
        b.line_to(x1, y1);
        b.operations
    }
}

/// Whether the run adds glyphs to a clip path
pub fn run_clips(run: &TextRun) -> bool {
    !run.text.is_empty() && run.font_size > 0.0 && !run.invisible
}

/// svgTransform: the point in the matrix, as float32
fn svg_transform(m: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (f(m[0] * x + m[2] * y + m[4]), f(m[1] * x + m[3] * y + m[5]))
}

/// The code points of the text
pub fn runes_of(text: &str) -> Vec<u32> {
    text.chars().map(|c| c as u32).collect()
}

/// svgTextLength: the first of a list of lengths, em of the font size, or
/// NaN for none, a percentage or what is not a length
pub(crate) fn svg_text_length(value: Option<&str>, font_size: f64) -> f64 {
    let value = value.unwrap_or("").replace(',', " ");
    let fs = fields(&value);
    let Some(&first) = fs.first() else { return f64::NAN };
    let length = if let Some(n) = first.strip_suffix("em") {
        match parse_go_float(n, false) {
            Some(n) => n * font_size,
            None => return f64::NAN,
        }
    } else if first.ends_with('%') {
        return f64::NAN;
    } else {
        match parse_svg_length(first) {
            Some(p) => p,
            None => return f64::NAN,
        }
    };
    if length.is_finite() { length } else { f64::NAN }
}

fn attribute_map<'a>(order: &[(&'a str, &'a str)]) -> HashMap<&'a str, &'a str> {
    order.iter().copied().collect()
}

/// The attributes of an element, in their order and by their names, borrowed
/// from the document
type Attrs<'a> = Rc<(Vec<(&'a str, &'a str)>, HashMap<&'a str, &'a str>)>;

/// The reader of the elements, with or without the text of the SVG
pub(crate) struct Reader<'a> {
    doc: &'a XmlDoc,
    rules: StyleSheet<'a>,
    /// The states of the elements being drawn, each shared, not copied, by
    /// what draws it
    stack: Vec<Rc<State>>,
    root: bool,
    ids: HashMap<String, NodeId>,
    reusing: HashSet<NodeId>,
    reused: i64,
    use_size: (String, String),
    counted: i64,
    attribute_text: i64,
    drawing: HashSet<NodeId>,
    marker: Option<[f64; 4]>,
    switches: HashMap<NodeId, (Rc<RefCell<Switch>>, Vec<NodeId>)>,
    tests: HashMap<NodeId, Rc<RefCell<Switch>>>,
    attribute_cache: HashMap<NodeId, Attrs<'a>>,
    pub(crate) paths: Vec<SvgPath>,
    pub(crate) clip_shapes: Vec<Clip>,
    /// Whether something in the element being read is blended with what is
    /// outside it
    blended: bool,
    all_switches: Vec<Rc<RefCell<Switch>>>,
    size: ImageSize,
    /// Whether text is read and drawn, as PDFjet draws it; without it, the
    /// text elements are left out of the file before it is read
    with_text: bool,
    /// A text of a clip path is read, for each element it clips
    clipping: bool,
    /// How deep the tspan is whose pattern is read
    tspans: usize,
    /// The pieces of the shadings of the image's gradients so far, as
    /// shadingPieces counts them
    shading_pieces: i64,
    /// What the patterns draw
    tiles: HashMap<TileKey, Rc<Tile>>,
    /// The pictures, None for one that is not drawn, by their href, and by
    /// their elements, as an href of megabytes is slow to look for, and the
    /// pixels MAX_SVG_PIXELS limits
    pictures: HashMap<&'a str, Option<Rc<PictureData>>>,
    picture_of_node: HashMap<NodeId, Option<Rc<PictureData>>>,
    pixels: i64,
    /// The filter elements, by their ids, None for one that is not drawn, and
    /// whether an element has one
    filters: HashMap<String, Option<Rc<Filter>>>,
    /// The filters of the filter properties, by their values and by the color,
    /// its opacity and the font size, on which their functions depend too
    functions: HashMap<(String, i64, [u64; 2]), Option<Rc<Filter>>>,
    filtered: bool,
    /// The paths of the textPath elements, by their elements and whether they
    /// are gone along backwards, None for one of no length
    curves: HashMap<(NodeId, bool), Option<Rc<Curve>>>,
}

#[derive(Default)]
struct ImageSize {
    w: f64,
    h: f64,
    view_box: String,
    preserve_aspect_ratio: String,
    in_units: bool,
}

type R<T> = Result<T, String>;

impl<'a> Reader<'a> {
    fn node(&self, id: NodeId) -> &'a crate::xml_parser::XmlNode {
        &self.doc.nodes[id]
    }

    fn read(&mut self, document: NodeId) -> R<()> {
        let mut elements = vec![document];
        while let Some(e) = elements.pop() {
            let n = self.node(e);
            if let Some(id) = attribute(&n.attributes, "id")
                && !id.is_empty()
                && !self.ids.contains_key(id)
            {
                self.ids.insert(id.to_string(), e);
            }
            for &c in n.children.iter().rev() {
                elements.push(c);
            }
        }
        let mut svg = new_state();
        svg.paints = Rc::new(self.gradient_colors()?);
        svg.gradients = Rc::new(gradients_of(self.doc, &self.ids, &mut self.rules)?);
        svg.patterns = Rc::new(read_patterns(self.doc, &self.ids));
        self.stack = vec![Rc::new(svg)];
        self.draw(document, false)?;
        if self.blended {
            self.isolate(0); // With what is in the image, not with the page under it
        }
        Ok(())
    }

    fn gradient_colors(&mut self) -> R<HashMap<String, i64>> {
        let mut colors = HashMap::new();
        let mut read: HashMap<NodeId, (i64, bool, Option<NodeId>)> = HashMap::new();
        // In the order the ids were first met, as a Map of JavaScript keeps them
        let mut order: Vec<(&String, &NodeId)> = self.ids.iter().collect();
        order.sort_by_key(|e| *e.1);
        let order: Vec<(String, NodeId)> = order.into_iter().map(|(k, &v)| (k.clone(), v)).collect();
        for (id, first) in order {
            let mut gradient = Some(first);
            let mut i = 0;
            while i < 10 {
                let Some(g) = gradient.filter(|&g| is_gradient(self.node(g))) else { break };
                let stops = match read.get(&g) {
                    Some(&s) => s,
                    None => {
                        let s = self.gradient_stops(g)?;
                        read.insert(g, s);
                        s
                    }
                };
                if stops.1 {
                    colors.insert(id.clone(), stops.0);
                    break;
                }
                gradient = stops.2;
                i += 1;
            }
        }
        Ok(colors)
    }

    fn gradient_stops(&mut self, gradient: NodeId) -> R<(i64, bool, Option<NodeId>)> {
        let (mut red, mut green, mut blue, mut count) = (0i64, 0i64, 0i64, 0i64);
        let g = self.node(gradient);
        for &stop in &g.children {
            let s = self.node(stop);
            if s.local_name() != "stop" {
                continue;
            }
            let mut state = new_state();
            state.fill = BLACK;
            if let Some(c) = attribute(&s.attributes, "stop-color") {
                set_property(&mut state, "fill", c)?;
            }
            for (name, value) in self.rules.stop_declarations(stop)? {
                if name == "stop-color" {
                    set_property(&mut state, "fill", &value)?;
                }
            }
            let rgb = if state.fill == NONE { BLACK } else { state.fill };
            red += (rgb >> 16) & 0xff;
            green += (rgb >> 8) & 0xff;
            blue += rgb & 0xff;
            count += 1;
        }
        let mean = |sum: i64| (sum + count / 2) / count;
        let color = if count > 0 { (mean(red) << 16) | (mean(green) << 8) | mean(blue) } else { 0 };
        Ok((color, count > 0, self.ids.get(&svg_href(&g.attributes)).copied()))
    }

    fn count_reused(&mut self) -> R<()> {
        self.reused += 1;
        if self.reused > MAX_SVG_REUSED {
            return Err(format!(
                "The SVG draws more than {MAX_SVG_REUSED} elements again, with use elements or markers."
            ));
        }
        Ok(())
    }

    fn count_operations(&mut self, count: i64) -> R<()> {
        self.counted += count;
        if self.counted > MAX_SVG_OPERATIONS {
            return Err(format!(
                "The SVG draws more than {MAX_SVG_OPERATIONS} path operations again, with use elements, markers, clip paths or masks."
            ));
        }
        Ok(())
    }

    fn count_attributes(&mut self, node: NodeId) -> R<()> {
        let is_picture = self.node(node).local_name() == "image";
        for (name, value) in &self.node(node).attributes {
            if is_picture && name.ends_with("href") {
                continue; // The data of a picture, which is read once
            }
            if name == "d" || name == "points" {
                self.attribute_text += rune_count(value) / 4;
                continue;
            }
            self.attribute_text += 4 + rune_count(name) + rune_count(value);
        }
        if self.attribute_text > MAX_SVG_ATTRIBUTE_TEXT {
            return Err(format!(
                "The SVG reads more than {MAX_SVG_ATTRIBUTE_TEXT} characters of attributes again, with use elements, markers, clip paths or masks."
            ));
        }
        Ok(())
    }

    fn attributes_of(&mut self, node: NodeId) -> Attrs<'a> {
        if let Some(a) = self.attribute_cache.get(&node) {
            return a.clone();
        }
        let order = svg_attributes(&self.node(node).attributes);
        let map = attribute_map(&order);
        let a = Rc::new((order, map));
        self.attribute_cache.insert(node, a.clone());
        a
    }

    fn top(&mut self) -> &mut State {
        Rc::make_mut(self.stack.last_mut().unwrap())
    }

    fn draw(&mut self, node: NodeId, used: bool) -> R<()> {
        if self.stack.len() + self.tspans > MAX_SVG_DEPTH {
            return Err(depth_error());
        }
        let before = self.paths.len();
        let outer = std::mem::replace(&mut self.blended, false);
        self.drawing.insert(node);
        let r = self.draw_element(node, used);
        self.drawing.remove(&node);
        let (masked, own) = r?;
        if let Some(state) = masked
            && self.paths.len() > before
        {
            if !state.filter.is_empty() {
                self.add_filter(&state, before)?;
            }
            if !state.mask.is_empty() {
                self.mask(&state, before)?;
            }
        }
        if own.isolates && self.blended {
            self.isolate(before);
            self.blended = false;
        }
        if own.opacity != 1.0 {
            self.fade(own.opacity, before);
        }
        if !own.blend.is_empty() && self.blend(own.blend, before) {
            self.blended = true;
        }
        self.blended |= outer;
        Ok(())
    }

    /// What an element drew, the paths since before, faded by its opacity: more
    /// than one as one group, so that shapes that overlap fade as one, and one
    /// by its own. A shape with a fill and a stroke is one here, and its stroke
    /// shows half of the fill under it: a group for each would make a chart of
    /// thousands of circles several times larger.
    fn fade(&mut self, opacity: f64, before: usize) {
        if self.painted_since(before).0 > 1 {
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

    /// The element drawn, for draw: its state, when it has a mask or a filter,
    /// and how what it draws is composited, which is not done yet
    fn draw_element(&mut self, node: NodeId, used: bool) -> R<(Option<State>, Compositing)> {
        let n = self.node(node);
        let name = n.local_name();
        if !self.reusing.is_empty() {
            self.count_reused()?;
            self.count_attributes(node)?;
        }
        let attrs = self.attributes_of(node);
        let (order, attributes) = (&attrs.0, &attrs.1);
        let mut state = element_state(self.stack.last().unwrap(), &mut self.rules, node, order)?;
        if TEMPLATES.contains(&name) && !used {
            state.hidden = true;
        }
        state.choices = self.with_language(node, &state.choices);
        // A marker is not blended, as in a browser
        let blend = if name == "marker" { "" } else { blend_mode(&state.blend).unwrap_or("") };
        let opacity = std::mem::replace(&mut state.opacity, 1.0);
        let own = Compositing {
            opacity,
            blend,
            isolates: opacity != 1.0
                || !(state.clip_path.is_empty() && state.mask.is_empty() && state.filter.is_empty())
                || state.isolation == "isolate"
                || !blend.is_empty(),
        };
        if !state.clip_path.is_empty() && !state.hidden {
            self.clip(&mut state)?;
        }
        let masked = (!state.mask.is_empty() || !state.filter.is_empty()).then(|| state.clone());
        let size = std::mem::take(&mut self.use_size);
        let marker = self.marker.take();
        if name == "svg" && self.root {
            self.root = false;
            self.read_size(attributes, &mut state);
        } else if name == "svg" || (name == "symbol" && used) {
            self.enter_viewport(&mut state, attributes, &size)?;
        } else if let Some(m) = marker {
            if state.overflow.is_empty() {
                state.overflow = "hidden".into();
            }
            if !state.hidden && clips_overflow(&state) {
                self.clip_to_viewport(&mut state, m[0], m[1], m[2], m[3])?;
            }
        }
        self.stack.push(Rc::new(state));
        let r = self.draw_content(node, name, attributes);
        self.stack.pop();
        r.map(|()| (masked, own))
    }

    fn draw_content(&mut self, node: NodeId, name: &str, attributes: &HashMap<&str, &str>) -> R<()> {
        let state = self.stack.last().unwrap().clone();
        if name == "text" {
            if self.with_text && !state.hidden {
                self.add_text(node, &state, attributes)?;
            }
            return Ok(());
        }
        if name == "use" {
            let target = self.ids.get(&svg_href(&self.node(node).attributes)).copied();
            if let Some(target) =
                target.filter(|t| !state.hidden && !self.reusing.contains(t) && !self.drawing.contains(t))
            {
                let mut s = State::clone(&state);
                s.matrix = multiply(
                    &state.matrix,
                    &translate(
                        parse_svg_coordinate(attributes.get("x").copied()),
                        parse_svg_coordinate(attributes.get("y").copied()),
                    ),
                );
                self.stack.push(Rc::new(s));
                self.reusing.insert(target);
                self.use_size = (
                    attributes.get("width").map(|s| s.to_string()).unwrap_or_default(),
                    attributes.get("height").map(|s| s.to_string()).unwrap_or_default(),
                );
                let r = self.draw(target, true);
                self.reusing.remove(&target);
                self.stack.pop();
                r?;
            }
            return Ok(());
        }
        let operations = shape_operations(name, attributes)?;
        let mut count = if !self.reusing.is_empty() { operations.len() as i64 } else { 0 };
        if !state.hidden && !operations.is_empty() {
            count += clip_operations(&state.clips) + state.dash_array.as_ref().map_or(0, |d| d.len() as i64);
        }
        self.count_operations(count)?;
        // A line is drawn without its fill: a copy of the state for it alone
        let drawn: std::borrow::Cow<State> = if name == "line" {
            let mut drawn = State::clone(&state);
            drawn.fill = NONE;
            drawn.fill_current = false;
            drawn.fill_pattern = None;
            std::borrow::Cow::Owned(drawn)
        } else {
            std::borrow::Cow::Borrowed(&state)
        };
        let mut points = None;
        if !state.hidden
            && !state.invisible
            && !operations.is_empty()
            && (!state.marker_start.is_empty() || !state.marker_mid.is_empty() || !state.marker_end.is_empty())
            && matches!(name, "path" | "line" | "polyline" | "polygon")
        {
            points = Some(vertices(&operations));
        }
        if name == "image" {
            self.add_picture(node, &state, attributes)?;
        }
        self.add_path(&drawn, operations)?;
        if let Some(points) = points {
            self.draw_markers(&drawn, &points)?;
        }
        if name == "switch" {
            return self.draw_switch(node);
        }
        for &child in &self.node(node).children {
            self.draw(child, false)?;
        }
        Ok(())
    }

    fn add_path(&mut self, state: &State, mut operations: Vec<PathOp>) -> R<()> {
        let m = state.matrix;
        let det = determinant(&m);
        if state.hidden || state.invisible || operations.is_empty() || det == 0.0 {
            return Ok(());
        }
        let mut path = new_path(Vec::new());
        path.fill = if state.fill_current { state.color } else { state.fill };
        path.stroke = if state.stroke_current { state.color } else { state.stroke };
        path.fill_alpha = drawn_fill_alpha(state);
        path.stroke_alpha = drawn_stroke_alpha(state);
        // A fill of a gradient: its shading, or its one color, at the opacity
        // of its stops, in the space of the shape as it is before it is moved
        if let Some(gradient) = &state.fill_gradient
            && !state.fill_current
            && path.fill != NONE
            && let Some(fill) = gradient.fill(state, &operations, &mut self.shading_pieces)
        {
            path.fill_alpha = f(path.fill_alpha * fill.alpha);
            if fill.solid {
                path.fill = fill.color;
            } else {
                path.gradient = Some(fill);
            }
        }
        if let Some(gradient) = &state.stroke_gradient
            && !state.stroke_current
            && path.stroke != NONE
            && state.stroke_width > 0.0
        {
            let reach = stroke_reach(state.stroke_width, state.miter_limit);
            if let Some(stroke) = gradient.stroke(state, &operations, reach, &mut self.shading_pieces) {
                path.stroke_alpha = f(path.stroke_alpha * stroke.alpha);
                if stroke.solid {
                    path.stroke = stroke.color;
                } else {
                    path.stroke_gradient = Some(stroke);
                }
            }
        }
        if let Some(pattern) = &state.fill_pattern
            && let Some(fill) = self.pattern_fill(pattern, state, &operations)?
        {
            path.pattern = Some(fill);
            path.fill = BLACK; // Not drawn: the pattern is
            path.fill_alpha = f(state.fill_opacity * state.opacity);
        }
        if let Some(pattern) = &state.stroke_pattern
            && state.stroke_width > 0.0
            && let Some(stroke) = self.pattern_fill(pattern, state, &operations)?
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
            return Ok(());
        }
        let scale = det.abs().sqrt();
        path.stroke_width = f(state.stroke_width * scale);
        path.even_odd = state.even_odd;
        path.line_cap = state.line_cap;
        path.line_join = state.line_join;
        path.miter_limit = state.miter_limit;
        path.stroke_first = state.stroke_first;
        if let Some(d) = &state.dash_array {
            path.dash_array = Some(d.iter().map(|&l| f(l * scale)).collect());
            path.dash_offset = f(state.dash_offset * scale);
        }
        path.clips = state.clips.clone();
        path.choices = state.choices.clone();
        transform_all(&m, &mut operations);
        path.operations = operations;
        self.paths.push(path);
        Ok(())
    }

    /// How a shape is filled with the pattern, or None when it is not drawn
    /// with it, as one that is being drawn is not in itself
    fn pattern_fill(&mut self, pattern: &Rc<Pattern>, state: &State, shape: &[PathOp]) -> R<Option<PatternFill>> {
        if self.reusing.contains(&pattern.node) || self.drawing.contains(&pattern.node) {
            return Ok(None);
        }
        let Some((cell, matrix)) = pattern.place(&state.matrix, state.viewport, shape) else { return Ok(None) };
        let tile = self.read_tile(pattern, tile_scale(scale_of(&matrix)), pattern.viewport(state.viewport), state)?;
        Ok(Some(PatternFill { pattern: pattern.clone(), tile, cell, matrix, mean: Cell::new(None) }))
    }

    /// What the pattern draws in a tile, read at the scale
    fn read_tile(&mut self, pattern: &Pattern, scale: f64, viewport: [f64; 2], state: &State) -> R<Rc<Tile>> {
        let key = (pattern.node, scale.to_bits(), viewport.map(f64::to_bits));
        if let Some(tile) = self.tiles.get(&key) {
            return Ok(tile.clone());
        }
        let mut base = self.state_of(pattern.node, state)?;
        base.matrix = [scale, 0.0, 0.0, scale, 0.0, 0.0];
        base.viewport = viewport;
        base.choices = Vec::new();
        let matrix = Cell::new(base.matrix);
        let paths = shared(self.draw_apart(pattern.node, base)?);
        self.clip_shapes.extend(paths.iter().cloned());
        let tile = Rc::new(Tile { paths, matrix });
        self.tiles.insert(key, tile.clone());
        Ok(tile)
    }

    /// The state of a mask or a pattern element, which inherits from the
    /// elements it is in, not from the one it is used by. Such an element is
    /// not displayed, and is itself neither moved, faded, clipped nor masked,
    /// as a browser has it.
    fn state_of(&mut self, node: NodeId, state: &State) -> R<State> {
        let mut base = new_state();
        base.paints = state.paints.clone();
        base.gradients = state.gradients.clone();
        base.patterns = state.patterns.clone();
        base.choices = state.choices.clone();
        base.viewport = state.viewport;
        let elements = self.rules.with_ancestors(node);
        self.count_operations(elements.len() as i64)?;
        for element in elements {
            self.count_attributes(element)?;
            let attrs = self.attributes_of(element);
            base = element_state(&base, &mut self.rules, element, &attrs.0)?;
        }
        base.hidden = false;
        base.opacity = 1.0;
        base.matrix = state.matrix;
        Ok(base)
    }

    /// What the children of the element draw in the state, which is not added
    /// to the image
    fn draw_apart(&mut self, node: NodeId, state: State) -> R<Vec<SvgPath>> {
        let before = self.paths.len();
        let outer = std::mem::replace(&mut self.blended, false);
        self.stack.push(Rc::new(state));
        self.reusing.insert(node);
        for &child in &self.node(node).children {
            self.draw(child, false)?;
        }
        self.reusing.remove(&node);
        self.stack.pop();
        if self.blended {
            self.isolate(before); // With what is in it alone
        }
        self.blended = outer;
        Ok(self.paths.split_off(before))
    }

    /// addFilter: what an element drew, the paths since before, as a group that
    /// its filter draws
    fn add_filter(&mut self, state: &State, before: usize) -> R<()> {
        let Some(filter) = self.filter_of(state)? else { return Ok(()) };
        self.count_operations(filter.steps.len() as i64 + clip_operations(&state.clips))?;
        let paths = shared(self.paths.split_off(before));
        self.clip_shapes.extend(paths.iter().cloned());
        let mut path = new_path(Vec::new());
        path.choices = state.choices.clone();
        path.clips = state.clips.clone();
        path.isolated = self.blended;
        path.filter = Some(ElementFilter::new(filter, state.matrix, state.viewport));
        path.group = Some(Group { paths, opacity: 1.0, mask: None, mask_alpha: false });
        self.paths.push(path);
        self.filtered = true;
        Ok(())
    }

    /// The filter of the element, or None for one that is not drawn
    fn filter_of(&mut self, state: &State) -> R<Option<Rc<Filter>>> {
        let id = svg_url_id(&state.filter);
        if id.is_empty() {
            if state.filter.is_empty() {
                return Ok(None);
            }
            let numbers = [state.color_alpha.to_bits(), state.font_size.to_bits()];
            let key = (state.filter.clone(), state.color, numbers);
            if let Some(filter) = self.functions.get(&key) {
                return Ok(filter.clone());
            }
            let filter = filter_functions(state)?.map(Rc::new);
            self.functions.insert(key, filter.clone());
            return Ok(filter);
        }
        if let Some(filter) = self.filters.get(&id) {
            return Ok(filter.clone());
        }
        let mut filter = None;
        if let Some(&node) = self.ids.get(&id)
            && self.node(node).local_name() == "filter"
        {
            let (doc, rules) = (self.doc, &mut self.rules);
            filter = read_filter(doc, node, &state.paints, |id, names| {
                let declarations = rules.stop_declarations(id)?;
                let mut properties = HashMap::new();
                for &name in names {
                    let own = attribute(&doc.nodes[id].attributes, name);
                    let ruled = declarations.iter().filter(|(given, _)| given == name).map(|(_, value)| value.as_str());
                    if let Some(value) = own.into_iter().chain(ruled).last() {
                        properties.insert(name.to_string(), trim_space(value).to_string());
                    }
                }
                Ok(properties)
            })?
            .map(Rc::new);
        }
        self.filters.insert(id, filter.clone());
        Ok(filter)
    }

    /// textCurve: the path of a textPath element, that of its path attribute or
    /// of the shape its href names, read once, and where on it the text starts,
    /// or None for one with no path
    fn text_curve(&mut self, node: NodeId, font_size: f64) -> R<Option<Rc<TextCurve>>> {
        let element = &self.doc.nodes[node].attributes;
        let reversal = trim_space(attribute(element, "side").unwrap_or("")) == "right";
        let data = attribute(element, "path");
        let source = match data {
            Some(_) => node,
            None => match self.ids.get(&svg_href(element)) {
                Some(&source) => source,
                None => return Ok(None),
            },
        };
        let curve = match self.curves.get(&(source, reversal)) {
            Some(curve) => curve.clone(),
            None => {
                let attributes = match data {
                    Some(data) => HashMap::from([("d", data)]),
                    None => attribute_map(&svg_attributes(&self.doc.nodes[source].attributes)),
                };
                let name = if data.is_some() { "path" } else { self.node(source).local_name() };
                let mut operations = shape_operations(name, &attributes)?;
                if let Some(matrix) = attributes.get("transform").and_then(|value| parse_svg_transform(value)) {
                    transform_all(&matrix, &mut operations);
                }
                if reversal {
                    operations = reversed(&operations);
                }
                let mut curve = Curve::new(&operations);
                if let Some(curve) = &mut curve
                    && let Some(given) = attributes.get("pathLength").and_then(|value| parse_svg_length(value))
                    && given > 0.0
                {
                    curve.given = given;
                }
                let curve = curve.map(Rc::new);
                self.curves.insert((source, reversal), curve.clone());
                curve
            }
        };
        let Some(curve) = curve else { return Ok(None) };
        let mut start = 0.0;
        let offset = trim_space(short(attribute(element, "startOffset").unwrap_or("")));
        if let Some(percent) = offset.strip_suffix('%') {
            if let Some(value) = parse_go_float(percent, false) {
                start = value / 100.0 * curve.length;
            }
        } else {
            let value = svg_text_length(Some(offset), font_size);
            if !value.is_nan() {
                start = if curve.given > 0.0 { value * curve.length / curve.given } else { value };
            }
        }
        if !start.is_finite() {
            start = 0.0;
        }
        Ok(Some(Rc::new(TextCurve { curve, start })))
    }

    /// The picture of an image element, read once however many have it, or
    /// None for one that is not drawn: a file or an address outside the SVG,
    /// which is not opened, or data that is not a picture that can be read
    fn read_picture(&mut self, node: NodeId) -> R<Option<Rc<PictureData>>> {
        if let Some(picture) = self.picture_of_node.get(&node) {
            return Ok(picture.clone());
        }
        let href = svg_href_value(&self.node(node).attributes);
        let picture = match self.pictures.get(href) {
            Some(picture) => picture.clone(),
            None => {
                let mut picture = None;
                if let Some(buf) = data_of(href)
                    && let Some(pixels) = pixels_of(&buf)
                {
                    self.pixels += pixels;
                    if self.pixels > MAX_SVG_PIXELS {
                        return Err(format!("The pictures of the SVG have more than {MAX_SVG_PIXELS} pixels."));
                    }
                    picture = picture_of(&buf);
                }
                self.pictures.insert(href, picture.clone());
                picture
            }
        };
        self.picture_of_node.insert(node, picture.clone());
        Ok(picture)
    }

    /// The picture of an image element added: in its x, y, width and height,
    /// one of which is in proportion to the other when it is not given, or its
    /// pixels when neither is, as its preserveAspectRatio fits it there. A JPEG
    /// is turned as its Exif orientation says.
    fn add_picture(&mut self, node: NodeId, state: &State, attributes: &HashMap<&str, &str>) -> R<()> {
        let m = state.matrix;
        if state.hidden || state.invisible || determinant(&m) == 0.0 {
            return Ok(());
        }
        let Some(data) = self.read_picture(node)? else { return Ok(()) };
        let (mut across, mut down) = (f64::from(data.image.pixel_width), f64::from(data.image.pixel_height));
        if data.image.orientation >= 5 {
            (across, down) = (down, across);
        }
        let get = |name: &str| attributes.get(name).copied();
        let (width, height) = (given_length(get("width")), given_length(get("height")));
        let x = viewport_length(get("x"), state.viewport[0], 0.0);
        let y = viewport_length(get("y"), state.viewport[1], 0.0);
        let mut w = viewport_length(Some(width), state.viewport[0], -1.0);
        let mut h = viewport_length(Some(height), state.viewport[1], -1.0);
        if width.is_empty() {
            w = if height.is_empty() { across } else { (h * across) / down };
        }
        if height.is_empty() {
            h = (w * down) / across;
        }
        if !(w > 0.0 && h > 0.0) {
            return Ok(());
        }
        let (sx, sy, tx, ty) = fit(&[0.0, 0.0, across, down], w, h, get("preserveAspectRatio").unwrap_or(""));
        across *= sx;
        down *= sy;
        let mut drawn = state.clone();
        if across > w * 1.000001 || down > h * 1.000001 {
            // Sliced, and cut off whatever its overflow, as in a browser
            self.clip_to_viewport(&mut drawn, x, y, w, h)?;
        }
        let mut b = Builder::default();
        b.move_to(x + tx, y + ty);
        b.line_to(x + tx + across, y + ty);
        b.line_to(x + tx + across, y + ty + down);
        b.line_to(x + tx, y + ty + down);
        b.close_path();
        self.count_operations(b.operations.len() as i64 + clip_operations(&drawn.clips))?;
        transform_all(&m, &mut b.operations);
        let mut path = new_path(b.operations); // Its bounding box
        path.fill_alpha = state.opacity;
        path.clips = drawn.clips;
        path.choices = drawn.choices;
        let matrix = multiply(&m, &[across, 0.0, 0.0, down, x + tx, y + ty]);
        path.picture = Some(Picture { data, matrix });
        self.paths.push(path);
        Ok(())
    }

    /// addText: the text element as a path of no operations, unless it has
    /// no text or its transform flattens it
    fn add_text(&mut self, node: NodeId, state: &State, attributes: &HashMap<&str, &str>) -> R<()> {
        let text = self.read_text(node, state, attributes)?;
        let mut empty = true;
        let mut count = 0;
        for run in &text.runs {
            if !run.text.is_empty() {
                empty = false;
            }
            count += clip_operations(&state.clips);
            if !self.reusing.is_empty() {
                count += 1 + rune_count(&run.text);
            }
        }
        self.count_operations(count)?;
        let m = state.matrix;
        if empty || m[0] * m[3] - m[1] * m[2] == 0.0 {
            return Ok(());
        }
        let mut path = new_path(Vec::new());
        path.text = Some(Rc::new(RefCell::new(text)));
        path.clips = state.clips.clone();
        path.choices = state.choices.clone();
        self.paths.push(path);
        Ok(())
    }

    /// readText: the runs of the text element and of its tspans, its spaces
    /// collapsed
    fn read_text(&mut self, node: NodeId, state: &State, attributes: &HashMap<&str, &str>) -> R<SvgText> {
        let mut text = SvgText::new(state.matrix, state.viewport);
        let mut pending = new_pending();
        let depth = self.stack.len() + self.tspans;
        self.add_runs(&mut text, node, state, attributes, &mut pending, depth)?;
        if text.languages {
            text.keep_runs();
        }
        text.collapse_spaces();
        Ok(text)
    }

    /// addRuns: a run of each text of the element, in the order of the
    /// document, and those of its tspans and links; a title or a desc is not
    /// drawn
    fn add_runs(
        &mut self,
        text: &mut SvgText,
        node: NodeId,
        state: &State,
        attributes: &HashMap<&str, &str>,
        pending: &mut [f64; 4],
        depth: usize,
    ) -> R<()> {
        if depth > MAX_SVG_DEPTH {
            return Err(depth_error());
        }
        if self.clipping {
            self.count_operations(1)?;
        }
        let get = |n: &str| attributes.get(n).copied();
        let m = TextMove {
            choices: state.choices.clone(),
            at: [
                svg_text_length(get("x"), state.font_size),
                svg_text_length(get("y"), state.font_size),
                svg_text_length(get("dx"), state.font_size),
                svg_text_length(get("dy"), state.font_size),
            ],
        };
        apply_move(&m, pending);
        text.moves.get_or_insert_with(Vec::new).push(m);
        for item in self.node(node).content() {
            let item = match item {
                crate::xml_parser::Content::Text(t) => {
                    let mut run = TextRun {
                        text: t.to_string(),
                        x: pending[0],
                        y: pending[1],
                        dx: pending[2],
                        dy: pending[3],
                        font_size: state.font_size,
                        weight: state.font_weight,
                        italic: state.italic,
                        family: state.font_family,
                        anchor: state.text_anchor,
                        baseline: state.baseline,
                        fill: state.fill,
                        stroke: state.stroke,
                        fill_alpha: drawn_fill_alpha(state),
                        stroke_alpha: drawn_stroke_alpha(state),
                        stroke_width: state.stroke_width,
                        fill_gradient: state.fill_gradient.clone(),
                        stroke_gradient: state.stroke_gradient.clone(),
                        fill_pattern: None,
                        stroke_pattern: None,
                        stroke_first: state.stroke_first,
                        line_join: state.line_join,
                        miter_limit: state.miter_limit,
                        invisible: false,
                        choices: state.choices.clone(),
                        moves: text.moves.take(),
                        read: String::new(),
                        px: 0.0,
                        py: 0.0,
                        width: 0.0,
                        font: None,
                        curve: text.curve.clone(),
                        letters: Vec::new(),
                    };
                    if state.fill_current {
                        run.fill = state.color;
                    }
                    if state.stroke_current {
                        run.stroke = state.color;
                        run.stroke_gradient = None;
                    }
                    if !state.invisible && !self.clipping {
                        // The size of the text is known once its font is: until
                        // then, a box of about it is for how large the tile is
                        // read
                        let mut b = Builder::default();
                        b.move_to(0.0, 0.0);
                        b.line_to(state.font_size * 0.5 * (1 + rune_count(t)) as f64, state.font_size);
                        let mut read = |pattern: &Rc<Pattern>| {
                            // The pattern is as deep as the tspan
                            let tspans = std::mem::replace(&mut self.tspans, depth - self.stack.len());
                            let fill = self.pattern_fill(pattern, state, &b.operations);
                            self.tspans = tspans;
                            fill
                        };
                        if let Some(pattern) = &state.fill_pattern
                            && let Some(fill) = read(pattern)?
                        {
                            run.fill_pattern = Some(fill);
                            run.fill = BLACK; // Not drawn: the pattern is
                            run.fill_alpha = f(state.fill_opacity * state.opacity);
                        }
                        if let Some(pattern) = &state.stroke_pattern
                            && state.stroke_width > 0.0
                            && let Some(stroke) = read(pattern)?
                        {
                            run.stroke_pattern = Some(stroke);
                            run.stroke = BLACK;
                            run.stroke_alpha = f(state.stroke_opacity * state.opacity);
                        }
                    }
                    if state.invisible {
                        run.fill = NONE;
                        run.stroke = NONE;
                        run.invisible = true;
                    }
                    *pending = new_pending();
                    text.runs.push(run);
                    continue;
                }
                crate::xml_parser::Content::Node(n) => n,
            };
            let child = self.node(item);
            let on_path = child.local_name() == "textPath";
            if child.local_name() != "tspan" && child.local_name() != "a" && (!on_path || text.curve.is_some()) {
                continue; // A title or a desc is not drawn
            }
            if !self.reusing.is_empty() || self.clipping {
                self.count_attributes(item)?;
            }
            let child_order = svg_attributes(&child.attributes);
            let mut child_state = element_state(state, &mut self.rules, item, &child_order)?;
            child_state.matrix = state.matrix; // A tspan has no transform
            if !self.clipping {
                text.languages = text.languages || attribute(&child.attributes, "systemLanguage").is_some();
                child_state.choices = self.with_language(item, &child_state.choices);
            }
            if child_state.hidden {
                continue;
            }
            if on_path {
                text.curve = self.text_curve(item, child_state.font_size)?;
                if text.curve.is_some() {
                    // It has no x, y, dx and dy
                    let read = self.add_runs(text, item, &child_state, &HashMap::new(), pending, depth + 1);
                    text.curve = None;
                    read?;
                }
                continue;
            }
            self.add_runs(text, item, &child_state, &attribute_map(&child_order), pending, depth + 1)?;
        }
        Ok(())
    }

    fn with_language(&mut self, node: NodeId, choices: &[Choice]) -> Vec<Choice> {
        let Some(value) = attribute(&self.node(node).attributes, "systemLanguage") else { return choices.to_vec() };
        let test = match self.tests.get(&node) {
            Some(t) => t.clone(),
            None => {
                let t = Rc::new(RefCell::new(Switch { languages: vec![Some(svg_languages(value))], chosen: -1 }));
                self.tests.insert(node, t.clone());
                self.all_switches.push(t.clone());
                t
            }
        };
        with_choice(choices, Choice { of: test, child: 0 })
    }

    fn draw_switch(&mut self, node: NodeId) -> R<()> {
        let (choice, children) = match self.switches.get(&node) {
            Some(c) => c.clone(),
            None => {
                let c = self.new_switch(node);
                self.switches.insert(node, c.clone());
                self.all_switches.push(c.0.clone());
                c
            }
        };
        let choices = self.stack.last().unwrap().choices.clone();
        for (i, &child) in children.iter().enumerate() {
            self.top().choices = with_choice(&choices, Choice { of: choice.clone(), child: i });
            self.draw(child, false)?;
        }
        Ok(())
    }

    fn new_switch(&self, node: NodeId) -> (Rc<RefCell<Switch>>, Vec<NodeId>) {
        let mut s = Switch { languages: Vec::new(), chosen: -1 };
        let mut children = Vec::new();
        for &child in &self.node(node).children {
            let c = self.node(child);
            if !DRAWN.contains(&c.local_name()) || attribute(&c.attributes, "requiredExtensions").is_some() {
                continue;
            }
            children.push(child);
            match attribute(&c.attributes, "systemLanguage") {
                None => {
                    s.languages.push(None);
                    break;
                }
                Some(v) => s.languages.push(Some(svg_languages(v))),
            }
        }
        (Rc::new(RefCell::new(s)), children)
    }

    fn clip(&mut self, state: &mut State) -> R<()> {
        let Some(clip_path) = self.ids.get(&state.clip_path).copied() else { return Ok(()) };
        let cp = self.node(clip_path);
        if cp.local_name() != "clipPath"
            || trim_space(attribute(&cp.attributes, "clipPathUnits").unwrap_or("")) == "objectBoundingBox"
        {
            return Ok(());
        }
        self.count_attributes(clip_path)?;
        let mut start = new_state();
        start.matrix = state.matrix;
        let mut base = element_state(&start, &mut self.rules, clip_path, &svg_attributes(&cp.attributes))?;
        base.hidden = false;
        let mut clip = new_path(Vec::new());
        let mut shapes: Vec<Vec<PathOp>> = Vec::new();
        let mut texts: Vec<Clip> = Vec::new();
        let mut read = 0; // What is read of the texts
        for &child in &cp.children {
            self.count_attributes(child)?;
            let c = self.node(child);
            let mut order = svg_attributes(&c.attributes);
            let mut shape = element_state(&base, &mut self.rules, child, &order)?;
            let mut name = c.local_name();
            let mut node = child;
            if name == "use" {
                let Some(target) = self.ids.get(&svg_href(&c.attributes)).copied() else { continue };
                self.count_attributes(target)?;
                let get = |n: &str| order.iter().find(|(k, _)| *k == n).map(|(_, v)| *v);
                shape.matrix =
                    multiply(&shape.matrix, &translate(parse_svg_coordinate(get("x")), parse_svg_coordinate(get("y"))));
                let t = self.node(target);
                order = svg_attributes(&t.attributes);
                shape = element_state(&shape, &mut self.rules, target, &order)?;
                name = t.local_name();
                node = target;
            }
            if shape.hidden || shape.invisible {
                continue;
            }
            if name == "text" {
                if self.with_text {
                    self.clipping = true;
                    let text = self.read_text(node, &shape, &attribute_map(&order));
                    self.clipping = false;
                    let text = text?;
                    read += text.operations();
                    let m = shape.matrix;
                    if text.clips() && m[0] * m[3] - m[1] * m[2] != 0.0 {
                        let mut part = new_path(Vec::new());
                        part.text = Some(Rc::new(RefCell::new(text)));
                        texts.push(Rc::new(RefCell::new(part)));
                    }
                }
                continue;
            }
            let map = attribute_map(&order);
            let mut operations = shape_operations(name, &map)?;
            if operations.is_empty() {
                continue;
            }
            transform_all(&shape.matrix, &mut operations);
            shapes.push(operations);
            clip.even_odd = shape.clip_even_odd;
        }
        let n = shapes.len();
        let shapes_count = n;
        for mut operations in shapes {
            if n > 1 {
                clip.even_odd = false;
                if area(&operations) < 0.0 {
                    operations = reversed(&operations);
                }
            }
            clip.operations.extend(operations);
        }
        self.count_operations(cp.children.len() as i64 + clip.operations.len() as i64 + read)?;
        // A text cannot be in one path with shapes: the texts of a clip path
        // with shapes too are left out
        if shapes_count == 0 {
            clip.parts = texts.clone();
            clip.glyphs = read;
            self.clip_shapes.extend(texts);
        }
        if clip.operations.is_empty() && clip.parts.is_empty() {
            state.hidden = true;
            return Ok(());
        }
        self.add_clip(state, clip);
        Ok(())
    }

    /// What an element drew, the paths since before, made a group that its
    /// mask fades: what the mask element draws, in the user space of the
    /// element, inside its x, y, width and height, by its luminosity, or by
    /// its alpha for a mask-type of alpha. A mask that is not there, or that
    /// is being drawn, is left out; one that draws nothing hides the element.
    /// The mask is read again for each element it masks, and counted as an
    /// element drawn again is. The bounding box of an element with text is not
    /// known until its fonts are: a mask in objectBoundingBox units is then not
    /// cut to its x, y, width and height, and one whose content is in those
    /// units is left out.
    fn mask(&mut self, state: &State, before: usize) -> R<()> {
        let Some(node) = self.ids.get(&state.mask).copied() else { return Ok(()) };
        if self.node(node).local_name() != "mask" || self.reusing.contains(&node) || self.drawing.contains(&node) {
            return Ok(());
        }
        let mut base = self.state_of(node, state)?;
        let attrs = self.attributes_of(node);
        let get = |name: &str| attrs.1.get(name).copied();
        let alpha = base.mask_alpha;
        let user_space = trim_space(get("maskUnits").unwrap_or("")) == "userSpaceOnUse";
        let in_box = trim_space(get("maskContentUnits").unwrap_or("")) == "objectBoundingBox";
        // The x, y, width and height of the bounding box
        let mut bx = None;
        if !user_space || in_box {
            let mut operations = Vec::new();
            let known = self.paths[before..].iter().all(|path| add_operations(path, &mut operations));
            self.count_operations(operations.len() as i64)?;
            if known {
                bx = bounding_box(&mut operations, &state.matrix);
            }
        }
        if in_box && bx.is_none() {
            return Ok(());
        }
        let [vw, vh] = state.viewport;
        let region = if user_space {
            let x = viewport_length(get("x"), vw, -0.1 * vw);
            let y = viewport_length(get("y"), vh, -0.1 * vh);
            let w = viewport_length(get("width"), vw, 1.2 * vw);
            let h = viewport_length(get("height"), vh, 1.2 * vh);
            ((vw > 0.0 && vh > 0.0) || (w > 0.0 && h > 0.0)).then_some([x, y, w, h])
        } else {
            let part = |name: &str, given: f64| fraction(get(name).unwrap_or(""), given);
            bx.map(|b| {
                [
                    b[0] + part("x", -0.1) * b[2],
                    b[1] + part("y", -0.1) * b[3],
                    part("width", 1.2) * b[2],
                    part("height", 1.2) * b[3],
                ]
            })
        };
        let group = self.paths.split_off(before);
        if let Some([x, y, w, h]) = region {
            if !(w > 0.0 && h > 0.0) {
                return Ok(()); // Nothing is inside the mask
            }
            self.clip_to_viewport(&mut base, x, y, w, h)?;
        }
        if in_box && let Some(b) = bx {
            base.matrix = multiply(&base.matrix, &[b[2], 0.0, 0.0, b[3], b[0], b[1]]);
            base.viewport = [1.0, 1.0];
        }
        let mask = self.draw_apart(node, base)?;
        if mask.is_empty() {
            return Ok(());
        }
        let (paths, mask) = (shared(group), shared(mask));
        self.clip_shapes.extend(paths.iter().chain(&mask).cloned());
        let mut path = new_path(Vec::new());
        path.choices = state.choices.clone();
        path.group = Some(Group { paths, opacity: 1.0, mask: Some(mask), mask_alpha: alpha });
        path.isolated = self.blended;
        self.paths.push(path);
        Ok(())
    }

    fn add_clip(&mut self, state: &mut State, clip: SvgPath) {
        let c = Rc::new(RefCell::new(clip));
        self.clip_shapes.push(c.clone());
        let mut clips = state.clips.clone();
        clips.push(c);
        state.clips = clips;
    }

    fn clip_to_viewport(&mut self, state: &mut State, x: f64, y: f64, w: f64, h: f64) -> R<()> {
        let mut b = Builder::default();
        b.rectangle(x, y, w, h);
        transform_all(&state.matrix, &mut b.operations);
        let n = b.operations.len() as i64;
        self.add_clip(state, new_path(b.operations));
        self.count_operations(n)
    }

    fn enter_viewport(
        &mut self,
        state: &mut State,
        attributes: &HashMap<&str, &str>,
        size: &(String, String),
    ) -> R<()> {
        if state.overflow.is_empty() {
            state.overflow = "hidden".into();
        }
        let get = |n: &str| attributes.get(n).copied();
        let width = if !size.0.is_empty() { size.0.clone() } else { get("width").unwrap_or("").to_string() };
        let height = if !size.1.is_empty() { size.1.clone() } else { get("height").unwrap_or("").to_string() };
        let mut w = viewport_length(Some(&width), state.viewport[0], state.viewport[0]);
        let mut h = viewport_length(Some(&height), state.viewport[1], state.viewport[1]);
        let x = viewport_length(get("x"), state.viewport[0], 0.0);
        let y = viewport_length(get("y"), state.viewport[1], 0.0);
        let mut m = translate(x, y);
        let bx = parse_svg_numbers(get("viewBox").unwrap_or(""));
        let fitted = bx.as_ref().is_some_and(|b| b.len() == 4);
        if fitted && w == 0.0 && width.is_empty() {
            w = bx.as_ref().unwrap()[2];
        }
        if fitted && h == 0.0 && height.is_empty() {
            h = bx.as_ref().unwrap()[3];
        }
        if (fitted && (bx.as_ref().unwrap()[2] <= 0.0 || bx.as_ref().unwrap()[3] <= 0.0))
            || (!width.is_empty() && w <= 0.0)
            || (!height.is_empty() && h <= 0.0)
        {
            state.hidden = true;
            return Ok(());
        }
        if !state.hidden && w > 0.0 && h > 0.0 && clips_overflow(state) {
            self.clip_to_viewport(state, x, y, w, h)?;
        }
        if !fitted {
            state.viewport = [w, h];
            state.matrix = multiply(&state.matrix, &m);
            return Ok(());
        }
        let b = bx.unwrap();
        let (sx, sy, tx, ty) = fit(&b, w, h, get("preserveAspectRatio").unwrap_or(""));
        m = multiply(&m, &[sx, 0.0, 0.0, sy, tx, ty]);
        m = multiply(&m, &translate(-b[0], -b[1]));
        state.viewport = [b[2], b[3]];
        state.matrix = multiply(&state.matrix, &m);
        Ok(())
    }

    fn draw_markers(&mut self, state: &State, points: &[(f64, f64, f64)]) -> R<()> {
        let last = points.len() - 1;
        for (i, &point) in points.iter().enumerate() {
            if i == 0 {
                self.draw_marker(&state.marker_start, state, point, true)?;
            }
            if i > 0 && i < last {
                self.draw_marker(&state.marker_mid, state, point, false)?;
            }
            if i == last {
                self.draw_marker(&state.marker_end, state, point, false)?;
            }
        }
        Ok(())
    }

    fn draw_marker(&mut self, id: &str, state: &State, vertex: (f64, f64, f64), start: bool) -> R<()> {
        if id.is_empty() {
            return Ok(());
        }
        let Some(marker) = self.ids.get(id).copied() else { return Ok(()) };
        let mk = self.node(marker);
        if mk.local_name() != "marker" || self.reusing.contains(&marker) {
            return Ok(());
        }
        let a = &mk.attributes;
        let mut orient = trim_space(attribute(a, "orient").unwrap_or(""));
        let mut angle = 0.0;
        if orient == "auto" {
            angle = vertex.2;
        } else if orient == "auto-start-reverse" {
            angle = if start { vertex.2 + 180.0 } else { vertex.2 };
        } else {
            if let Some(o) = orient.strip_suffix("deg") {
                orient = o;
            }
            if let Some(n) = parse_float64(trim_space(orient)).filter(|n| n.is_finite()) {
                angle = n;
            }
        }
        let mut units = 1.0;
        if trim_space(attribute(a, "markerUnits").unwrap_or("")) != "userSpaceOnUse" {
            units = state.stroke_width;
        }
        let width = marker_size(attribute(a, "markerWidth"));
        let height = marker_size(attribute(a, "markerHeight"));
        if width == 0.0 || height == 0.0 {
            return Ok(());
        }
        let (mut sx, mut sy) = (1.0, 1.0);
        let mut viewport = [0.0, 0.0, width, height];
        if let Some(b) = parse_svg_numbers(attribute(a, "viewBox").unwrap_or("")).filter(|b| b.len() == 4) {
            if b[2] <= 0.0 || b[3] <= 0.0 {
                return Ok(());
            }
            let (fx, fy, tx, ty) = fit(&b, width, height, attribute(a, "preserveAspectRatio").unwrap_or(""));
            sx = fx;
            sy = fy;
            viewport = [b[0] - tx / sx, b[1] - ty / sy, width / sx, height / sy];
        }
        let radians = angle * 0.017453292519943295;
        let (cos, sin) = (trig::cos(radians), trig::sin(radians));
        let mut m = multiply(&state.matrix, &[cos, sin, -sin, cos, vertex.0, vertex.1]);
        m = multiply(&m, &[units * sx, 0.0, 0.0, units * sy, 0.0, 0.0]);
        m = multiply(
            &m,
            &translate(-parse_svg_coordinate(attribute(a, "refX")), -parse_svg_coordinate(attribute(a, "refY"))),
        );
        let mut base = new_state();
        base.paints = state.paints.clone();
        base.gradients = state.gradients.clone();
        base.patterns = state.patterns.clone();
        base.clips = state.clips.clone();
        base.choices = state.choices.clone();
        base.matrix = m;
        self.stack.push(Rc::new(base));
        self.reusing.insert(marker);
        self.marker = Some(viewport);
        let r = self.draw(marker, true);
        self.reusing.remove(&marker);
        self.stack.pop();
        r
    }

    fn read_size(&mut self, attributes: &HashMap<&str, &str>, state: &mut State) {
        let get = |n: &str| attributes.get(n).copied().unwrap_or("");
        let s = &mut self.size;
        s.w = parse_length(get("width"));
        s.h = parse_length(get("height"));
        s.view_box =
            attributes.get("viewBox").or_else(|| attributes.get("viewbox")).map(|s| s.to_string()).unwrap_or_default();
        s.preserve_aspect_ratio = get("preserveAspectRatio").to_string();
        s.in_units =
            s.view_box.is_empty() && s.w > 0.0 && s.h > 0.0 && (has_unit(get("width")) || has_unit(get("height")));
        state.viewport = [s.w, s.h];
        if s.in_units {
            state.viewport = [f(s.w / SVG_PIXEL), f(s.h / SVG_PIXEL)];
        }
        if let Some(b) = parse_svg_numbers(&s.view_box).filter(|b| b.len() == 4) {
            state.viewport = [b[2], b[3]];
        }
    }
}

/// The operations taken back to the user space of the matrix, and their
/// bounding box there, its x, y, width and height, or None for one of no width
/// or height
fn bounding_box(operations: &mut [PathOp], matrix: &Matrix) -> Option<[f64; 4]> {
    if determinant(matrix) == 0.0 {
        return None;
    }
    transform_all(&inverse(matrix), operations);
    let (x0, y0, x1, y1) = bounds(operations)?;
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
}

/// Copies of the operations of the path added, and of those in an element
/// with a mask, or false for a text, whose size is not known before its font
/// is
fn add_operations(path: &SvgPath, operations: &mut Vec<PathOp>) -> bool {
    if path.text.is_some() {
        return false;
    }
    operations.extend(path.operations.iter().cloned());
    path.group.iter().flat_map(|g| &g.paths).all(|p| add_operations(&p.borrow(), operations))
}

pub(crate) fn is_gradient(n: &crate::xml_parser::XmlNode) -> bool {
    n.local_name() == "linearGradient" || n.local_name() == "radialGradient"
}

fn choose(choice: &mut Switch, language: &str) {
    choice.chosen = choice
        .languages
        .iter()
        .position(|l| l.as_ref().is_none_or(|l| l.iter().any(|x| x == language)))
        .map_or(-1, |p| p as i64);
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

    fn moves(&mut self, moves: &Option<Vec<TextMove>>) -> Option<Vec<TextMove>> {
        moves.as_ref().map(|ms| ms.iter().map(|m| TextMove { at: m.at, choices: self.choices(&m.choices) }).collect())
    }

    fn runs(&mut self, runs: &[TextRun]) -> Vec<TextRun> {
        runs.iter()
            .map(|r| {
                let mut run = r.clone();
                run.choices = self.choices(&r.choices);
                run.moves = self.moves(&r.moves);
                run.fill_pattern = r.fill_pattern.as_ref().map(|p| self.pattern(p));
                run.stroke_pattern = r.stroke_pattern.as_ref().map(|p| self.pattern(p));
                run
            })
            .collect()
    }

    fn text(&mut self, t: &Rc<RefCell<SvgText>>) -> Rc<RefCell<SvgText>> {
        if let Some(c) = self.texts.get(&Rc::as_ptr(t)) {
            return c.clone();
        }
        let b = t.borrow();
        let runs = self.runs(&b.runs);
        let moves = self.moves(&b.moves);
        let all = b.all.as_ref().map(|a| self.runs(a));
        let c = Rc::new(RefCell::new(SvgText {
            matrix: b.matrix,
            viewport: b.viewport,
            runs,
            moves,
            languages: b.languages,
            all,
            curve: None,
        }));
        self.texts.insert(Rc::as_ptr(t), c.clone());
        c
    }

    fn tile(&mut self, t: &Rc<Tile>) -> Rc<Tile> {
        if let Some(c) = self.tiles.get(&Rc::as_ptr(t)) {
            return c.clone();
        }
        let paths = t.paths.iter().map(|c| self.clip(c)).collect();
        let c = Rc::new(Tile { paths, matrix: t.matrix.clone() });
        self.tiles.insert(Rc::as_ptr(t), c.clone());
        c
    }

    fn pattern(&mut self, p: &PatternFill) -> PatternFill {
        PatternFill { tile: self.tile(&p.tile), ..p.clone() }
    }

    fn path(&mut self, p: &SvgPath) -> SvgPath {
        let mut path = p.clone();
        path.pattern = p.pattern.as_ref().map(|p| self.pattern(p));
        path.stroke_pattern = p.stroke_pattern.as_ref().map(|p| self.pattern(p));
        path.clips = p.clips.iter().map(|c| self.clip(c)).collect();
        path.choices = self.choices(&p.choices);
        path.text = p.text.as_ref().map(|t| self.text(t));
        path.parts = p.parts.iter().map(|c| self.clip(c)).collect();
        path.group = p.group.as_ref().map(|g| Group {
            paths: g.paths.iter().map(|c| self.clip(c)).collect(),
            opacity: g.opacity,
            mask: g.mask.as_ref().map(|m| m.iter().map(|c| self.clip(c)).collect()),
            mask_alpha: g.mask_alpha,
        });
        path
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

/// An SVG read into its paths. A linearGradient or radialGradient fill or
/// stroke is drawn as a gradient of the PDF, a shading, whose stops of
/// different opacities fade it through a soft mask; the stroke of a text
/// is drawn as a gradient or a pattern in a soft mask. A <mask> fades what its element
/// draws, as one group, by the luminosity or, with a mask-type of alpha, the alpha of what is in it, in its
/// maskUnits and maskContentUnits. A <pattern> fills or strokes as a tiling
/// pattern of the PDF, with its units, transform, viewBox and what it takes by
/// href; tiles of less than a tenth of a point are not drawn. An <image>
/// draws the PNG, JPEG or BMP picture that is in the file itself, a data URL in
/// base64, but for a JPEG in CMYK: the files and addresses an SVG names are not
/// opened, and PNG and BMP pictures of more than 50,000,000 pixels in all are
/// refused. An opacity fades what an element draws as
/// one group too, but for the fill and the stroke of one shape, each faded by
/// itself. Elements are styled by their attributes, a style attribute and the
/// rules of a <style> element, wherever it is, for the names of elements, ids,
/// classes and *, one or several together, in others or, with >, directly in
/// them; an @media and the like are left out, and so is a value of a property
/// of more than 4096 bytes. A <textPath> places the letters of
/// its text along the path its href names, or that of its path attribute, by its
/// startOffset and its side, and those past the ends of the path are not drawn.
/// A <filter> draws shadows, blurs and changes of color: its feGaussianBlur,
/// feDropShadow, feOffset, feFlood, feComposite, feMerge, feMorphology, feBlend,
/// feColorMatrix and feComponentTransfer; and so do all the functions of a filter
/// property, such as drop-shadow, blur, grayscale and sepia. A change of color
/// changes the colors of the shapes, the texts and the pictures, and none becomes
/// a picture for it: a JPEG stays in the PDF as it is, drawn through a function.
/// An alpha made of the colors, as by luminanceToAlpha, is not drawn. What is
/// blurred is a picture under the element or over it, of 72 to 360 pixels to the
/// inch, and the element itself is drawn as it is without one.
/// The steps of other kinds are left out, an element that would not be drawn
/// without them is drawn as it is, and so is a picture blurred in its own
/// colors. An image with more shadows and blurs than can be drawn in some
/// seconds has coarser ones, and then the PDF is not completed. The
/// mix-blend-mode of an element mixes it with what is under it in the image, not
/// with what is on the page under the image, and up to the element it is in that
/// has an opacity, a clip-path, a mask, a filter, a blend mode or the isolation
/// isolate, as in a browser; plus-lighter, and the blend mode of a tspan, are
/// not drawn, and what a filter blurs in its own colors is blurred without blend
/// modes.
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
        let source =
            if options.text { std::borrow::Cow::Borrowed(svg) } else { std::borrow::Cow::Owned(svg_without_text(svg)) };
        let doc = crate::xml_parser::parse_xml_skipping_doctype(&source).map_err(|e| format!("parsing SVG: {e}"))?;
        let mut r = Reader {
            doc: &doc,
            rules: StyleSheet::of(&doc),
            stack: Vec::new(),
            root: true,
            ids: HashMap::new(),
            reusing: HashSet::new(),
            reused: 0,
            use_size: Default::default(),
            counted: 0,
            attribute_text: 0,
            drawing: HashSet::new(),
            marker: None,
            switches: HashMap::new(),
            tests: HashMap::new(),
            attribute_cache: HashMap::new(),
            paths: Vec::new(),
            clip_shapes: Vec::new(),
            blended: false,
            all_switches: Vec::new(),
            size: ImageSize::default(),
            with_text: options.text,
            clipping: false,
            tspans: 0,
            shading_pieces: 0,
            tiles: HashMap::new(),
            pictures: HashMap::new(),
            picture_of_node: HashMap::new(),
            pixels: 0,
            filters: HashMap::new(),
            functions: HashMap::new(),
            filtered: false,
            curves: HashMap::new(),
        };
        r.read(doc.root)?;
        let size = std::mem::take(&mut r.size);
        let mut image = SvgImage {
            x: 0.0,
            y: 0.0,
            w: size.w,
            h: size.h,
            paths: r.paths,
            clip_shapes: r.clip_shapes,
            switches: r.all_switches,
            shading_pieces: r.shading_pieces,
            filtered: r.filtered,
            scaled: Rc::default(),
            recolored: Rc::default(),
            tiles: r.tiles.into_values().collect(),
        };
        image.process_paths(&size)?;
        Ok(image)
    }

    fn process_paths(&mut self, s: &ImageSize) -> Result<(), String> {
        if s.view_box.is_empty() && !s.in_units {
            return Ok(());
        }
        let bx: Vec<f64> = if s.in_units {
            vec![0.0, 0.0, f(self.w / SVG_PIXEL), f(self.h / SVG_PIXEL)]
        } else {
            let list = parse_svg_numbers(&s.view_box)
                .filter(|l| l.len() == 4)
                .ok_or_else(|| format!("Invalid SVG viewBox {}: four numbers are needed.", quote(&s.view_box)))?;
            let b: Vec<f64> = list.iter().map(|&v| f(v)).collect();
            if b[2] <= 0.0 || b[3] <= 0.0 {
                return Err(format!(
                    "Invalid SVG viewBox {}: its width and height have to be above zero.",
                    quote(&s.view_box)
                ));
            }
            b
        };
        if self.w == 0.0 && self.h == 0.0 {
            self.w = bx[2];
            self.h = bx[3];
        } else if self.w == 0.0 {
            self.w = f(f(self.h * bx[2]) / bx[3]);
        } else if self.h == 0.0 {
            self.h = f(f(self.w * bx[3]) / bx[2]);
        }
        let (mut sx, mut sy, mut tx, mut ty) = (f(self.w / bx[2]), f(self.h / bx[3]), 0.0, 0.0);
        let mut fs = fields(&s.preserve_aspect_ratio);
        if fs.first() == Some(&"defer") {
            fs.remove(0);
        }
        let mut align = fs.first().copied().unwrap_or("xMidYMid");
        let uniform = align != "none" && sx != sy;
        if uniform {
            let scale = if fs.len() > 1 && fs[1] == "slice" { sx.max(sy) } else { sx.min(sy) };
            sx = scale;
            sy = scale;
            if align.len() != 8 {
                align = "xMidYMid";
            }
            let b = align.as_bytes();
            let part = |from: usize, to: usize| String::from_utf8_lossy(&b[from..to]).into_owned();
            tx = align_offset(&part(1, 4), f(self.w - f(bx[2] * scale)));
            ty = align_offset(&part(5, 8), f(self.h - f(bx[3] * scale)));
        }
        let stroke_scale = f((sx * sy).sqrt());
        let (w, h) = (self.w, self.h);
        let fitted = if uniform {
            [sx, 0.0, 0.0, sy, f(-bx[0] * sx) + tx, f(-bx[1] * sy) + ty]
        } else {
            let (ax, ay) = (f(w / bx[2]), f(h / bx[3]));
            [ax, 0.0, 0.0, ay, -f(bx[0] * ax), -f(bx[1] * ay)]
        };
        for tile in &self.tiles {
            tile.matrix.set(multiply(&fitted, &tile.matrix.get()));
        }
        let process = |path: &mut SvgPath| {
            path.stroke_width = f(path.stroke_width * stroke_scale);
            if let Some(d) = &mut path.dash_array {
                for l in d.iter_mut() {
                    *l = f(*l * stroke_scale);
                }
                path.dash_offset = f(path.dash_offset * stroke_scale);
            }
            if let Some(text) = &path.text {
                let mut text = text.borrow_mut();
                let m = text.matrix;
                let (mut ax, mut ay, mut ox, mut oy) = (f(w / bx[2]), f(h / bx[3]), 0.0, 0.0);
                if uniform {
                    ax = sx;
                    ay = sy;
                    ox = tx;
                    oy = ty;
                }
                text.matrix =
                    [m[0] * ax, m[1] * ay, m[2] * ax, m[3] * ay, (m[4] - bx[0]) * ax + ox, (m[5] - bx[1]) * ay + oy];
            }
            path.transform_paints(&fitted);
            for op in &mut path.operations {
                if uniform {
                    op.x = f(f(f(op.x - bx[0]) * sx) + tx);
                    op.y = f(f(f(op.y - bx[1]) * sy) + ty);
                    op.x1 = f(f(f(op.x1 - bx[0]) * sx) + tx);
                    op.y1 = f(f(f(op.y1 - bx[1]) * sy) + ty);
                    op.x2 = f(f(f(op.x2 - bx[0]) * sx) + tx);
                    op.y2 = f(f(f(op.y2 - bx[1]) * sy) + ty);
                } else {
                    op.x = f(f(f(op.x - bx[0]) * w) / bx[2]);
                    op.y = f(f(f(op.y - bx[1]) * h) / bx[3]);
                    op.x1 = f(f(f(op.x1 - bx[0]) * w) / bx[2]);
                    op.y1 = f(f(f(op.y1 - bx[1]) * h) / bx[3]);
                    op.x2 = f(f(f(op.x2 - bx[0]) * w) / bx[2]);
                    op.y2 = f(f(f(op.y2 - bx[1]) * h) / bx[3]);
                }
            }
        };
        for p in &mut self.paths {
            process(p);
        }
        for c in &self.clip_shapes {
            process(&mut c.borrow_mut());
        }
        Ok(())
    }

    /// A copy of the image that shares nothing with it, its clip paths,
    /// texts and switches copied once each, shared in the copy as in the
    /// image: scaling the copy leaves the image as it is
    pub fn deep_clone(&self) -> SvgImage {
        let mut c = Copier::default();
        let paths = self.paths.iter().map(|p| c.path(p)).collect();
        let clip_shapes = self.clip_shapes.iter().map(|p| c.clip(p)).collect();
        let switches = self.switches.iter().map(|s| c.switch(s)).collect();
        SvgImage {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            paths,
            clip_shapes,
            switches,
            shading_pieces: self.shading_pieces,
            filtered: self.filtered,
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
            path.stroke_width = f(path.stroke_width * factor);
            if let Some(d) = &mut path.dash_array {
                for l in d.iter_mut() {
                    *l = f(*l * factor);
                }
                path.dash_offset = f(path.dash_offset * factor);
            }
            if let Some(text) = &path.text {
                let mut text = text.borrow_mut();
                for v in text.matrix.iter_mut() {
                    *v *= factor;
                }
            }
            path.transform_paints(&scaled);
            for op in &mut path.operations {
                op.x1 = f(op.x1 * factor);
                op.y1 = f(op.y1 * factor);
                op.x2 = f(op.x2 * factor);
                op.y2 = f(op.y2 * factor);
                op.x = f(op.x * factor);
                op.y = f(op.y * factor);
            }
        };
        for p in &mut self.paths {
            scale(p);
        }
        for c in &self.clip_shapes {
            scale(&mut c.borrow_mut());
        }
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

    pub fn overflows(&self, paths: &[&SvgPath], page_height: f64) -> bool {
        if self.w <= 0.0 || self.h <= 0.0 {
            return false;
        }
        let outside = |px: f64, py: f64, margin: f64| {
            let e = f(f(0.01) + margin);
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
                for run in &text.runs {
                    for (cx, cy) in run.corners(run.font_size, f(f(0.3) * run.font_size)) {
                        let (x, y) = svg_transform(m, cx, cy);
                        if outside(x, y, 0.0) {
                            return true;
                        }
                    }
                }
                continue;
            }
            if !self.is_writable(path, page_height) {
                continue;
            }
            let margin = if path.stroke != NONE { f(path.stroke_width / 2.0) } else { 0.0 };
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
