//! The color effects of the filters of an SVG: a feColorMatrix, a
//! feComponentTransfer and the functions of a filter property, such as
//! grayscale(1). They change the colors of what an element draws, its shapes,
//! texts, gradients, patterns and pictures, of which copies are made in the new
//! colors, each once for the same steps: none of it becomes a picture for it.
//!
//! The numbers are those of Go's svgrecolor.go, each operation in its order. A
//! color is rounded to 0 to 255 after each step, so that no result hangs on the
//! last bit of a sine or a power.

use crate::decompressor::apply_predictor;
use crate::image::{ImageData, image_level};
use crate::strings::trim_space;
use crate::svg_filter::{LINEARIZED, from_linear};
use crate::svg_gradient::{GradientFill, Ramp, Stop, max, min, shading_dictionary};
use crate::svg_image::{Clip, NONE, SvgPath, SvgText, TextLine, TextRun, attribute, parse_svg_numbers};
use crate::svg_path_data::parse_go_float;
use crate::svg_pattern::{PatternFill, Tile, short};
use crate::svg_picture::{Colors, Picture, PictureData};
use crate::svg_raster::{MAX_FILTER_WORK, deflated};
use crate::trig;
use crate::xml_parser::{XmlDoc, XmlNode};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The work, of MAX_FILTER_WORK, of an operation or a stop that is recolored
const RECOLOR_COST: i64 = 500;
/// The same of an element with a filter, which is drawn again in each of its
/// colors: filters in filters would draw it without end
const RECOLOR_FILTER_COST: i64 = 100000;
/// The same of a byte of a JPEG, or of a pixel of another picture, which is in
/// the PDF again in each of its colors: 50 million at most. The bytes of another
/// depend on how each port compresses them. In WebAssembly, whose limit is a
/// tenth, a tenth too, so that a photo of some megabytes is drawn there.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const RECOLOR_PICTURE_COST: i64 = 20;
#[cfg(target_arch = "wasm32")]
pub(crate) const RECOLOR_PICTURE_COST: i64 = 2;
/// The colors along each side of the function that recolors a JPEG
const GRID: i64 = 17;
/// How many parts the colors between two stops are in, where they are not on a
/// line between the new colors of the two
pub(crate) const STOPS_BETWEEN: usize = 8;

/// The matrix of a feColorMatrix
pub(crate) type ColorMatrix = [f64; 20];
/// What a function of a feComponentTransfer makes of each value of a channel
type Table = [u8; 256];

/// What a step of a filter does to the colors: the first three rows of its
/// matrix, or, of functions that are not straight lines, a table of each
/// channel. A step is the same as itself alone, by its number, not as one with
/// the same matrix.
#[derive(Debug)]
pub(crate) struct ColorStep {
    id: u64,
    matrix: ColorMatrix,
    tables: Option<Box<[Table; 3]>>,
    linear: bool,
}

/// Steps one after the other
pub(crate) type Steps = Vec<Rc<ColorStep>>;

/// The numbers of the steps, by which what is made of them is kept
pub(crate) fn ids_of(steps: &[Rc<ColorStep>]) -> Vec<u64> {
    steps.iter().map(|step| step.id).collect()
}

/// The channel of sRGB, 0 to 255, from 0 to 1, in linear RGB or as it is
pub(crate) fn channel(value: i64, linear: bool) -> f64 {
    if linear { f64::from(LINEARIZED[value as usize]) / 65535.0 } else { value as f64 / 255.0 }
}

/// The other way around
pub(crate) fn channel_of(value: f64, linear: bool) -> u8 {
    let value = max(0.0, min(1.0, value));
    if linear { from_linear((value * 65535.0 + 0.5).floor() as u32) as u8 } else { (value * 255.0 + 0.5).floor() as u8 }
}

fn channels(c: i64) -> [i64; 3] {
    [c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF]
}

fn bytes_of(c: i64) -> [u8; 3] {
    channels(c).map(|v| v as u8)
}

pub(crate) fn color_of(channels: [u8; 3]) -> i64 {
    channels.iter().fold(0, |color, &v| color << 8 | i64::from(v))
}

impl ColorStep {
    /// The step, or None for one that changes no color
    pub(crate) fn new(matrix: &ColorMatrix, tables: Option<Box<[Table; 3]>>, linear: bool) -> Option<Rc<ColorStep>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let one = |row: usize, column: usize| if row == column { 1.0 } else { 0.0 };
        let same = (0..3).all(|row| (0..5).all(|column| matrix[5 * row + column] == one(row, column)));
        if tables.is_none() && same {
            return None;
        }
        Some(Rc::new(ColorStep { id: NEXT.fetch_add(1, Ordering::Relaxed), matrix: *matrix, tables, linear }))
    }

    pub(crate) fn has_tables(&self) -> bool {
        self.tables.is_some()
    }

    /// The color, opaque, after the step
    pub(crate) fn of(&self, c: i64) -> i64 {
        let from = channels(c);
        if let Some(tables) = &self.tables {
            return color_of([0, 1, 2].map(|k| tables[k][from[k] as usize]));
        }
        let m = &self.matrix;
        let [red, green, blue] = from.map(|v| channel(v, self.linear));
        color_of([0, 5, 10].map(|row| {
            let value = m[row] * red + m[row + 1] * green + m[row + 2] * blue + m[row + 3] + m[row + 4];
            channel_of(value, self.linear)
        }))
    }
}

/// The step that takes the colors of sRGB to linear RGB
pub(crate) fn to_linear() -> Steps {
    let table: Table = std::array::from_fn(|i| ((u32::from(LINEARIZED[i]) + 128) / 257) as u8);
    let tables = Some(Box::new([table; 3]));
    ColorStep::new(&[0.0; 20], tables, false).into_iter().collect()
}

/// The color after all the steps
pub(crate) fn recolored(steps: &[Rc<ColorStep>], c: i64) -> i64 {
    steps.iter().fold(c, |c, step| step.of(c))
}

/// The matrix of a saturation, 0 for gray and 1 for the colors as they are, of
/// the weights of the red and the blue in the gray
pub(crate) fn saturation(s: f64, red: f64, blue: f64) -> ColorMatrix {
    let green = 1.0 - red - blue;
    let rest = 1.0 - s;
    let (r, g, b) = (red * rest, green * rest, blue * rest);
    rows([[r + s, g, b, 0.0], [r, g + s, b, 0.0], [r, g, b + s, 0.0]])
}

/// The matrix of the rows of the red, the green and the blue, each its parts of
/// the three and what is added, that keeps the alpha
fn rows(rows: [[f64; 4]; 3]) -> ColorMatrix {
    let mut matrix = [0.0; 20];
    for (to, row) in matrix.as_chunks_mut::<5>().0.iter_mut().zip(rows) {
        to[..3].copy_from_slice(&row[..3]);
        to[4] = row[3];
    }
    matrix[18] = 1.0;
    matrix
}

/// The matrix that turns the hues, by degrees
pub(crate) fn hue_rotation(degrees: f64) -> ColorMatrix {
    let angle = degrees % 360.0 * 0.017453292519943295;
    let (c, s) = (trig::cos(angle), trig::sin(angle));
    let at = |base: f64, cosine: f64, sine: f64| base + c * cosine + s * sine;
    rows([
        [at(0.213, 0.787, -0.213), at(0.715, -0.715, -0.715), at(0.072, -0.072, 0.928), 0.0],
        [at(0.213, -0.213, 0.143), at(0.715, 0.285, 0.140), at(0.072, -0.072, -0.283), 0.0],
        [at(0.213, -0.213, -0.787), at(0.715, -0.715, 0.715), at(0.072, 0.928, 0.072), 0.0],
    ])
}

/// The matrix that takes each color times the slope, plus the intercept
fn line(slope: f64, intercept: f64) -> ColorMatrix {
    rows([[slope, 0.0, 0.0, intercept], [0.0, slope, 0.0, intercept], [0.0, 0.0, slope, intercept]])
}

/// The matrix of a function of a filter property, such as grayscale(50%), or
/// None for another, or for one with a value it cannot have
pub(crate) fn color_function(name: &str, value: &str) -> Option<ColorMatrix> {
    if name == "hue-rotate" {
        return angle_of(value).map(hue_rotation);
    }
    let mut amount = 1.0;
    if !value.is_empty() {
        let (number, scale) = match value.strip_suffix('%') {
            Some(number) => (number, 0.01),
            None => (value, 1.0),
        };
        amount = parse_go_float(trim_space(number), false).filter(|v| (0.0..=1e6).contains(v))? * scale;
    }
    let part = min(1.0, amount);
    Some(match name {
        "grayscale" => saturation(1.0 - part, 0.2126, 0.0722),
        "sepia" => {
            let rest = 1.0 - part;
            let at = |tone: f64, own: f64| tone * part + own * rest;
            rows([
                [at(0.393, 1.0), at(0.769, 0.0), at(0.189, 0.0), 0.0],
                [at(0.349, 0.0), at(0.686, 1.0), at(0.168, 0.0), 0.0],
                [at(0.272, 0.0), at(0.534, 0.0), at(0.131, 1.0), 0.0],
            ])
        }
        "saturate" => saturation(amount, 0.213, 0.072),
        "invert" => line(1.0 - 2.0 * part, part),
        "brightness" => line(amount, 0.0),
        "contrast" => line(amount, 0.5 - 0.5 * amount),
        _ => return None,
    })
}

/// An angle of CSS, in degrees; of no unit only 0 is one
fn angle_of(value: &str) -> Option<f64> {
    if value.is_empty() {
        return Some(0.0);
    }
    const UNITS: [(&str, f64); 4] =
        [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / std::f64::consts::PI), ("turn", 360.0)];
    let unit = UNITS.iter().find_map(|&(unit, scale)| Some((value.strip_suffix(unit)?, scale)));
    let (number, scale) = unit.unwrap_or((value, 0.0));
    let number = parse_go_float(number, false).filter(|v| v.abs() <= 1e6 && (scale != 0.0 || *v == 0.0))?;
    Some(number * scale)
}

/// What a function of a feComponentTransfer that is not a straight line makes
/// of each value of a channel, or None for another
fn transfer_table(node: &XmlNode, linear: bool) -> Option<Table> {
    let get = |name: &str| attribute(&node.attributes, name).unwrap_or("");
    let number = |name: &str, given: f64| {
        parse_go_float(trim_space(short(get(name))), false).filter(|v| v.abs() <= 1e6).unwrap_or(given)
    };
    let kind = trim_space(get("type"));
    let function: Box<dyn Fn(f64) -> f64> = match kind {
        "gamma" => {
            let (amplitude, exponent, offset) =
                (number("amplitude", 1.0), number("exponent", 1.0), number("offset", 0.0));
            Box::new(move |c| amplitude * libm::pow(c, exponent) + offset)
        }
        "table" | "discrete" => {
            let v = parse_svg_numbers(short(get("tableValues"))).filter(|v| !v.is_empty())?;
            let last = v.len() - 1;
            if kind == "discrete" {
                Box::new(move |c| v[((c * v.len() as f64) as usize).min(last)])
            } else if v.len() == 2 {
                return None; // A straight line
            } else {
                Box::new(move |c| {
                    let at = c * last as f64;
                    let k = (at as usize).min(last);
                    v[k] + (at - k as f64) * (v[(k + 1).min(last)] - v[k])
                })
            }
        }
        _ => return None,
    };
    Some(std::array::from_fn(|i| {
        let value = function(channel(i as i64, linear));
        channel_of(if value.is_nan() { 0.0 } else { value }, linear)
    }))
}

/// The tables of the red, the green and the blue of a feComponentTransfer whose
/// matrix it is, or None when that does all of them
pub(crate) fn transfer_tables(
    doc: &XmlDoc,
    node: &XmlNode,
    matrix: &ColorMatrix,
    linear: bool,
) -> Option<Box<[Table; 3]>> {
    let mut tables: [Option<Table>; 3] = [None; 3];
    for child in node.children.iter().map(|&id| &doc.nodes[id]) {
        if let Some(row) = ["feFuncR", "feFuncG", "feFuncB"].iter().position(|name| *name == child.local_name()) {
            tables[row] = transfer_table(child, linear); // The last one of a channel counts
        }
    }
    if tables.iter().all(Option::is_none) {
        return None;
    }
    let line =
        |row: usize, i: usize| channel_of(matrix[6 * row] * channel(i as i64, linear) + matrix[5 * row + 4], linear);
    let table = |row: usize| tables[row].unwrap_or_else(|| std::array::from_fn(|i| line(row, i)));
    Some(Box::new([table(0), table(1), table(2)]))
}

/// The pictures of an image in new colors, by their numbers and the steps, which
/// the copies of the image share, so that a PDF that shows it again has each once
pub(crate) type RecoloredPictures = Rc<RefCell<HashMap<(u64, Vec<u64>), Rc<PictureData>>>>;

/// What the steps of the filters made of what an image draws, for one drawing of
/// it: the texts of it are placed in their fonts by then, and so are their copies
#[derive(Default)]
pub(crate) struct Recolorings {
    made: HashMap<Vec<u64>, Recoloring>,
    pictures: RecoloredPictures,
}

impl Recolorings {
    pub(crate) fn new(pictures: RecoloredPictures) -> Recolorings {
        Recolorings { made: HashMap::new(), pictures }
    }

    /// The paths in the colors of the steps, themselves for none, and for too
    /// many to draw, which the work then tells. The shapes, the clip paths and
    /// the masks are those of the paths.
    pub(crate) fn paths<'p>(&mut self, steps: &[Rc<ColorStep>], paths: &'p [Clip], work: &mut i64) -> Cow<'p, [Clip]> {
        if steps.is_empty() || paths.is_empty() {
            return Cow::Borrowed(paths);
        }
        let recoloring = self.made.entry(ids_of(steps)).or_insert_with(|| Recoloring::new(steps, &self.pictures));
        Cow::Owned(recoloring.paths(paths, work))
    }
}

/// The stops of a gradient
type Stops = Rc<[Stop]>;

/// What the steps made, each once, by the address of what it was made of. That
/// is kept with it: another could have the address of one that is gone.
struct Recoloring {
    steps: Steps,
    /// By the first of the paths, which is in one group alone
    groups: HashMap<*const RefCell<SvgPath>, (Clip, Vec<Clip>)>,
    /// The stops, by those of the gradient, which no other has
    gradients: HashMap<*const Stop, (Stops, Stops)>,
    tiles: HashMap<*const Tile, (Rc<Tile>, Rc<Tile>)>,
    pictures: RecoloredPictures,
}

impl Recoloring {
    fn new(steps: &[Rc<ColorStep>], pictures: &RecoloredPictures) -> Recoloring {
        Recoloring {
            steps: steps.to_vec(),
            groups: HashMap::new(),
            gradients: HashMap::new(),
            tiles: HashMap::new(),
            pictures: pictures.clone(),
        }
    }

    fn paths(&mut self, paths: &[Clip], work: &mut i64) -> Vec<Clip> {
        let Some(first) = paths.first() else { return Vec::new() };
        if let Some((_, made)) = self.groups.get(&Rc::as_ptr(first)) {
            return made.clone();
        }
        let mut made = Vec::with_capacity(paths.len());
        for path in paths {
            let path = path.borrow();
            if !path.is_chosen() {
                continue;
            }
            *work += RECOLOR_COST * (1 + path.operations.len() as i64) + 8 * self.steps.len() as i64;
            if *work > MAX_FILTER_WORK {
                return paths.to_vec();
            }
            let mut copy = path.clone();
            if let Some(filter) = &mut copy.filter {
                // What its filter draws is recolored, its shadows too
                *work += RECOLOR_FILTER_COST;
                filter.recolor.extend_from_slice(&self.steps);
            } else if let Some(group) = &mut copy.group {
                group.paths = self.paths(&group.paths, work);
            } else if let Some(text) = &path.text {
                copy.text = Some(Rc::new(RefCell::new(self.text(&text.borrow(), work))));
            } else if let Some(picture) = &path.picture {
                copy.picture = Some(Picture { data: self.picture(&picture.data, work), matrix: picture.matrix });
            } else {
                (copy.fill, copy.stroke) = (self.color(path.fill), self.color(path.stroke));
                copy.gradient = path.gradient.as_ref().map(|fill| self.gradient_fill(fill, work));
                copy.stroke_gradient = path.stroke_gradient.as_ref().map(|fill| self.gradient_fill(fill, work));
                copy.pattern = path.pattern.as_ref().map(|fill| self.pattern(fill, work));
                copy.stroke_pattern = path.stroke_pattern.as_ref().map(|fill| self.pattern(fill, work));
            }
            made.push(Rc::new(RefCell::new(copy)));
        }
        self.groups.insert(Rc::as_ptr(first), (first.clone(), made.clone()));
        made
    }

    fn color(&self, c: i64) -> i64 {
        if c == NONE { c } else { recolored(&self.steps, c) }
    }

    fn text(&mut self, text: &SvgText, work: &mut i64) -> SvgText {
        text.with_runs(|run: &TextRun| {
            *work += RECOLOR_COST * (1 + run.text.len() as i64);
            let [fill_gradient, stroke_gradient] = [&run.fill_gradient, &run.stroke_gradient]
                .map(|gradient| gradient.as_ref().map(|g| Rc::new(g.with_stops(self.stops(g.stops(), work)))));
            TextRun {
                fill: self.color(run.fill),
                stroke: self.color(run.stroke),
                fill_gradient,
                stroke_gradient,
                fill_pattern: run.fill_pattern.as_ref().map(|fill| self.pattern(fill, work)),
                stroke_pattern: run.stroke_pattern.as_ref().map(|fill| self.pattern(fill, work)),
                lines: run.lines.iter().map(|line| TextLine { fill: self.color(line.fill), ..line.clone() }).collect(),
                ..run.clone()
            }
        })
    }

    /// The stops of a gradient in the new colors
    fn stops(&mut self, stops: &Rc<[Stop]>, work: &mut i64) -> Rc<[Stop]> {
        if let Some((_, made)) = self.gradients.get(&stops.as_ptr()) {
            return made.clone();
        }
        let mut made: Vec<Stop> = Vec::with_capacity(stops.len());
        for (i, &stop) in stops.iter().enumerate() {
            if let Some(from) = i.checked_sub(1).map(|before| &stops[before])
                && stop.offset > from.offset
                && stop.color != from.color
            {
                let (first, last) = (self.color(from.color), self.color(stop.color));
                let mut bent = false;
                let between: [Stop; STOPS_BETWEEN - 1] = std::array::from_fn(|k| {
                    let part = (k + 1) as f64 / STOPS_BETWEEN as f64;
                    let color = self.color(color_between(from.color, stop.color, part));
                    let on_line = channels(color_between(first, last, part));
                    bent |= channels(color).iter().zip(on_line).any(|(a, b)| (a - b).abs() > 2);
                    Stop {
                        offset: from.offset + part * (stop.offset - from.offset),
                        color,
                        opacity: from.opacity + part * (stop.opacity - from.opacity),
                    }
                });
                if bent {
                    made.extend(between);
                }
            }
            made.push(Stop { color: self.color(stop.color), ..stop });
        }
        *work += RECOLOR_COST * made.len() as i64;
        let made: Rc<[Stop]> = made.into();
        self.gradients.insert(stops.as_ptr(), (stops.clone(), made.clone()));
        made
    }

    fn gradient_fill(&mut self, fill: &GradientFill, work: &mut i64) -> GradientFill {
        let mut copy = GradientFill { color: self.color(fill.color), ..fill.clone() };
        if let Some(ramp) = &fill.ramp {
            let stops = self.stops(&ramp.stops, work);
            let [t0, t1] = ramp.span;
            *work += ((t1 - t0) * (stops.len() + 1) as f64 * RECOLOR_COST as f64) as i64;
            if *work <= MAX_FILTER_WORK {
                copy.shading = shading_dictionary(&stops, ramp.spread, &ramp.span_coords, t0, t1, false).into();
            }
            copy.ramp = Some(Ramp { stops, ..ramp.clone() });
        }
        copy
    }

    fn pattern(&mut self, fill: &PatternFill, work: &mut i64) -> PatternFill {
        let key = Rc::as_ptr(&fill.tile);
        let tile = match self.tiles.get(&key) {
            Some((_, tile)) => tile.clone(),
            None => {
                let paths = self.paths(&fill.tile.paths, work);
                let tile = Rc::new(Tile { paths, matrix: fill.tile.matrix.clone() });
                self.tiles.insert(key, (fill.tile.clone(), tile.clone()));
                tile
            }
        };
        PatternFill { tile, mean: Cell::new(None), ..fill.clone() }
    }

    /// The picture in the new colors: a JPEG through a function, and another
    /// with its pixels, or the colors of its palette, changed. A CMYK JPEG, and
    /// data that cannot be read, stay as they are.
    fn picture(&self, data: &Rc<PictureData>, work: &mut i64) -> Rc<PictureData> {
        let key = (data.id, ids_of(&self.steps));
        if let Some(made) = self.pictures.borrow().get(&key) {
            return made.clone();
        }
        let image = &data.image;
        let size = if image.kind == "jpg" {
            image.stream.len() as i64
        } else {
            i64::from(image.pixel_width).saturating_mul(i64::from(image.pixel_height))
        };
        *work = work.saturating_add(size.saturating_mul(RECOLOR_PICTURE_COST));
        if *work > MAX_FILTER_WORK {
            return data.clone();
        }
        let bytes = |c: i64| bytes_of(self.color(c));
        let made = if image.color_space == "DeviceCMYK" {
            data.clone()
        } else if let Some(palette) = &image.palette {
            let palette = palette.as_chunks::<3>().0.iter().flat_map(|&c| bytes(color_of(c))).collect();
            data.in_colors(Colors::Palette(palette))
        } else if image.color_space == "DeviceGray" && image.bits_per_component <= 8 {
            let levels = 1 << image.bits_per_component;
            let gray = |i: i64| (i * 255 / (levels - 1)) as u8;
            data.in_colors(Colors::Palette((0..levels).flat_map(|i| bytes(color_of([gray(i); 3]))).collect()))
        } else if image.kind == "jpg" {
            *work += 8 * GRID * GRID * GRID * self.steps.len() as i64;
            let level = |i: i64| ((i * 255 + (GRID - 1) / 2) / (GRID - 1)) as u8;
            // The red varies the fastest
            let color = |i: i64| color_of([level(i % GRID), level(i / GRID % GRID), level(i / GRID / GRID)]);
            let samples: Vec<u8> = (0..GRID * GRID * GRID).flat_map(|i| bytes(color(i))).collect();
            data.in_colors(Colors::Function(deflated(&samples, 6)))
        } else {
            self.pixels(image, work).map_or_else(|| data.clone(), |image| data.in_pixels(image))
        };
        self.pictures.borrow_mut().insert(key, made.clone());
        made
    }

    /// A PNG of 16 bits, or of red, green and blue, a BMP or a WebP, in the new colors,
    /// with an alpha of its transparent color, or None for data that cannot be
    /// read
    fn pixels(&self, image: &ImageData, work: &mut i64) -> Option<ImageData> {
        let (pixels, alpha) = read_pixels(image, &self.steps, work)?;
        let level = image_level(image.pixel_width as usize, image.pixel_height as usize);
        Some(ImageData {
            stream: deflated(&pixels, level),
            alpha: alpha.map(|alpha| deflated(&alpha, level)).or_else(|| image.alpha.clone()),
            color_space: "DeviceRGB",
            bits_per_component: 8,
            color_key_mask: None,
            decode_colors: 0,
            palette: None,
            ..*image
        })
    }
}

/// The red, the green and the blue of each pixel of a PNG of 16 bits, or of red,
/// green and blue, a BMP or a WebP, after the steps, and the alpha that its
/// transparent color makes, or None for data that cannot be read
pub(crate) fn read_pixels(
    image: &ImageData,
    steps: &[Rc<ColorStep>],
    work: &mut i64,
) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let (w, h) = (image.pixel_width as usize, image.pixel_height as usize);
    *work = work.saturating_add((w * h) as i64 * 8 * steps.len() as i64);
    if *work > MAX_FILTER_WORK {
        return None;
    }
    let (bits, colors) = (image.bits_per_component, if image.color_space == "DeviceGray" { 1 } else { 3 });
    let size = bits as usize / 8;
    let row = w * colors * size;
    let filtered = usize::from(image.decode_colors != 0); // The filter type of each row of a PNG
    let length = h * (row + filtered);
    let mut samples = crate::inflate::zlib_inflate(&image.stream, length, &String::new).ok()?;
    if samples.len() != length {
        return None;
    }
    if filtered != 0 {
        samples = apply_predictor(samples, 15, colors as i64, bits.into(), w as i64);
        if samples.len() != h * row {
            return None;
        }
    }
    let mut alpha = image.color_key_mask.as_ref().map(|_| vec![0u8; w * h]);
    let mut pixels = vec![0u8; 3 * w * h];
    // The colors made last, as most pixels are of a color of one near them
    let mut known = vec![(-1, [0u8; 3]); 4096];
    let to = pixels.as_chunks_mut::<3>().0.iter_mut();
    for (i, (to, from)) in to.zip(samples.chunks_exact(colors * size)).enumerate() {
        let c = color_of(if colors == 3 { [from[0], from[size], from[2 * size]] } else { [from[0]; 3] });
        let slot = &mut known[((c ^ c >> 9) & 4095) as usize];
        if slot.0 != c {
            *slot = (c, bytes_of(recolored(steps, c)));
        }
        *to = slot.1;
        if let (Some(alpha), Some(mask)) = (&mut alpha, &image.color_key_mask) {
            let sample = |k: usize| from[k * size..][..size].iter().fold(0, |v, &b| v << 8 | u32::from(b));
            if (0..colors).any(|k| sample(k) != mask[2 * k]) {
                alpha[i] = 255;
            }
        }
    }
    Some((pixels, alpha))
}

/// The color that part of the way from one to the other
fn color_between(from: i64, to: i64, part: f64) -> i64 {
    let (from, to) = (channels(from), channels(to));
    color_of([0, 1, 2].map(|k| {
        let (a, b) = (from[k] as f64, to[k] as f64);
        (a + part * (b - a) + 0.5).floor() as u8
    }))
}
