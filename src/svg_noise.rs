//! The steps of a filter of an SVG that make pixels of their own: the noise of
//! a feTurbulence, and the light of a feDiffuseLighting or a
//! feSpecularLighting.
//!
//! The numbers are those of Go's svgnoise.go, each operation in its order.

use crate::strings::trim_space;
use crate::svg_filter::{Step, pair_of};
use crate::svg_filter_draw::Bounds;
use crate::svg_gradient::{max, min};
use crate::svg_image::{R, Reader, attribute, parse_svg_color, radians};
use crate::svg_pattern::short;
use crate::svg_pixels::{PixelFilter, number_of};
use crate::svg_raster::{ONE, Pixels, fixed, times};
use crate::svg_recolor::channel;
use crate::svg_text_path::distance;
use crate::trig;
use crate::xml_parser::{NodeId, XmlNode};

const LATTICE_SIZE: usize = 256;
/// Each point of the lattice, and two more, once and again
const LATTICE: usize = 2 * LATTICE_SIZE + 2;
/// The most octaves: more do not change a channel of 8 bits
const MAX_OCTAVES: f64 = 9.0;
/// Keeps the points of the lattice above zero
const NOISE_OFFSET: i64 = 4096;

/// The noise of a feTurbulence: the function that the Filter Effects Module,
/// 9.21, defines by its numbers, so that all draw the same one
pub(crate) struct Turbulence {
    /// The baseFrequency
    across: f64,
    down: f64,
    pub(crate) octaves: i64,
    /// type="fractalNoise"
    fractal: bool,
    stitched: bool,
    lattice: Vec<usize>,
    gradients: [Vec<[f64; 2]>; 4],
}

/// Where the lattice goes round, for tiles that fit together
#[derive(Clone, Copy, Default)]
struct Stitch {
    width: i64,
    height: i64,
    wrap_x: i64,
    wrap_y: i64,
}

impl Turbulence {
    /// The noise of a feTurbulence, or None for one that is an error
    pub(crate) fn new(node: &XmlNode) -> Option<Turbulence> {
        let get = |name: &str| attribute(&node.attributes, name).unwrap_or("");
        let (across, down) = pair_of(short(get("baseFrequency")), 0.0);
        let octaves = number_of(node, "numOctaves", 1.0);
        if !(octaves >= 1.0 && across <= 1e6 && down <= 1e6) {
            return None;
        }
        // The generator of Park and Miller
        const MOST: i64 = 2147483647;
        let mut seed = number_of(node, "seed", 0.0).trunc() as i64;
        if seed <= 0 {
            seed = -(seed % (MOST - 1)) + 1;
        }
        seed = seed.min(MOST - 1);
        let mut random = || {
            seed = seed * 16807 % MOST;
            seed
        };
        let size = LATTICE_SIZE as i64;
        let mut lattice: Vec<usize> = (0..LATTICE).map(|i| i % LATTICE_SIZE).collect();
        let gradients = [0; 4].map(|_| {
            let mut gradients = vec![[0.0; 2]; LATTICE];
            for gradient in &mut gradients[..LATTICE_SIZE] {
                let mut part = || (random() % (2 * size) - size) as f64 / size as f64;
                let (x, y) = (part(), part());
                let length = distance(x, y);
                *gradient = if length > 0.0 { [x / length, y / length] } else { [x, y] };
            }
            for i in LATTICE_SIZE..LATTICE {
                gradients[i] = gradients[i - LATTICE_SIZE];
            }
            gradients
        });
        for i in (1..LATTICE_SIZE).rev() {
            let k = (random() % size) as usize;
            lattice.swap(i, k);
        }
        for i in LATTICE_SIZE..LATTICE {
            lattice[i] = lattice[i - LATTICE_SIZE];
        }
        Some(Turbulence {
            across,
            down,
            octaves: min(octaves, MAX_OCTAVES) as i64,
            fractal: trim_space(get("type")) == "fractalNoise",
            stitched: trim_space(get("stitchTiles")) == "stitch",
            lattice,
            gradients,
        })
    }

    /// The noise of a channel at the point, from -1 to 1
    fn noise(&self, channel: usize, x: f64, y: f64, stitch: Option<&Stitch>) -> f64 {
        let (x, y) = (x + NOISE_OFFSET as f64, y + NOISE_OFFSET as f64);
        let (mut x0, mut y0) = (x.floor(), y.floor());
        let (dx, dy) = (x - x0, y - y0);
        let size = LATTICE_SIZE as f64;
        if stitch.is_none() {
            // The lattice goes round anyway, and a frequency may be large
            x0 -= (x0 / size).floor() * size;
            y0 -= (y0 / size).floor() * size;
        }
        let whole = |v: f64| max(-1e9, min(1e9, v)) as i64;
        let (mut left, mut top) = (whole(x0), whole(y0));
        let (mut right, mut bottom) = (left + 1, top + 1);
        if let Some(stitch) = stitch {
            for v in [&mut left, &mut right] {
                if *v >= stitch.wrap_x {
                    *v -= stitch.width;
                }
            }
            for v in [&mut top, &mut bottom] {
                if *v >= stitch.wrap_y {
                    *v -= stitch.height;
                }
            }
        }
        let mask = LATTICE_SIZE as i64 - 1;
        let (i, k) = (self.lattice[(left & mask) as usize], self.lattice[(right & mask) as usize]);
        let at = |corner: usize, row: i64, x: f64, y: f64| {
            let g = &self.gradients[channel][self.lattice[((corner as i64 + row) & mask) as usize]];
            x * g[0] + y * g[1]
        };
        let curve = |v: f64| v * v * (3.0 - 2.0 * v);
        let mix = |part: f64, a: f64, b: f64| a + part * (b - a);
        let (sx, sy) = (curve(dx), curve(dy));
        let above = mix(sx, at(i, top, dx, dy), at(k, top, dx - 1.0, dy));
        let below = mix(sx, at(i, bottom, dx, dy - 1.0), at(k, bottom, dx - 1.0, dy - 1.0));
        mix(sy, above, below)
    }
}

/// The frequency with which a whole number of waves is in the size
fn fitted_frequency(frequency: f64, size: f64) -> f64 {
    if frequency == 0.0 {
        return 0.0;
    }
    let low = (size * frequency).floor() / size;
    let high = (size * frequency).ceil() / size;
    if low > 0.0 && frequency / low < high / frequency { low } else { high }
}

impl PixelFilter<'_, '_> {
    /// Draws the noise
    pub(crate) fn turbulence(&mut self, out: &mut Pixels, noise: Option<&Turbulence>, bx: Bounds) {
        let Some(t) = noise else { return };
        if bx.is_empty() || !self.raster.spend(80 * t.octaves * self.raster.size()) {
            return;
        }
        let bx = bx.0;
        let (mut across, mut down) = (t.across, t.down);
        let mut first = Stitch::default();
        if t.stitched {
            let (w, h) = (bx[2] - bx[0], bx[3] - bx[1]);
            (across, down) = (fitted_frequency(across, w), fitted_frequency(down, h));
            let count = |v: f64| min(1e6, (v + 0.5).floor()) as i64;
            let whole = |v: f64| max(-1e6, min(1e6, v)).floor() as i64;
            (first.width, first.height) = (count(w * across), count(h * down));
            first.wrap_x = whole(bx[0] * across) + NOISE_OFFSET + first.width;
            first.wrap_y = whole(bx[1] * down) + NOISE_OFFSET + first.height;
        }
        for i in 0..out.channels[0].len() {
            let (x, y) = self.point_of(i % self.raster.width, i / self.raster.width);
            if x < bx[0] || y < bx[1] || x > bx[2] || y > bx[3] {
                continue;
            }
            // The red, the green, the blue and the alpha
            let values: [u32; 4] = std::array::from_fn(|channel| {
                let mut sum = 0.0;
                let (mut px, mut py) = (x * across, y * down);
                let mut ratio = 1.0;
                let mut stitch = first;
                for _ in 0..t.octaves {
                    let value = t.noise(channel, px, py, t.stitched.then_some(&stitch));
                    let value = if t.fractal { value } else { value.abs() };
                    sum += value / ratio;
                    (px, py, ratio) = (px * 2.0, py * 2.0, ratio * 2.0);
                    stitch.width *= 2;
                    stitch.height *= 2;
                    stitch.wrap_x = 2 * stitch.wrap_x - NOISE_OFFSET;
                    stitch.wrap_y = 2 * stitch.wrap_y - NOISE_OFFSET;
                }
                fixed(if t.fractal { (sum + 1.0) / 2.0 } else { sum })
            });
            out.channels[0][i] = values[3] as u16;
            for k in 0..3 {
                out.channels[k + 1][i] = times(values[k], values[3]) as u16;
            }
        }
    }
}

/// What the light of a lighting is
#[derive(Clone, Copy, PartialEq)]
enum LightKind {
    Distant,
    Point,
    Spot,
}

/// The light of a feDiffuseLighting or a feSpecularLighting, whose surface is
/// the alpha of its input
pub(crate) struct Light {
    kind: LightKind,
    at: [f64; 3],
    points: [f64; 3],
    azimuth: f64,
    elevation: f64,
    /// The specularExponent of a feSpotLight
    focus: f64,
    /// The cosine of its limitingConeAngle, or -1 for none
    cone: f64,
    color: i64,
    surface_scale: f64,
    /// The diffuseConstant or the specularConstant
    constant: f64,
    exponent: f64,
}

impl Reader {
    /// The lighting of a step, or None for one without a light
    pub(crate) fn read_light(&mut self, id: NodeId) -> R<Option<Light>> {
        let properties = self.properties(id, &["lighting-color"])?;
        let doc = self.doc.clone();
        let node = &doc.nodes[id];
        let diffuse = node.local_name() == "feDiffuseLighting";
        let mut light = Light {
            kind: LightKind::Distant,
            at: [0.0; 3],
            points: [0.0; 3],
            azimuth: 0.0,
            elevation: 0.0,
            focus: 0.0,
            cone: -1.0,
            color: 0xFFFFFF,
            surface_scale: number_of(node, "surfaceScale", 1.0),
            constant: number_of(node, if diffuse { "diffuseConstant" } else { "specularConstant" }, 1.0),
            exponent: max(1.0, min(128.0, number_of(node, "specularExponent", 1.0))),
        };
        if let Some(value) = properties.get("lighting-color").filter(|value| !value.is_empty()) {
            let value = self.color_of(id, value)?;
            if let Some((color, _)) = parse_svg_color(&value)
                && color >= 0
            {
                light.color = color;
            }
        }
        for child in node.children.iter().map(|&id| &doc.nodes[id]) {
            let number = |name: &str, given: f64| number_of(child, name, given);
            light.at = ["x", "y", "z"].map(|name| number(name, 0.0));
            match child.local_name() {
                "feDistantLight" => {
                    light.kind = LightKind::Distant;
                    light.azimuth = radians(number("azimuth", 0.0));
                    light.elevation = radians(number("elevation", 0.0));
                }
                "fePointLight" => light.kind = LightKind::Point,
                "feSpotLight" => {
                    light.kind = LightKind::Spot;
                    light.points = ["pointsAtX", "pointsAtY", "pointsAtZ"].map(|name| number(name, 0.0));
                    light.focus = number("specularExponent", 1.0);
                    let angle = number("limitingConeAngle", f64::NAN);
                    if !angle.is_nan() {
                        light.cone = trig::cos(radians(min(90.0, angle.abs())));
                    }
                }
                _ => continue,
            }
            return Ok(Some(light));
        }
        Ok(None)
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit_vector(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    if length > 0.0 { v.map(|v| v / length) } else { v }
}

impl PixelFilter<'_, '_> {
    /// How the height of the surface changes at the pixel over a unit of the user
    /// space, or a pixel when that is more, across or down
    fn slope(&self, alpha: &[u16], x: usize, y: usize, across: bool, reach: [usize; 2]) -> f64 {
        let (w, h) = (self.raster.width, self.raster.height);
        let (at, other, limit, size, dx, dy, stride, step, unit) = if across {
            (x, y, w, h, reach[0], reach[1], 1, w, self.across[0])
        } else {
            (y, x, h, w, reach[1], reach[0], w, 1, self.across[1])
        };
        let (from, to) = (at.saturating_sub(dx), (limit - 1).min(at + dx));
        if from == to {
            return 0.0;
        }
        let (mut sum, mut weights) = (0.0, 0.0);
        for row in -1..=1 {
            let line = other as i64 + row * dy as i64;
            if line < 0 || line >= size as i64 {
                continue;
            }
            let weight = (2 - row * row) as f64;
            let line = line as usize * step;
            sum += weight * f64::from(i32::from(alpha[line + to * stride]) - i32::from(alpha[line + from * stride]));
            weights += weight;
        }
        let units = (to - from) as f64 / unit;
        2.0 * sum / f64::from(ONE) / weights / units
    }

    /// Draws the surface of the input in the light
    pub(crate) fn lighting(&mut self, out: &mut Pixels, input: &Pixels, step: &Step, light: Option<&Light>) {
        let Some(light) = light else { return };
        if !self.raster.spend(60 * self.raster.size()) {
            return;
        }
        let (mut at, mut points) = (light.at, light.points);
        if self.is_in_box(step) {
            let b = self.bounds.0;
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            let mean = (w * h).abs().sqrt();
            for p in [&mut at, &mut points] {
                *p = [b[0] + p[0] * w, b[1] + p[1] * h, p[2] * mean];
            }
        }
        let channels = [16, 8, 0].map(|shift| channel(light.color >> shift & 0xFF, step.linear));
        let reach = self.across.map(|v| ((min(1e6, v) + 0.5).floor() as usize).max(1));
        let flat = trig::cos(light.elevation);
        let mut to_light =
            [trig::cos(light.azimuth) * flat, trig::sin(light.azimuth) * flat, trig::sin(light.elevation)];
        let spot = unit_vector([points[0] - at[0], points[1] - at[1], points[2] - at[2]]);
        let specular = step.name == "feSpecularLighting";
        let alpha = &input.channels[0];
        for i in 0..alpha.len() {
            let (x, y) = (i % self.raster.width, i / self.raster.width);
            let scale = -light.surface_scale;
            let slopes = [true, false].map(|across| scale * self.slope(alpha, x, y, across, reach));
            let normal = unit_vector([slopes[0], slopes[1], 1.0]);
            let mut strength = 1.0;
            if light.kind != LightKind::Distant {
                let (px, py) = self.point_of(x, y);
                let height = light.surface_scale * f64::from(alpha[i]) / f64::from(ONE);
                to_light = unit_vector([at[0] - px, at[1] - py, at[2] - height]);
                if light.kind == LightKind::Spot {
                    let along = -dot(to_light, spot);
                    strength = if along <= 0.0 || along < light.cone { 0.0 } else { libm::pow(along, light.focus) };
                }
            }
            let mut amount = if specular {
                let half = unit_vector([to_light[0], to_light[1], to_light[2] + 1.0]);
                light.constant * libm::pow(max(0.0, dot(normal, half)), light.exponent)
            } else {
                light.constant * dot(normal, to_light)
            };
            amount *= strength;
            let mut most = 0;
            for (k, channel) in channels.iter().enumerate() {
                let value = fixed(amount * channel);
                out.channels[k + 1][i] = value as u16;
                most = most.max(value);
            }
            out.channels[0][i] = if specular { most } else { ONE } as u16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turbulence_is_stitched() {
        for (frequency, want) in [(0.03, 0.03), (0.034, 0.03), (0.001, 0.01)] {
            let got = fitted_frequency(frequency, 100.0);
            assert!((got - want).abs() <= 1e-12, "{frequency}: {got}");
        }
    }
}
