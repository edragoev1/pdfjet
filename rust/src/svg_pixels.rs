//! The filters of an SVG that are drawn as pixels. A filter whose steps
//! Filter::layers cannot say exactly is drawn so, each step from the pixels of
//! the steps before it, as the Filter Effects Module of the W3C defines it, and
//! what comes out is a picture.
//!
//! The numbers are those of Go's svgpixels.go, each operation in its order.

use crate::decompressor::apply_predictor;
use crate::image::ImageData;
use crate::strings::trim_space;
use crate::svg_blend::BlendMode;
use crate::svg_filter::{Filter, Input, LINEARIZED, Step};
use crate::svg_filter_draw::{Bounds, ElementFilter};
use crate::svg_gradient::{finite_inverse, max, min};
use crate::svg_image::{
    Clip, IDENTITY, Matrix, NONE, R, Reader, SVG_PIXEL, SvgPath, attribute, fit, multiply, new_path, new_state,
    parse_svg_numbers, shared, svg_href, svg_href_value, viewport_length,
};
use crate::svg_noise::{Light, Turbulence};
use crate::svg_path_data::parse_go_float;
use crate::svg_pattern::{Tile, short};
use crate::svg_picture::{Colors, Picture, PictureData, is_svg_url};
use crate::svg_raster::{ONE, PictureSamples, Pixels, Raster, convert, fixed, shift, times};
use crate::svg_recolor::{ColorMatrix, Steps, read_pixels, recolored};
use crate::svg_text_path::distance;
use crate::xml_parser::{NodeId, XmlNode};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

/// What a step of a filter needs to be drawn as pixels, besides what a Step has
#[derive(Default)]
pub(crate) struct PixelStep {
    /// Its x, y, width and height, "" for one not given
    pub(crate) bx: [String; 4],
    /// One of them is
    pub(crate) given: bool,
    /// Of the element, when one of them is in its units
    pub(crate) font_size: f64,
    /// Of feColorMatrix
    pub(crate) matrix: Option<ColorMatrix>,
    /// Of feComponentTransfer: the alpha, the red, the green and the blue, None
    /// for a channel that stays
    pub(crate) transfer: Option<[Option<Transfer>; 4]>,
    pub(crate) convolve: Option<Convolution>,
    pub(crate) image: Option<FilterImage>,
    pub(crate) noise: Option<Turbulence>,
    pub(crate) light: Option<Light>,
    /// Of feDisplacementMap
    pub(crate) scale: f64,
    /// Its xChannelSelector and yChannelSelector, 0 the alpha
    pub(crate) channels: [usize; 2],
}

/// A function of a feComponentTransfer
pub(crate) enum Transfer {
    Table(Vec<f64>, OnceCell<Vec<u16>>),
    Discrete(Vec<f64>, OnceCell<Vec<u16>>),
    /// The slope and the intercept
    Line(f64, f64, OnceCell<Vec<u16>>),
    /// The amplitude, the exponent and the offset
    Gamma(f64, f64, f64, OnceCell<Vec<u16>>),
}

/// How many values of a channel a function is worked out for
const TRANSFER_LEVELS: u32 = 4096;

impl Transfer {
    /// The function of the element, or None for one that changes nothing
    fn new(node: &XmlNode) -> Option<Transfer> {
        let number = |name: &str, given: f64| number_of(node, name, given);
        let values = || {
            let values = attribute(&node.attributes, "tableValues").unwrap_or("");
            parse_svg_numbers(short(values)).filter(|values| !values.is_empty())
        };
        let levels = OnceCell::new();
        Some(match trim_space(attribute(&node.attributes, "type").unwrap_or("")) {
            "linear" => Transfer::Line(number("slope", 1.0), number("intercept", 0.0), levels),
            "gamma" => {
                Transfer::Gamma(number("amplitude", 1.0), number("exponent", 1.0), number("offset", 0.0), levels)
            }
            "table" => Transfer::Table(values()?, levels),
            "discrete" => Transfer::Discrete(values()?, levels),
            _ => return None,
        })
    }

    pub(crate) fn is_line(&self) -> bool {
        matches!(self, Transfer::Line(..))
    }

    /// The value of the function, from 0 to 1
    fn of(&self, c: f64) -> f64 {
        let value = match self {
            Transfer::Table(values, _) => {
                let last = values.len() - 1;
                let at = c * last as f64;
                let k = (at as usize).min(last);
                values[k] + (at - k as f64) * (values[(k + 1).min(last)] - values[k])
            }
            Transfer::Discrete(values, _) => values[((c * values.len() as f64) as usize).min(values.len() - 1)],
            Transfer::Line(slope, intercept, _) => slope * c + intercept,
            Transfer::Gamma(amplitude, exponent, offset, _) => amplitude * libm::pow(c, *exponent) + offset,
        };
        if value.is_nan() { 0.0 } else { max(0.0, min(1.0, value)) }
    }

    /// The values of the function for each of the levels, worked out once
    fn levels(&self) -> &[u16] {
        let (Transfer::Table(_, levels)
        | Transfer::Discrete(_, levels)
        | Transfer::Line(_, _, levels)
        | Transfer::Gamma(_, _, _, levels)) = self;
        let most = f64::from(TRANSFER_LEVELS - 1);
        levels.get_or_init(|| (0..TRANSFER_LEVELS).map(|i| fixed(self.of(f64::from(i) / most)) as u16).collect())
    }
}

/// What a feConvolveMatrix does
pub(crate) struct Convolution {
    columns: usize,
    rows: usize,
    target: [f64; 2],
    /// Divided already, and turned around as it is used
    pub(crate) kernel: Vec<f64>,
    bias: f64,
    edge: String,
    keeps_alpha: bool,
}

/// The most numbers of the kernelMatrix of a feConvolveMatrix
const MAX_KERNEL: usize = 1024;

impl Convolution {
    /// The convolution of the element, or None for one that is an error, which
    /// draws nothing
    fn new(node: &XmlNode) -> Option<Convolution> {
        let get = |name: &str| attribute(&node.attributes, name).unwrap_or("");
        let mut order = [3.0, 3.0];
        let value = short(get("order"));
        if !value.is_empty() {
            let numbers = parse_svg_numbers(value).filter(|n| n.len() == 1 || n.len() == 2)?;
            order = [numbers[0], numbers[numbers.len() - 1]];
        }
        if !order.iter().all(|&v| (1.0..=MAX_KERNEL as f64).contains(&v) && v == v.floor()) {
            return None;
        }
        let [columns, rows] = order.map(|v| v as usize);
        if columns * rows > MAX_KERNEL || get("kernelMatrix").len() > 40 * MAX_KERNEL {
            return None;
        }
        let mut kernel = parse_svg_numbers(get("kernelMatrix")).filter(|kernel| kernel.len() == columns * rows)?;
        let mut divisor = number_of(node, "divisor", 0.0);
        if divisor == 0.0 {
            for v in &kernel {
                divisor += v;
            }
            if divisor == 0.0 {
                divisor = 1.0;
            }
        }
        for v in &mut kernel {
            *v /= divisor;
        }
        let target = [
            number_of(node, "targetX", (order[0] / 2.0).floor()),
            number_of(node, "targetY", (order[1] / 2.0).floor()),
        ];
        let inside = target.iter().zip(order).all(|(&v, most)| v >= 0.0 && v < most && v == v.floor());
        (inside && kernel.iter().all(|v| v.abs() < 1e12)).then(|| Convolution {
            columns,
            rows,
            target,
            kernel,
            bias: number_of(node, "bias", 0.0),
            edge: trim_space(get("edgeMode")).to_string(),
            keeps_alpha: trim_space(get("preserveAlpha")) == "true",
        })
    }
}

/// What a feImage draws: a picture or an element
pub(crate) struct FilterImage {
    picture: Option<Rc<PictureData>>,
    aspect: String,
    pub(crate) tile: Option<Rc<Tile>>,
    /// Of a tile that is a file of its own, fitted in the box as a picture is
    size: Option<[f64; 2]>,
}

impl PixelStep {
    /// The step with another tile of what it draws, or None for one with no
    /// tile, which a copy of the image shares
    pub(crate) fn with_tile(&self, tile: impl FnOnce(&Rc<Tile>) -> Rc<Tile>) -> Option<PixelStep> {
        let image = self.image.as_ref()?;
        let tile = tile(image.tile.as_ref()?);
        Some(PixelStep {
            bx: self.bx.clone(),
            given: self.given,
            font_size: self.font_size,
            image: Some(FilterImage {
                picture: None,
                aspect: image.aspect.clone(),
                tile: Some(tile),
                size: image.size,
            }),
            ..PixelStep::default()
        })
    }
}

/// An attribute that is a number, or the one given
pub(crate) fn number_of(node: &XmlNode, name: &str, given: f64) -> f64 {
    let value = trim_space(short(attribute(&node.attributes, name).unwrap_or("")));
    parse_go_float(value, false).filter(|v| v.abs() <= 1e6).unwrap_or(given)
}

/// The channel of a selector, 0 for the alpha and for what is not one
fn channel_named(value: &str) -> usize {
    ["A", "R", "G", "B"].iter().position(|name| *name == trim_space(short(value))).unwrap_or(0)
}

impl Reader {
    /// The rest of a primitive of a filter
    pub(crate) fn read_pixel_step(&mut self, id: NodeId, name: &str, matrix: Option<ColorMatrix>) -> R<PixelStep> {
        let doc = self.doc.clone();
        let node = &doc.nodes[id];
        let get = |name: &str| attribute(&node.attributes, name).unwrap_or("");
        let bx = ["x", "y", "width", "height"].map(|name| trim_space(short(get(name))).to_string());
        let mut p = PixelStep { given: bx.iter().any(|v| !v.is_empty()), bx, ..PixelStep::default() };
        p.font_size = self.font_size_of(id, &p.bx.each_ref().map(String::as_str))?;
        match name {
            "feColorMatrix" => {
                p.matrix = matrix;
                if trim_space(get("type")) == "luminanceToAlpha" {
                    let mut matrix = [0.0; 20];
                    (matrix[15], matrix[16], matrix[17]) = (0.2125, 0.7154, 0.0721);
                    p.matrix = Some(matrix);
                }
            }
            "feComponentTransfer" => {
                let mut transfer = [None, None, None, None];
                for child in node.children.iter().map(|&id| &doc.nodes[id]) {
                    let names = ["feFuncA", "feFuncR", "feFuncG", "feFuncB"];
                    if let Some(channel) = names.iter().position(|name| *name == child.local_name()) {
                        transfer[channel] = Transfer::new(child);
                    }
                }
                p.transfer = Some(transfer);
            }
            "feConvolveMatrix" => p.convolve = Convolution::new(node),
            "feTurbulence" => p.noise = Turbulence::new(node),
            "feDisplacementMap" => {
                p.scale = number_of(node, "scale", 0.0);
                p.channels = ["xChannelSelector", "yChannelSelector"].map(|name| channel_named(get(name)));
            }
            "feDiffuseLighting" | "feSpecularLighting" => p.light = self.read_light(id)?,
            "feImage" => {
                let aspect = trim_space(short(get("preserveAspectRatio"))).to_string();
                let mut image = FilterImage { picture: None, aspect, tile: None, size: None };
                let href = svg_href_value(&node.attributes);
                if let Some(&target) = self.ids.get(&svg_href(&node.attributes)) {
                    image.tile = self.read_filter_image(target)?;
                } else if is_svg_url(href) {
                    if let Some((tile, size)) = self.read_filter_file(id, href)? {
                        (image.tile, image.size) = (Some(tile), Some(size));
                    }
                } else {
                    image.picture = self.read_picture(href, true)?;
                }
                p.image = Some(image);
            }
            _ => {}
        }
        Ok(p)
    }

    /// Makes a tile of what was drawn since before
    fn tile_since(&mut self, before: usize) -> Rc<Tile> {
        let paths = shared(self.out.paths.drain(before..).collect());
        self.out.clip_shapes.extend(paths.iter().cloned());
        let tile = Rc::new(Tile { paths, matrix: Cell::new(IDENTITY) });
        self.out.tiles.push(tile.clone());
        tile
    }

    /// What an element that a feImage names draws, in its own user space
    fn read_filter_image(&mut self, node: NodeId) -> R<Option<Rc<Tile>>> {
        let copied = self.rules.set_copied(None);
        let tile = self.read_apart(node);
        self.rules.set_copied(copied);
        tile
    }

    fn read_apart(&mut self, node: NodeId) -> R<Option<Rc<Tile>>> {
        if self.reusing.contains(&node) || self.drawing.contains(&node) || self.stack.is_empty() {
            return Ok(None);
        }
        let elements = self.rules.with_ancestors(node);
        let mut state = match elements.len().checked_sub(2) {
            Some(parent) => (*self.inherited(elements[parent])?).clone(),
            None => new_state(),
        };
        if let Some(last) = self.stack.last() {
            state.paints = last.paints.clone();
            state.gradients = last.gradients.clone();
            state.patterns = last.patterns.clone();
        }
        state.viewport = self.stack[usize::from(self.stack.len() > 1)].viewport;
        state.hidden = false;
        state.opacity = 1.0;
        state.matrix = IDENTITY;
        state.clips = Vec::new();
        state.choices = Vec::new();
        let before = self.out.paths.len();
        let (outer, unpainted) = (std::mem::take(&mut self.blended), self.unpainted.len());
        self.stack.push(Rc::new(state));
        self.reusing.insert(node);
        let drawn = self.draw(node, true);
        self.unpainted.truncate(unpainted); // Not of the element that has the filter
        self.reusing.remove(&node);
        self.stack.pop();
        self.blended = outer;
        drawn?;
        Ok(Some(self.tile_since(before)))
    }

    /// What the SVG file that a feImage names draws, and its size
    fn read_filter_file(&mut self, node: NodeId, href: &str) -> R<Option<(Rc<Tile>, [f64; 2])>> {
        let file = self.file_of(node, href);
        let size = file.natural;
        if file.reader.is_none() || !(size[0] > 0.0 && size[1] > 0.0) || self.stack.is_empty() {
            return Ok(None);
        }
        let mut state = new_state();
        state.viewport = size;
        let before = self.out.paths.len();
        let (blended, unpainted) = (self.blended, self.unpainted.len());
        let drawn = self.add_embedded(&state, &Default::default(), &file);
        self.blended = blended;
        self.unpainted.truncate(unpainted);
        drawn?;
        Ok(Some((self.tile_since(before), size)))
    }
}

/// What a step draws: its pixels, in linear RGB or in sRGB, and the box they are
/// in, in the user space of the element
struct StepPixels {
    plane: Rc<Pixels>,
    linear: bool,
    bx: Bounds,
    /// Before the region of the filter cuts it
    whole: Bounds,
}

/// Draws a filter as pixels
pub(crate) struct PixelFilter<'r, 'a> {
    pub(crate) raster: &'r mut Raster<'a>,
    element: &'r ElementFilter,
    paths: &'r [Clip],
    /// Of the element, with its strokes
    extent: Bounds,
    /// From the user space of the element to the pixels
    matrix: Matrix,
    inverse: Matrix,
    /// The pixels in a unit across, of a blur and the like
    pub(crate) across: [f64; 2],
    /// The bounding box of the element
    pub(crate) bounds: Bounds,
    region: Bounds,
    results: Vec<Option<StepPixels>>,
    /// The element, and it with what is outside the region of the filter
    source: Option<(Rc<Pixels>, Rc<Pixels>)>,
}

impl Filter {
    /// How much wider than the element what the filter draws can be, on each
    /// side, in the user space, or None for one that fills its region
    pub(crate) fn reach(&self, width: f64, height: f64) -> Option<(f64, f64)> {
        let (scale_x, scale_y) = if self.in_box { (width, height) } else { (1.0, 1.0) };
        let (mut x, mut y) = (0.0, 0.0);
        for step in &self.steps {
            step.reach(scale_x, scale_y, &mut x, &mut y)?;
        }
        Some((x, y))
    }
}

impl Step {
    /// Adds how much wider the step makes what is drawn
    pub(crate) fn reach(&self, scale_x: f64, scale_y: f64, x: &mut f64, y: &mut f64) -> Option<()> {
        let (dx, dy) = ((self.x * scale_x).abs(), (self.y * scale_y).abs());
        let by = match self.name.as_str() {
            "feOffset" | "feMorphology" => (dx, dy),
            "feGaussianBlur" => (3.0 * dx, 3.0 * dy),
            "feDropShadow" => (dx + 3.0 * self.k[0] * scale_x, dy + 3.0 * self.k[1] * scale_y),
            "feMerge" | "feBlend" => (0.0, 0.0),
            "feComposite" if self.operator != "arithmetic" || self.k[3] == 0.0 => (0.0, 0.0),
            "feColorMatrix" if self.matrix.is_some_and(|m| m[19] == 0.0) => (0.0, 0.0),
            _ => return None,
        };
        (*x, *y) = (*x + by.0, *y + by.1);
        Some(())
    }

    /// Whether the step brings what is outside the region into it, as in a
    /// browser, when its input is the element
    pub(crate) fn moves_source(&self) -> bool {
        matches!(self.name.as_str(), "feOffset" | "feGaussianBlur" | "feMorphology" | "feDropShadow")
    }
}

impl<'a> Raster<'a> {
    /// What the filter of the element draws of the paths, in sRGB, or None for
    /// nothing. The bounds are the bounding box of the element, and the region
    /// that of the filter, in its user space.
    pub(crate) fn filtered(
        &mut self,
        element: &ElementFilter,
        paths: &[Clip],
        bounds: Bounds,
        region: Bounds,
    ) -> Option<Pixels> {
        let filter = element.filter.clone();
        let mut extent = Bounds::ALL;
        if let Some(to_element) = finite_inverse(&element.matrix) {
            extent = self.filtering.extent(self.fonts, paths, &to_element, true);
        }
        let m = multiply(&self.matrix, &element.matrix);
        let inverse = finite_inverse(&m)?;
        let mut across = [distance(m[0], m[1]), distance(m[2], m[3])];
        if m[1].abs() > m[0].abs() {
            across.swap(0, 1); // Turned on its side
        }
        let mut last = vec![0; filter.steps.len()]; // The last step that needs each of the results
        for (i, step) in filter.steps.iter().enumerate() {
            for input in &step.inputs {
                if let &Input::Step(input) = input {
                    last[input] = i;
                }
            }
        }
        let mut f = PixelFilter {
            raster: self,
            element,
            paths,
            extent,
            matrix: m,
            inverse,
            across,
            bounds,
            region,
            results: Vec::with_capacity(filter.steps.len()),
            source: None,
        };
        for (i, step) in filter.steps.iter().enumerate() {
            let drawn = f.step(step);
            f.results.push(Some(drawn));
            if f.raster.spent || f.raster.unread {
                return None;
            }
            for (result, &last) in f.results[..i].iter_mut().zip(&last) {
                if last <= i {
                    *result = None; // Its pixels are not needed
                }
            }
        }
        let result = f.results.pop()??;
        let drawn = f.of_kind(&result.plane, result.linear, false);
        drop(result); // Its pixels are not copied when they are those drawn
        let mut drawn = Rc::try_unwrap(drawn).unwrap_or_else(|shared| f.copied(&shared));
        f.cut(&mut drawn, region);
        if !element.recolor.is_empty() && !self.spent {
            self.recolor(&mut drawn, &element.recolor);
        }
        Some(drawn)
    }

    /// Changes the colors of the plane by the steps
    fn recolor(&mut self, plane: &mut Pixels, steps: &Steps) {
        let [alphas, colors @ ..] = plane.channels.as_mut_slice() else { return };
        if colors.len() < 3 || !self.spend(24 * steps.len() as i64 * alphas.len() as i64) {
            return;
        }
        let (mut known, mut made) = (-1, 0);
        for (i, &alpha) in alphas.iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            let a = u64::from(alpha);
            let color = colors
                .iter()
                .fold(0, |color, channel| color << 8 | ((u64::from(channel[i]) * 255 + a / 2) / a).min(255) as i64);
            if color != known {
                (known, made) = (color, recolored(steps, color));
            }
            for (channel, shift) in colors.iter_mut().zip([16, 8, 0]) {
                channel[i] = times((made >> shift & 0xFF) as u32 * 257, alpha.into()) as u16;
            }
        }
    }

    /// The pixels of a PNG, a BMP or a WebP, read once, or None for a JPEG, which is not
    /// decoded, and for one that cannot be read
    pub(crate) fn samples_of(&mut self, data: &Rc<PictureData>) -> Option<Rc<PictureSamples>> {
        if let Some((_, samples)) = self.filtering.samples.get(&data.id) {
            return samples.clone();
        }
        let image = &data.image;
        let size = i64::from(image.pixel_width) * i64::from(image.pixel_height);
        let mut samples = None;
        if image.kind != "jpg" && image.color_space != "DeviceCMYK" && self.spend(8 * size) {
            samples = read_samples(data, &mut self.filtering.work).map(Rc::new);
        }
        self.filtering.samples.insert(data.id, (data.clone(), samples.clone()));
        samples
    }
}

fn read_samples(data: &PictureData, work: &mut i64) -> Option<PictureSamples> {
    let image = &data.image;
    let size = image.pixel_width as usize * image.pixel_height as usize;
    let palette = match &data.colors {
        Colors::Palette(palette) => Some(palette),
        _ => image.palette.as_ref(),
    };
    let (colors, mut alpha) = if image.bits_per_component < 8 || palette.is_some() {
        (unpacked(image, palette.map(|palette| &palette[..]))?, None)
    } else {
        read_pixels(image, &[], work)?
    };
    if let (None, Some(packed)) = (&alpha, &image.alpha) {
        let samples = crate::inflate::zlib_inflate(packed, size, &String::new).ok()?;
        if samples.len() != size {
            return None;
        }
        alpha = Some(samples);
    } else if let (None, Some(mask)) = (&alpha, &image.color_key_mask) {
        let most = (1u32 << image.bits_per_component) - 1;
        let keyed = |i: usize| palette.is_none() && u32::from(colors[3 * i]) * most / 255 == mask[0];
        alpha = Some((0..size).map(|i| if keyed(i) { 0 } else { 255 }).collect());
    }
    Some(PictureSamples { colors, alpha })
}

/// The colors of a picture of a palette, or of a gray of less than 8 bits
fn unpacked(image: &ImageData, palette: Option<&[u8]>) -> Option<Vec<u8>> {
    let (w, h) = (image.pixel_width as usize, image.pixel_height as usize);
    let bits = image.bits_per_component as usize;
    let row = (w * bits).div_ceil(8);
    let filtered = usize::from(image.decode_colors != 0);
    let length = h * (row + filtered);
    let mut packed = crate::inflate::zlib_inflate(&image.stream, length, &String::new).ok()?;
    if packed.len() != length {
        return None;
    }
    if filtered != 0 {
        packed = apply_predictor(packed, 15, 1, bits as i64, w as i64);
        if packed.len() != h * row {
            return None;
        }
    }
    let mut colors = vec![0; 3 * w * h];
    let most = (1usize << bits) - 1;
    for y in 0..h {
        for x in 0..w {
            let at = x * bits;
            let value = usize::from(packed[y * row + at / 8]) >> (8 - bits - at % 8) & most;
            let to = &mut colors[3 * (y * w + x)..][..3];
            match palette {
                None => to.fill((value * 255 / most) as u8),
                Some(palette) => {
                    if let Some(color) = palette.get(3 * value..3 * value + 3) {
                        to.copy_from_slice(color);
                    }
                }
            }
        }
    }
    Some(colors)
}

/// Copies what there is: a plane is empty once the image has too much to draw
fn copy(to: &mut [u16], from: &[u16]) {
    for (to, &from) in to.iter_mut().zip(from) {
        *to = from;
    }
}

impl PixelFilter<'_, '_> {
    /// The plane in linear RGB or in sRGB, itself when it is
    fn of_kind(&mut self, plane: &Rc<Pixels>, linear: bool, wanted: bool) -> Rc<Pixels> {
        if linear == wanted {
            return plane.clone();
        }
        let mut copied = self.copied(plane);
        if !self.raster.spent {
            convert(&mut copied, wanted);
        }
        Rc::new(copied)
    }

    fn copied(&mut self, plane: &Pixels) -> Pixels {
        let mut copied = self.raster.new_pixels(true);
        for (to, from) in copied.channels.iter_mut().zip(&plane.channels) {
            copy(to, from);
        }
        copied
    }

    /// The pixels of an input of a step, in linear RGB or in sRGB; whole is for
    /// the element with what is outside the region
    fn input(&mut self, input: Input, linear: bool, whole: bool) -> Rc<Pixels> {
        if let Input::Step(input) = input {
            let Some(result) = &self.results[input] else { return Rc::new(self.raster.new_pixels(true)) };
            let (plane, is_linear) = (result.plane.clone(), result.linear);
            return self.of_kind(&plane, is_linear, linear);
        }
        let (source, all) = match &self.source {
            Some(source) => source.clone(),
            None => {
                let mut all = self.raster.new_pixels(true);
                self.raster.draw(&mut all, self.paths);
                let all = Rc::new(all);
                let mut source = all.clone();
                if !self.region.contains(self.extent) {
                    let mut inside = self.copied(&all);
                    self.cut(&mut inside, self.region);
                    source = Rc::new(inside);
                }
                self.source.insert((source, all)).clone()
            }
        };
        let source = if whole { all } else { source };
        if let Input::Graphic = input {
            return self.of_kind(&source, false, linear);
        }
        let mut shape = self.raster.new_pixels(true);
        copy(&mut shape.channels[0], &source.channels[0]);
        Rc::new(shape)
    }

    /// Whether the numbers of the step are fractions of the bounding box
    pub(crate) fn is_in_box(&self, step: &Step) -> bool {
        self.element.filter.in_box || step.region.as_ref().is_some_and(|filter| filter.in_box)
    }

    /// The subregion of the step: as given, or around those of its inputs, or
    /// the region of the filter; and the same before the region cuts it
    fn box_of(&self, step: &Step) -> (Bounds, Bounds) {
        let mut filter = &self.element.filter;
        let mut region = self.region;
        if let Some(own) = &step.region {
            filter = own; // One of several filters
            if let Some(own) = own.region_of(self.element, self.bounds) {
                region = region.within(own);
            }
        } else if filter.unbounded {
            return (region, region); // A function has none of its own
        }
        let tiles = step.name == "feTile";
        let mut uncut = Bounds::NONE;
        let mut bx = if step.inputs.is_empty() || tiles { region } else { Bounds::NONE };
        for input in &step.inputs {
            if let &Input::Step(input) = input {
                if let Some(result) = self.results[input].as_ref().filter(|_| !tiles) {
                    (bx, uncut) = (bx.with(result.bx), uncut.with(result.whole));
                }
            } else {
                (bx, uncut) = (region, region);
            }
        }
        if !step.pixels.given {
            if uncut.is_empty() {
                uncut = bx;
            }
            return (bx.within(region), uncut);
        }
        // What is not given is as it is without the others
        let around = if bx.is_empty() { region.0 } else { bx.0 };
        let b = self.bounds.0;
        let size = [b[2] - b[0], b[3] - b[1]];
        let mut given = around;
        for (i, value) in step.pixels.bx.iter().enumerate() {
            let k = i & 1;
            given[i] = if value.is_empty() {
                if i < 2 { around[i] } else { around[i] - around[i - 2] }
            } else if filter.in_box {
                let part = crate::svg_gradient::fraction(value, 0.0) * size[k];
                if i < 2 { part + b[k] } else { part }
            } else {
                viewport_length(Some(value), self.element.viewport[k], 0.0, step.pixels.font_size)
            };
        }
        if !(given[2] > 0.0 && given[3] > 0.0) {
            return (Bounds::NONE, Bounds::NONE);
        }
        let whole = Bounds([given[0], given[1], given[0] + given[2], given[1] + given[3]]);
        (whole.within(region), whole)
    }

    /// Leaves of the plane what is in the box
    fn cut(&mut self, plane: &mut Pixels, bx: Bounds) {
        let (width, height) = (self.raster.width, self.raster.height);
        let m = &self.matrix;
        let pixels = bx.around(m).0;
        if m[1] == 0.0
            && m[2] == 0.0
            && pixels[0] <= 0.01
            && pixels[1] <= 0.01
            && pixels[2] >= width as f64 - 0.01
            && pixels[3] >= height as f64 - 0.01
        {
            return;
        }
        let mut cover = None;
        if !bx.is_empty() {
            let to_image = finite_inverse(&self.raster.matrix).unwrap_or(IDENTITY);
            let polygons = self.raster.polygons(&bx.operations(m), &to_image);
            cover = self.raster.coverage(&polygons, false);
        }
        if self.raster.spent || !self.raster.spend(self.raster.size()) {
            return;
        }
        for y in 0..height {
            let line = cover.as_ref().and_then(|cover| {
                let row = y.checked_sub(cover.top)?;
                Some((cover.left, cover.cover.get(row * cover.width..(row + 1) * cover.width)?))
            });
            for x in 0..width {
                let inside = line.and_then(|(left, line)| line.get(x.checked_sub(left)?)).copied().unwrap_or(0);
                if u32::from(inside) == ONE {
                    continue;
                }
                for channel in &mut plane.channels {
                    let value = &mut channel[y * width + x];
                    *value = times((*value).into(), inside.into()) as u16;
                }
            }
        }
    }

    /// The point of the user space of the middle of a pixel
    pub(crate) fn point_of(&self, px: usize, py: usize) -> (f64, f64) {
        let m = &self.inverse;
        let (dx, dy) = (px as f64 + 0.5, py as f64 + 0.5);
        (m[0] * dx + m[2] * dy + m[4], m[1] * dx + m[3] * dy + m[5])
    }

    /// Draws a step of the filter
    fn step(&mut self, step: &Step) -> StepPixels {
        let (bx, whole) = self.box_of(step);
        let b = self.bounds.0;
        let (scale_x, scale_y) = if self.is_in_box(step) { (b[2] - b[0], b[3] - b[1]) } else { (1.0, 1.0) };
        let (x, y) = (step.x * scale_x, step.y * scale_y);
        let merges = step.name == "feMerge";
        let (mut first, mut second) = (None, None);
        if let Some(&input) = step.inputs.first().filter(|_| !merges) {
            first = Some(self.input(input, step.linear, step.moves_source()));
        }
        if let Some(&input) = step.inputs.get(1).filter(|_| !merges) {
            second = Some(self.input(input, step.linear, false));
        }
        let mut out = self.raster.new_pixels(true);
        if !self.raster.spent && !self.raster.unread && self.raster.spend(8 * self.raster.size()) {
            self.draw_step(
                &mut out,
                step,
                first.as_deref(),
                second.as_deref(),
                [x, y],
                [scale_x, scale_y],
                [bx, whole],
            );
            if !self.raster.spent {
                self.cut(&mut out, bx);
            }
        }
        StepPixels { plane: Rc::new(out), linear: step.linear, bx, whole }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_step(
        &mut self,
        out: &mut Pixels,
        step: &Step,
        first: Option<&Pixels>,
        second: Option<&Pixels>,
        [x, y]: [f64; 2],
        [scale_x, scale_y]: [f64; 2],
        [bx, whole]: [Bounds; 2],
    ) {
        let (width, height, size) = (self.raster.width, self.raster.height, self.raster.size());
        let m = self.matrix;
        let (move_x, move_y) = (m[0] * x + m[2] * y, m[1] * x + m[3] * y);
        let across = self.across;
        match (step.name.as_str(), first, second) {
            ("feFlood", ..) => flood(out, step.color, step.alpha, step.linear),
            ("feOffset", Some(input), _) => shift(out, input, width, height, move_x, move_y),
            ("feGaussianBlur", Some(input), _) => {
                for (to, from) in out.channels.iter_mut().zip(&input.channels) {
                    copy(to, from);
                    self.raster.blur(to, x * across[0], y * across[1]);
                }
            }
            ("feDropShadow", Some(input), _) => {
                let mut shape = self.raster.new_pixels(true);
                copy(&mut shape.channels[0], &input.channels[0]);
                let deviation = [step.k[0] * scale_x * across[0], step.k[1] * scale_y * across[1]];
                self.raster.blur(&mut shape.channels[0], deviation[0], deviation[1]);
                let mut moved = self.raster.new_pixels(true);
                if self.raster.spent {
                    return;
                }
                shift(&mut moved, &shape, width, height, move_x, move_y);
                flood(out, step.color, step.alpha, step.linear);
                keep(out, &moved.channels[0]);
                over(out, input);
            }
            ("feMorphology", Some(input), _) => {
                for (to, from) in out.channels.iter_mut().zip(&input.channels) {
                    copy(to, from);
                    if x > 0.0 || y > 0.0 {
                        self.raster.spread(to, x * across[0], y * across[1], step.operator != "dilate");
                    }
                }
            }
            ("feMerge", ..) => {
                for &input in &step.inputs {
                    let layer = self.input(input, step.linear, false);
                    if self.raster.spend(8 * size) && !self.raster.unread {
                        over(out, &layer);
                    }
                }
            }
            ("feBlend", Some(input), Some(under)) => blend_planes(out, input, under, step.blend),
            ("feComposite", Some(input), Some(under)) => composite_planes(out, input, under, step),
            ("feColorMatrix", Some(input), _) => color_matrix(out, input, step.pixels.matrix.as_ref()),
            ("feComponentTransfer", Some(input), _) => {
                if let Some(functions) = &step.pixels.transfer {
                    transfer(out, input, functions);
                }
            }
            ("feConvolveMatrix", Some(input), _) => self.convolve(out, input, step.pixels.convolve.as_ref()),
            ("feDisplacementMap", Some(input), Some(map)) => {
                let scale = step.pixels.scale * (scale_x * scale_y).abs().sqrt();
                self.displace(out, input, map, scale, step.pixels.channels);
            }
            ("feTile", Some(input), _) => {
                let bx = match step.inputs[0] {
                    Input::Step(input) => self.results[input].as_ref().map_or(Bounds::NONE, |result| result.whole),
                    _ => self.region,
                };
                self.tile(out, input, bx);
            }
            ("feImage", ..) => {
                if let Some(image) = &step.pixels.image {
                    self.image(out, image, whole);
                }
                if step.linear && !self.raster.spent && !self.raster.unread {
                    convert(out, true);
                }
            }
            ("feTurbulence", ..) => self.turbulence(out, step.pixels.noise.as_ref(), bx),
            ("feDiffuseLighting" | "feSpecularLighting", Some(input), _) => {
                self.lighting(out, input, step, step.pixels.light.as_ref());
            }
            (_, Some(input), _) => {
                for (to, from) in out.channels.iter_mut().zip(&input.channels) {
                    copy(to, from);
                }
            }
            _ => {}
        }
    }

    /// Sets each pixel to the sum of those around it, a pixel of the image apart,
    /// each times its number in the kernel
    fn convolve(&mut self, out: &mut Pixels, input: &Pixels, convolution: Option<&Convolution>) {
        let Some(c) = convolution else { return };
        if !self.raster.spend(4 * self.raster.size() * c.kernel.len() as i64) {
            return;
        }
        // A pixel of the image in its own size apart, or one of these
        let mut unit = self.raster.scale * self.raster.filtering.factor;
        if self.raster.filtering.has_units {
            unit *= SVG_PIXEL;
        }
        unit = max(1.0, (min(1e6, unit) + 0.5).floor());
        // The pixels, for each number of the kernel
        let kernel: Vec<(i64, i64, f64)> = (0..c.rows * c.columns)
            .map(|i| {
                let (x, y) = ((i % c.columns) as f64 - c.target[0], (i / c.columns) as f64 - c.target[1]);
                (whole_move(x * unit), whole_move(y * unit), c.kernel[c.kernel.len() - 1 - i])
            })
            .collect();
        let (width, height) = (self.raster.width as i64, self.raster.height as i64);
        let alphas = &input.channels[0];
        let one = f64::from(ONE);
        for at in 0..alphas.len() {
            let (x, y) = (at as i64 % width, at as i64 / width);
            let mut sums = [0.0; 4];
            for &(move_x, move_y, number) in &kernel {
                let (mut px, mut py) = (x + move_x, y + move_y);
                if px < 0 || py < 0 || px >= width || py >= height {
                    match c.edge.as_str() {
                        "none" => continue,
                        "wrap" => (px, py) = (px.rem_euclid(width), py.rem_euclid(height)),
                        _ => (px, py) = (px.clamp(0, width - 1), py.clamp(0, height - 1)),
                    }
                }
                let from = (py * width + px) as usize;
                for (k, (sum, channel)) in sums.iter_mut().zip(&input.channels).enumerate() {
                    let whole = if k > 0 && c.keeps_alpha && alphas[from] > 0 { alphas[from].into() } else { one };
                    *sum += number * (f64::from(channel[from]) / whole);
                }
            }
            let mut alpha = f64::from(alphas[at]) / one;
            let bias = c.bias * alpha; // None where there is nothing
            if !c.keeps_alpha {
                alpha = max(0.0, min(1.0, sums[0] + bias));
            }
            out.channels[0][at] = fixed(alpha) as u16;
            for (channel, sum) in out.channels[1..].iter_mut().zip(&sums[1..]) {
                channel[at] = if c.keeps_alpha {
                    fixed(max(0.0, min(1.0, sum + c.bias)) * alpha)
                } else {
                    fixed(min(alpha, sum + bias))
                } as u16;
            }
        }
    }

    /// Takes each pixel from where the colors of the second input say
    fn displace(&self, out: &mut Pixels, input: &Pixels, map: &Pixels, scale: f64, channels: [usize; 2]) {
        let (width, height) = (self.raster.width as i64, self.raster.height as i64);
        let m = &self.matrix;
        for i in 0..map.channels[0].len() {
            let alpha = map.channels[0][i];
            let by = channels.map(|channel| {
                let value = if channel == 0 {
                    f64::from(alpha) / f64::from(ONE)
                } else if alpha > 0 {
                    min(1.0, f64::from(map.channels[channel][i]) / f64::from(alpha))
                } else {
                    0.0
                };
                scale * (value - 0.5)
            });
            let x = i as i64 % width + whole_move(m[0] * by[0] + m[2] * by[1]);
            let y = i as i64 / width + whole_move(m[1] * by[0] + m[3] * by[1]);
            if x < 0 || y < 0 || x >= width || y >= height {
                continue;
            }
            for (to, from) in out.channels.iter_mut().zip(&input.channels) {
                to[i] = from[(y * width + x) as usize];
            }
        }
    }

    /// Repeats what is in the box
    fn tile(&self, out: &mut Pixels, input: &Pixels, bx: Bounds) {
        let b = bx.0;
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        if !(w > 0.0 && h > 0.0) {
            return;
        }
        let (width, height) = (self.raster.width, self.raster.height);
        let m = &self.matrix;
        for i in 0..input.channels[0].len() {
            let (x, y) = self.point_of(i % width, i / width);
            let (x, y) = (x - ((x - b[0]) / w).floor() * w, y - ((y - b[1]) / h).floor() * h);
            let (px, py) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
            let whole = |v: f64| max(-1.0, min(1e6, v)).floor() as i64;
            let (column, row) = (whole(px), whole(py));
            if column < 0 || row < 0 || column >= width as i64 || row >= height as i64 {
                continue;
            }
            for (to, from) in out.channels.iter_mut().zip(&input.channels) {
                to[i] = from[row as usize * width + column as usize];
            }
        }
    }

    /// Draws what a feImage names: a picture in its box, or an element in the
    /// user space
    fn image(&mut self, out: &mut Pixels, image: &FilterImage, bx: Bounds) {
        if bx.is_empty() {
            return;
        }
        let b = bx.0;
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        if let Some(tile) = &image.tile {
            // Its user space starts at the corner of the subregion, as in a browser
            let mut placed = [1.0, 0.0, 0.0, 1.0, b[0], b[1]];
            if let Some(size) = image.size {
                let (sx, sy, tx, ty) = fit(&[0.0, 0.0, size[0], size[1]], w, h, &image.aspect);
                placed = [sx, 0.0, 0.0, sy, b[0] + tx, b[1] + ty];
            }
            let from_tile = finite_inverse(&tile.matrix.get()).unwrap_or(IDENTITY);
            let m = multiply(&multiply(&self.matrix, &placed), &from_tile);
            self.raster.draw_by(out, &tile.paths, m, None);
            return;
        }
        let Some(data) = &image.picture else { return };
        let (across, down) = (f64::from(data.image.pixel_width), f64::from(data.image.pixel_height));
        let (sx, sy, tx, ty) = fit(&[0.0, 0.0, across, down], w, h, &image.aspect);
        let placed = [across * sx, 0.0, 0.0, down * sy, b[0] + tx, b[1] + ty];
        let matrix = multiply(&self.element.matrix, &placed);
        let path = SvgPath {
            fill: NONE,
            stroke: NONE,
            fill_alpha: 1.0,
            ..new_path(Bounds([0.0, 0.0, 1.0, 1.0]).operations(&matrix))
        };
        let outer = std::mem::take(&mut self.raster.outer_clips);
        self.raster.draw_picture(out, &path, &Picture { data: data.clone(), matrix });
        self.raster.outer_clips = outer;
    }
}

/// The number of pixels nearest to a move, which may be far
fn whole_move(by: f64) -> i64 {
    (max(-1e6, min(1e6, by)) + 0.5).floor() as i64
}

/// Fills the plane with the color
fn flood(out: &mut Pixels, color: i64, alpha: f64, linear: bool) {
    let alpha = fixed(alpha);
    let mut values = [alpha; 4];
    for (value, shift) in values[1..].iter_mut().zip([16, 8, 0]) {
        let channel = (color >> shift & 0xFF) as usize;
        *value = times(if linear { LINEARIZED[channel].into() } else { channel as u32 * 257 }, alpha);
    }
    for (channel, value) in out.channels.iter_mut().zip(values) {
        channel.fill(value as u16);
    }
}

/// Leaves of the plane what the coverage has
pub(crate) fn keep(plane: &mut Pixels, cover: &[u16]) {
    for channel in &mut plane.channels {
        for (value, &by) in channel.iter_mut().zip(cover) {
            *value = times((*value).into(), by.into()) as u16;
        }
    }
}

/// Draws the layer over what is in the plane
pub(crate) fn over(plane: &mut Pixels, layer: &Pixels) {
    for (i, &alpha) in layer.channels[0].iter().enumerate() {
        if alpha == 0 {
            continue;
        }
        let rest = ONE - u32::from(alpha);
        for (channel, over) in plane.channels.iter_mut().zip(&layer.channels) {
            channel[i] = ONE.min(times(channel[i].into(), rest) + u32::from(over[i])) as u16;
        }
    }
}

/// Puts the two inputs of a feComposite together
fn composite_planes(out: &mut Pixels, input: &Pixels, under: &Pixels, step: &Step) {
    let count = out.channels[0].len();
    if step.operator == "arithmetic" {
        let k = step.k;
        let one = f64::from(ONE);
        for i in 0..count {
            for n in 0..4 {
                let (a, b) = (f64::from(input.channels[n][i]) / one, f64::from(under.channels[n][i]) / one);
                let value = fixed(k[0] * a * b + k[1] * a + k[2] * b + k[3]) as u16;
                out.channels[n][i] = if n > 0 { value.min(out.channels[0][i]) } else { value };
            }
        }
        return;
    }
    for i in 0..count {
        let (a, b) = (u32::from(input.channels[0][i]), u32::from(under.channels[0][i]));
        let (fa, fb) = match step.operator.as_str() {
            "in" => (b, 0),
            "out" => (ONE - b, 0),
            "atop" => (b, ONE - a),
            "xor" => (ONE - b, ONE - a),
            "lighter" => (ONE, ONE),
            _ => (ONE, ONE - a),
        };
        for n in 0..4 {
            let value = times(input.channels[n][i].into(), fa) + times(under.channels[n][i].into(), fb);
            out.channels[n][i] = ONE.min(value) as u16;
        }
    }
}

/// Blends the first input with the second, under it
pub(crate) fn blend_planes(out: &mut Pixels, input: &Pixels, under: &Pixels, mode: BlendMode) {
    for i in 0..out.channels[0].len() {
        let (a, b) = (u32::from(input.channels[0][i]), u32::from(under.channels[0][i]));
        if a == 0 || b == 0 || mode.is_empty() {
            for n in 0..4 {
                let value = u32::from(input.channels[n][i]) + times(under.channels[n][i].into(), ONE - a);
                out.channels[n][i] = ONE.min(value) as u16;
            }
            continue;
        }
        let of = |plane: &Pixels, alpha: u32| -> [f64; 3] {
            std::array::from_fn(|n| min(1.0, f64::from(plane.channels[n + 1][i]) / f64::from(alpha)))
        };
        let mixed = blended(mode, of(under, b), of(input, a));
        out.channels[0][i] = ONE.min(a + times(b, ONE - a)) as u16;
        let both = times(a, b);
        for (n, &mixed) in mixed.iter().enumerate() {
            let value = times(input.channels[n + 1][i].into(), ONE - b)
                + times(under.channels[n + 1][i].into(), ONE - a)
                + times(fixed(mixed), both);
            out.channels[n + 1][i] = ONE.min(value) as u16;
        }
    }
}

/// The color of the source blended with the backdrop, by the formulas of ISO
/// 32000-1, 11.3.5
fn blended(mode: BlendMode, b: [f64; 3], s: [f64; 3]) -> [f64; 3] {
    match mode {
        "Hue" => with_luminosity(with_saturation(s, saturation_of(b)), luminosity_of(b)),
        "Saturation" => with_luminosity(with_saturation(b, saturation_of(s)), luminosity_of(b)),
        "Color" => with_luminosity(s, luminosity_of(b)),
        "Luminosity" => with_luminosity(b, luminosity_of(s)),
        _ => [0, 1, 2].map(|i| blended_channel(mode, b[i], s[i])),
    }
}

fn blended_channel(mode: BlendMode, b: f64, s: f64) -> f64 {
    let hard = |b: f64, s: f64| {
        if s <= 0.5 {
            return b * (2.0 * s);
        }
        let s = 2.0 * s - 1.0;
        b + s - b * s
    };
    match mode {
        "Multiply" => b * s,
        "Screen" => b + s - b * s,
        "Overlay" => hard(s, b),
        "Darken" => min(b, s),
        "Lighten" => max(b, s),
        "ColorDodge" if b == 0.0 => 0.0,
        "ColorDodge" if s >= 1.0 => 1.0,
        "ColorDodge" => min(1.0, b / (1.0 - s)),
        "ColorBurn" if b >= 1.0 => 1.0,
        "ColorBurn" if s <= 0.0 => 0.0,
        "ColorBurn" => 1.0 - min(1.0, (1.0 - b) / s),
        "HardLight" => hard(b, s),
        "SoftLight" if s <= 0.5 => b - (1.0 - 2.0 * s) * b * (1.0 - b),
        "SoftLight" => {
            let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
            b + (2.0 * s - 1.0) * (d - b)
        }
        "Difference" => (b - s).abs(),
        "Exclusion" => b + s - 2.0 * b * s,
        _ => s,
    }
}

fn luminosity_of(c: [f64; 3]) -> f64 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn least_of(c: [f64; 3]) -> f64 {
    min(c[0], min(c[1], c[2]))
}

fn most_of(c: [f64; 3]) -> f64 {
    max(c[0], max(c[1], c[2]))
}

fn saturation_of(c: [f64; 3]) -> f64 {
    most_of(c) - least_of(c)
}

fn with_luminosity(c: [f64; 3], luminosity: f64) -> [f64; 3] {
    let d = luminosity - luminosity_of(c);
    let c = c.map(|v| v + d);
    let (l, least, most) = (luminosity_of(c), least_of(c), most_of(c));
    c.map(|mut v| {
        if least < 0.0 {
            v = l + (v - l) * l / (l - least);
        }
        if most > 1.0 {
            v = l + (v - l) * (1.0 - l) / (most - l);
        }
        v
    })
}

fn with_saturation(c: [f64; 3], saturation: f64) -> [f64; 3] {
    let (least, all) = (least_of(c), saturation_of(c));
    c.map(|v| if all > 0.0 { (v - least) * saturation / all } else { 0.0 })
}

/// Changes the pixels by the matrix, which goes by the colors not times the
/// alpha, or leaves them as they are for none
fn color_matrix(out: &mut Pixels, input: &Pixels, matrix: Option<&ColorMatrix>) {
    let same = std::array::from_fn(|i| if i < 20 && i % 6 == 0 { 1.0 } else { 0.0 });
    let m = matrix.unwrap_or(&same);
    for (i, &alpha) in input.channels[0].iter().enumerate() {
        let mut from = [0.0, 0.0, 0.0, f64::from(alpha) / f64::from(ONE)];
        if alpha > 0 {
            for (from, channel) in from.iter_mut().zip(&input.channels[1..]) {
                *from = min(1.0, f64::from(channel[i]) / f64::from(alpha));
            }
        }
        let to = |row: usize| {
            let m = &m[5 * row..];
            m[0] * from[0] + m[1] * from[1] + m[2] * from[2] + m[3] * from[3] + m[4]
        };
        let a = fixed(to(3));
        out.channels[0][i] = a as u16;
        if a > 0 {
            for k in 0..3 {
                out.channels[k + 1][i] = times(fixed(to(k)), a) as u16;
            }
        }
    }
}

/// Changes each channel by its function
fn transfer(out: &mut Pixels, input: &Pixels, functions: &[Option<Transfer>; 4]) {
    let levels = [0, 1, 2, 3].map(|k| functions[k].as_ref().map(Transfer::levels));
    let level = |k: usize, value: u32| match levels[k] {
        Some(levels) => levels[((value * (TRANSFER_LEVELS - 1) + ONE / 2) / ONE) as usize].into(),
        None => value,
    };
    for (i, &alpha) in input.channels[0].iter().enumerate() {
        let a = level(0, alpha.into());
        out.channels[0][i] = a as u16;
        if a == 0 {
            continue;
        }
        let alpha = u64::from(alpha);
        for k in 1..4 {
            let one = u64::from(ONE);
            let value = (u64::from(input.channels[k][i]) * one + alpha / 2).checked_div(alpha).unwrap_or(0).min(one);
            out.channels[k][i] = times(level(k, value as u32), a) as u16;
        }
    }
}
