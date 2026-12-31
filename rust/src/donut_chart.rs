//! The donut chart of the JSON's donutChart, as PDFjet's DonutChart draws it
//! in Java, C#, Go and Swift: each slice its value's share of the sum of the
//! values, its percentage inside it and its name beside it at the end of a
//! thin gray line; a pie chart when its hole is 0. The slices take the colors
//! of the charts' palette, blue first, unless they have their own, with thin
//! white lines between them. A legend under the circle can stand in place of
//! the names beside it, and a text in the hole: the total. The percentages
//! add up to 100. One Figure, described from its data unless its alt is
//! given.
//!
//! In f32, as the four ports compute it (chart_scale.rs).

use crate::chart_scale::{INK, MUTED, ascent, body_height, descent, draw_text, is_value, join, shorten, width};
use crate::font::{Font, FontId};
use crate::page::PageRef;
use crate::trig;
use std::f64::consts::PI;

/// The gray of the leader lines
const LEADER: i64 = 0x8C96A3;
const WHITE: i64 = 0xFFFFFF;
/// The label on a color that white and the ink both contrast little with
const DARK: i64 = 0x111111;

/// The colors of the slices, in their order, those of the four ports' charts
const PALETTE: [i64; 10] = [
    0x4E79A7, // blue
    0xF28E2C, // orange
    0xE15759, // red
    0x76B7B2, // teal
    0x59A14F, // green
    0xEDC949, // yellow
    0xAF7AA1, // purple
    0xFF9DA7, // pink
    0x9C755F, // brown
    0xBAB0AB, // gray
];

/// A slice: its name, empty for none, its value, not drawn unless above 0,
/// and its color, or none for the next of the palette
pub struct Slice {
    pub name: String,
    pub value: f32,
    pub color: Option<i64>,
}

pub struct DonutChart {
    pub title: String,
    pub subtitle: String,
    /// The text in the hole; a pie chart does not write it
    pub center_text: String,
    pub alt: String,
    pub slices: Vec<Slice>,
    /// The hole's share of the circle, from 0, a pie chart, to less than 1
    pub hole: f32,
    /// The names and the percentages in rows under the circle, in place of
    /// the names beside it
    pub legend: bool,
}

/// The fonts of a donut chart, and the sizes of its texts: the names and the
/// legend at `size`, the text in the hole at one and a half of it or less
#[derive(Clone, Copy)]
pub struct DonutFonts {
    pub bold: FontId,
    pub regular: FontId,
    pub title_size: f32,
    pub subtitle_size: f32,
    pub size: f32,
    pub percent_size: f32,
}

/// Left, top, right and bottom
pub type Bounds = [f32; 4];

type Xy = [f32; 2];

/// The leader line and the label of a slice: the point on the edge of the
/// circle, the elbow 15 points past it, the y of the label's line, moved down
/// from the elbow's when it would meet the label above it, and the side of
/// the circle it is on
struct Pointer {
    text: String,
    p1: Xy,
    p2: Xy,
    right: bool,
    x_elbow: f32,
    y_end: f32,
}

/// A slice that is drawn, where the chart is
struct Wedge {
    /// Its index among the chart's slices
    index: usize,
    color: i64,
    percentage: i32,
    from: f32,
    sweep: f32,
}

/// Where the parts of a chart are
struct Layout {
    title_baseline: f32,
    subtitle_baseline: f32,
    xc: f32,
    yc: f32,
    wedges: Vec<Wedge>,
    pointers: Vec<Pointer>,
    /// The box of the circle and of its labels or its legend, from the top
    /// of the chart; the title's width is not in it
    bounds: Bounds,
}

impl DonutChart {
    /// The value of each slice that is drawn, and 0 for the others. Values
    /// whose 360ths or whose sum are past the largest f32 are divided by the
    /// largest of them, so that they are drawn as they compare
    fn values(&self) -> Vec<f32> {
        let mut values: Vec<f32> =
            self.slices.iter().map(|s| if s.value > 0.0 && is_value(s.value) { s.value } else { 0.0 }).collect();
        let largest = values.iter().copied().fold(0.0, f32::max);
        let total: f32 = values.iter().sum();
        if largest > 0.0 && (!is_value(largest * 360.0) || !is_value(total)) {
            for value in &mut values {
                *value /= largest;
            }
        }
        values
    }

    /// The slices that are drawn, from the top of the circle, clockwise
    fn wedges(&self) -> Vec<Wedge> {
        let values = self.values();
        let total: f32 = values.iter().sum();
        if total <= 0.0 {
            return Vec::new();
        }
        let percentages = percentages_of(&values, total);
        let mut wedges: Vec<Wedge> = Vec::new();
        let mut from = 0f32;
        for (index, slice) in self.slices.iter().enumerate().filter(|(i, _)| values[*i] > 0.0) {
            let sweep = values[index] * 360.0 / total;
            let color = slice.color.unwrap_or(PALETTE[wedges.len() % PALETTE.len()]);
            wedges.push(Wedge { index, color, percentage: percentages[index], from, sweep });
            from += sweep;
        }
        // The last slice, next to the first around the circle, in the
        // palette's next color when it would have the first's: the eleventh
        // of eleven was blue by the blue first
        let count = wedges.len();
        let first = wedges[0].color;
        if let Some(last) = wedges.last_mut()
            && count > 1
            && self.slices[last.index].color.is_none()
            && last.color == first
        {
            last.color = PALETTE[count % PALETTE.len()];
        }
        wedges
    }

    /// Whether there is a slice to draw
    pub fn has_slices(&self) -> bool {
        self.values().iter().any(|&v| v > 0.0)
    }

    /// The alternate description: the alt given, or the title, the subtitle
    /// and the text in the hole, as sentences, and the name and the
    /// percentage of each slice
    pub fn description(&self) -> String {
        if !self.alt.trim().is_empty() {
            return self.alt.clone();
        }
        let mut s = join(&self.title, &self.subtitle);
        if self.hole > 0.0 {
            s = join(&s, &self.center_text);
        }
        if s.is_empty() {
            s = if self.hole > 0.0 { "Donut chart".into() } else { "Pie chart".into() };
        }
        s.push(':');
        for (i, wedge) in self.wedges().iter().enumerate() {
            s += if i > 0 { ", " } else { " " };
            let name = &self.slices[wedge.index].name;
            if !name.is_empty() {
                s += &format!("{name} ");
            }
            s += &format!("{}%", wedge.percentage);
        }
        s
    }

    /// The parts of the chart with its circle's left edge at x, its top at
    /// y, the circle under its title, and of the outer radius r1
    fn layout(&self, all: &[Font], fonts: DonutFonts, x: f32, y: f32, r1: f32) -> Layout {
        let regular = &all[fonts.regular];
        let size = fonts.size;
        let mut top = y;
        let (mut title_baseline, mut subtitle_baseline) = (0.0, 0.0);
        if !self.title.is_empty() {
            let bold = &all[fonts.bold];
            title_baseline = top + ascent(bold, fonts.title_size);
            top = title_baseline + descent(bold, fonts.title_size);
        }
        if !self.subtitle.is_empty() {
            subtitle_baseline = top + ascent(regular, fonts.subtitle_size);
            top = subtitle_baseline + descent(regular, fonts.subtitle_size);
        }
        if top > y {
            // Room for a label at the top of the circle: its leader line goes
            // 15 points up, the label sits above its end; and half a line
            let (mut label, mut leader) = (0.0, 0.0);
            if !self.legend {
                let asc = ascent(regular, size);
                label = asc / 3.0 + asc;
                leader = 15.0;
            }
            top += leader + label + size / 2.0;
        }
        let (xc, yc) = (x + r1, top + r1);
        let wedges = self.wedges();
        let mut bounds = [x, y, x + 2.0 * r1, yc + r1];
        let mut pointers = Vec::new();
        if self.legend {
            bounds = union(bounds, self.legend_on(None, all, fonts, &wedges, x, yc + r1, r1));
        } else {
            pointers = wedges.iter().map(|w| self.pointer_of(regular, size, w, xc, yc, r1)).collect();
            move_apart(&mut pointers, body_height(regular, size), xc, yc, r1);
            for pointer in &pointers {
                bounds = union(bounds, pointer.bounds(regular, size));
            }
        }
        Layout { title_baseline, subtitle_baseline, xc, yc, wedges, pointers, bounds }
    }

    /// The box of the chart drawn at x, y with the outer radius: its circle,
    /// and its labels, which can reach past the circle on every side, or its
    /// legend. Its height has the title in it, its width does not
    pub fn measure(&self, all: &[Font], fonts: DonutFonts, x: f32, y: f32, r1: f32) -> Bounds {
        self.layout(all, fonts, x, y, r1).bounds
    }

    fn pointer_of(&self, font: &Font, size: f32, wedge: &Wedge, xc: f32, yc: f32, r1: f32) -> Pointer {
        let middle = (wedge.from + (wedge.from + wedge.sweep)) / 2.0 - 90.0;
        let p1 = point_at(xc, yc, r1, middle); // On the outer edge
        let p2 = point_at(xc, yc, r1 + 15.0, middle); // The elbow
        // A label wider than both the radius and six of its letters is
        // shortened
        let text = shorten(font, size, &self.slices[wedge.index].name, r1.max(6.0 * size));
        let right = trig::cos(middle as f64 * PI / 180.0) >= 0.0;
        Pointer { text, p1, p2, right, x_elbow: p2[0], y_end: p2[1] }
    }

    /// The box of the legend under the circle, whose bottom is at y: a
    /// swatch, the name and the percentage of each slice, in rows as wide as
    /// the circle; drawn when there is a page
    #[allow(clippy::too_many_arguments)]
    fn legend_on(
        &self,
        mut page: Option<&mut PageRef>,
        all: &[Font],
        fonts: DonutFonts,
        wedges: &[Wedge],
        x: f32,
        y: f32,
        r1: f32,
    ) -> Bounds {
        let font = &all[fonts.regular];
        let size = fonts.size;
        let body = body_height(font, size);
        let swatch = ascent(font, size);
        let gap = swatch / 2.0;
        let mut bounds = [x, y, x, y];
        let mut left = x;
        let mut baseline = y + 1.5 * body;
        for wedge in wedges {
            // A name too long for a row is shortened, its percentage kept
            let name = &self.slices[wedge.index].name;
            let mut text = format!("{}%", wedge.percentage);
            if !name.is_empty() {
                let after = format!(" {text}");
                let room = 2.0 * r1 - swatch - gap - width(font, size, &after);
                text = shorten(font, size, name, room) + &after;
            }
            let w = width(font, size, &text);
            if left > x && left + swatch + gap + w > x + 2.0 * r1 {
                left = x;
                baseline += 1.5 * body;
            }
            if let Some(p) = page.as_deref_mut() {
                p.set_brush_color(wedge.color);
                p.fill_rect(left as f64, (baseline - swatch) as f64, swatch as f64, swatch as f64);
                draw_text(p, fonts.regular, size, &text, left + swatch + gap, baseline, INK);
            }
            bounds[2] = bounds[2].max(left + swatch + gap + w);
            bounds[3] = baseline + descent(font, size);
            left += swatch + gap + w + body;
        }
        bounds
    }

    /// Draws the chart as one Figure, its circle's left edge at x, its top at
    /// y, and its circle of the outer radius r1 under its title, which begins
    /// at title_x and is shortened to the room; an error when no slice is
    /// above 0
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        p: &mut PageRef,
        fonts: DonutFonts,
        x: f32,
        y: f32,
        r1: f32,
        title_x: f32,
        room: f32,
    ) -> Result<(), String> {
        let at = self.layout(p.fonts, fonts, x, y, r1);
        if at.wedges.is_empty() {
            return Err("a donut chart has a value above 0 to draw at least".into());
        }
        let (xc, yc) = (at.xc, at.yc);
        let r2 = self.hole * r1;
        let size = fonts.size;
        let mut bounds = at.bounds;

        p.add_bdc("Figure", "", "", &self.description());
        p.save_graphics_state();
        p.set_default_stroke_dash_pattern();
        p.set_text_rotation(0.0);
        for (text, font, size, baseline, color) in [
            (&self.title, fonts.bold, fonts.title_size, at.title_baseline, INK),
            (&self.subtitle, fonts.regular, fonts.subtitle_size, at.subtitle_baseline, MUTED),
        ] {
            if !text.is_empty() {
                let text = shorten(&p.fonts[font], size, text, room);
                bounds[0] = bounds[0].min(title_x);
                bounds[2] = bounds[2].max(title_x + width(&p.fonts[font], size, &text));
                draw_text(p, font, size, &text, title_x, baseline, color);
            }
        }

        let middle_of_ring = (r1 + r2) / 2.0;
        // As long as an angle is across the middle of the ring
        let across = |sweep: f32| middle_of_ring * (sweep as f64 * PI / 180.0) as f32;
        let percent = fonts.percent_size;
        for (i, wedge) in at.wedges.iter().enumerate() {
            let to = wedge.from + wedge.sweep;
            draw_wedge(p, wedge.color, [xc, yc], r1, r2, wedge.from, to);
            if let Some(pointer) = at.pointers.get(i) {
                pointer.draw(p, fonts.regular, size);
            }
            // The percentage fits inside a slice of 15 degrees or more, as
            // long across the middle of the ring as it is wide, and in a ring
            // as wide as one and a half lines of it, or a pie
            let text = format!("{}%", wedge.percentage);
            let bold = &p.fonts[fonts.bold];
            let w = width(bold, percent, &text);
            let wide = r2 == 0.0 || r1 - r2 >= 1.5 * body_height(bold, percent);
            if wedge.sweep >= 15.0 && wide && w <= across(wedge.sweep) {
                let [px, py] = point_at(xc, yc, middle_of_ring, to - wedge.sweep / 2.0 - 90.0);
                let baseline = py + ascent(bold, percent) / 3.0;
                draw_text(p, fonts.bold, percent, &text, px - w / 2.0, baseline, label_color_on(wedge.color));
            }
        }
        // A thin white line between the slices, from the hole to the edge, at
        // most a quarter as wide as the thinner of the two slices is across
        // the middle of the ring, so that it does not cover a thin slice
        let count = at.wedges.len();
        if count > 1 {
            p.set_pen_color(WHITE);
            for (k, wedge) in at.wedges.iter().enumerate() {
                let thinner = wedge.sweep.min(at.wedges[(k + 1) % count].sweep);
                p.set_pen_width(1.5f32.min(0.25 * across(thinner)) as f64);
                let edge = wedge.from + wedge.sweep - 90.0;
                let [x1, y1] = point_at(xc, yc, r2, edge);
                let [x2, y2] = point_at(xc, yc, r1, edge);
                p.draw_line(x1 as f64, y1 as f64, x2 as f64, y2 as f64);
            }
        }
        if self.legend {
            let all = p.fonts;
            self.legend_on(Some(p), all, fonts, &at.wedges, x, yc + r1, r1);
        }
        // The text in the hole, as large as one and a half labels or as fits,
        // at three quarters of a label at least, shortened to fit there
        if r2 > 0.0 && !self.center_text.is_empty() {
            let bold = &p.fonts[fonts.bold];
            let mut text = self.center_text.clone();
            let mut text_size = 1.5 * size;
            let mut w = width(bold, text_size, &text);
            if w > 1.6 * r2 {
                text_size = (text_size * (1.6 * r2) / w).max(0.75 * size);
                text = shorten(bold, text_size, &text, 1.6 * r2);
                w = width(bold, text_size, &text);
            }
            let baseline = yc + (ascent(bold, text_size) - descent(bold, text_size)) / 2.0;
            draw_text(p, fonts.bold, text_size, &text, xc - w / 2.0, baseline, INK);
        }
        p.restore_graphics_state();
        let [left, top, right, bottom] = bounds.map(f64::from);
        p.set_figure_bounding_box(left, top, right - left, bottom - top);
        p.add_emc();
        Ok(())
    }
}

impl Pointer {
    /// The end of the line along the label, or of a short one without it
    fn x_end(&self, font: &Font, size: f32) -> f32 {
        let length = if self.text.is_empty() { 20.0 } else { width(font, size, &self.text) + 4.0 };
        if self.right { self.x_elbow + length } else { self.x_elbow - length }
    }

    /// The left and the baseline of the label, just above its line
    fn label_at(&self, font: &Font, size: f32) -> Xy {
        let left = if self.right { self.x_elbow } else { self.x_end(font, size) };
        [left + 2.0, self.y_end - ascent(font, size) / 3.0]
    }

    fn bounds(&self, font: &Font, size: f32) -> Bounds {
        let x_end = self.x_end(font, size);
        let line = [
            self.p1[0].min(self.x_elbow).min(x_end),
            self.p1[1].min(self.y_end),
            self.p1[0].max(self.x_elbow).max(x_end),
            self.p1[1].max(self.y_end),
        ];
        if self.text.is_empty() {
            return line;
        }
        let [x, baseline] = self.label_at(font, size);
        let right = x + width(font, size, &self.text);
        union(line, [x, baseline - ascent(font, size), right, baseline + descent(font, size)])
    }

    /// The line, from the edge to the elbow and along to its end, thin and
    /// gray, and the label above it
    fn draw(&self, p: &mut PageRef, font: FontId, size: f32) {
        let x_end = self.x_end(&p.fonts[font], size);
        p.set_pen_color(LEADER);
        p.set_pen_width(0.75);
        p.move_to(self.p1[0] as f64, self.p1[1] as f64);
        p.line_to(self.x_elbow as f64, self.y_end as f64);
        p.line_to(x_end as f64, self.y_end as f64);
        p.stroke_path();
        if !self.text.is_empty() {
            let [x, baseline] = self.label_at(&p.fonts[font], size);
            draw_text(p, font, size, &self.text, x, baseline, INK);
        }
    }
}

/// Moves the labels on each side of the circle apart, top to bottom, where one
/// would meet the one above it, and each moved label's elbow out to where its
/// height leaves the circle, 15 points past its edge
fn move_apart(pointers: &mut [Pointer], line: f32, xc: f32, yc: f32, r1: f32) {
    for side in [true, false] {
        let mut labels: Vec<&mut Pointer> =
            pointers.iter_mut().filter(|p| p.right == side && !p.text.is_empty()).collect();
        // Top to bottom, and labels at one height in the order of their slices
        labels.sort_by(|a, b| a.y_end.total_cmp(&b.y_end));
        for k in 1..labels.len() {
            labels[k].y_end = labels[k].y_end.max(labels[k - 1].y_end + line);
        }
        let r3 = r1 + 15.0;
        for label in labels {
            if label.y_end == label.p2[1] {
                continue; // Where it was
            }
            let dy = label.y_end - yc;
            let mut out = 0.0;
            if dy.abs() < r3 {
                out = (r3 as f64 * r3 as f64 - dy as f64 * dy as f64).sqrt() as f32;
            }
            label.x_elbow = if label.right { label.p2[0].max(xc + out) } else { label.p2[0].min(xc - out) };
        }
    }
}

/// The point of the circle at the angle, in degrees, clockwise from the right
fn point_at(xc: f32, yc: f32, radius: f32, angle: f32) -> Xy {
    let radians = angle as f64 * PI / 180.0;
    [xc + radius * trig::cos(radians) as f32, yc + radius * trig::sin(radians) as f32]
}

/// The two control points of the Bézier curve of the arc from p0 to p3, a
/// quarter of a circle at most
fn control_points(xc: f32, yc: f32, p0: Xy, p3: Xy) -> [Xy; 2] {
    let (ax, ay) = (p0[0] - xc, p0[1] - yc);
    let (bx, by) = (p3[0] - xc, p3[1] - yc);
    let q1 = ax * ax + ay * ay;
    let q2 = q1 + ax * bx + ay * by;
    // An arc of radius zero, the center of a pie chart, or of no angle has
    // its control points at its ends; the formula would divide 0 by 0
    let cross = ax * by - ay * bx;
    let mut k2 = 0.0;
    if cross != 0.0 {
        k2 = (4.0f32 / 3.0) * (((2.0 * q1 * q2) as f64).sqrt() as f32 - q2) / cross;
    }
    [[xc + ax - k2 * ay, yc + ay + k2 * ax], [xc + bx + k2 * by, yc + by - k2 * bx]]
}

/// Fills the slice from the angle a1 to a2, in degrees clockwise from the top:
/// along the outer edge, and back along the hole's
fn draw_wedge(p: &mut PageRef, color: i64, [xc, yc]: Xy, r1: f32, r2: f32, a1: f32, a2: f32) {
    // Its arcs, a quarter of a circle each and the rest: the angles they
    // begin and end at
    let (mut from, to) = (a1 - 90.0, a2 - 90.0);
    let mut arcs: Vec<(f32, f32)> = Vec::new();
    while to - from > 90.0 {
        arcs.push((from, from + 90.0));
        from += 90.0;
    }
    arcs.push((from, to));

    p.set_brush_color(color);
    let [x, y] = point_at(xc, yc, r1, arcs[0].0);
    p.move_to(x as f64, y as f64);
    let curve = |p: &mut PageRef, radius: f32, from: f32, to: f32, back: bool| {
        let (p0, p3) = (point_at(xc, yc, radius, from), point_at(xc, yc, radius, to));
        let [c1, c2] = control_points(xc, yc, p0, p3);
        let [a, b, c] = if back { [c2, c1, p0] } else { [c1, c2, p3] };
        p.curve_to(a[0] as f64, a[1] as f64, b[0] as f64, b[1] as f64, c[0] as f64, c[1] as f64);
    };
    for &(from, to) in &arcs {
        curve(p, r1, from, to, false);
    }
    let [x, y] = point_at(xc, yc, r2, to);
    p.line_to(x as f64, y as f64);
    for &(from, to) in arcs.iter().rev() {
        curve(p, r2, from, to, true);
    }
    p.fill_path();
}

/// The whole percentage of each slice, by the largest remainder, so that they
/// add up to 100: each rounded alone, 90 and six of 1.5 were 91 and six of 2
fn percentages_of(values: &[f32], total: f32) -> Vec<i32> {
    let mut percentages = vec![0; values.len()];
    let mut remainders = vec![-1f64; values.len()];
    for (i, &value) in values.iter().enumerate().filter(|(_, v)| **v > 0.0) {
        let exact = value as f64 * 100.0 / total as f64;
        percentages[i] = exact.floor() as i32;
        remainders[i] = exact - exact.floor();
    }
    // The points left over to the largest remainders, the first of equal ones
    for _ in percentages.iter().sum::<i32>()..100 {
        let mut largest: Option<usize> = None;
        for (i, &remainder) in remainders.iter().enumerate() {
            if remainder >= 0.0 && largest.is_none_or(|l| remainder > remainders[l]) {
                largest = Some(i);
            }
        }
        let Some(largest) = largest else { break };
        percentages[largest] += 1;
        remainders[largest] = -1.0;
    }
    percentages
}

/// The box that holds the two
fn union(a: Bounds, b: Bounds) -> Bounds {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// The color of a label on the color: white or ink, whichever contrasts more
/// with it, by the WCAG contrast ratio, or a near black when that is less than
/// 4.5:1
fn label_color_on(color: i64) -> i64 {
    let l = luminance(color) + 0.05;
    let ink = luminance(INK) + 0.05;
    if l * l <= 1.05 * ink {
        return if 1.05 / l >= 4.5 { WHITE } else { DARK };
    }
    if l / ink >= 4.5 { INK } else { DARK }
}

/// The relative luminance of the color, as WCAG defines it
fn luminance(color: i64) -> f64 {
    let linear = |component: i64| {
        let c = (component & 0xFF) as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { libm::pow((c + 0.055) / 1.055, 2.4) }
    };
    0.2126 * linear(color >> 16) + 0.7152 * linear(color >> 8) + 0.0722 * linear(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(slices: &[(&str, f32)]) -> DonutChart {
        DonutChart {
            title: String::new(),
            subtitle: String::new(),
            center_text: String::new(),
            alt: String::new(),
            slices: slices.iter().map(|&(name, value)| Slice { name: name.into(), value, color: None }).collect(),
            hole: 0.6,
            legend: false,
        }
    }

    #[test]
    fn the_description_has_each_slice_and_its_percentage() {
        let mut c = chart(&[("Apples", 25.0), ("Oranges", 75.0)]);
        assert_eq!(c.description(), "Donut chart: Apples 25%, Oranges 75%");
        c.title = "Fruit".into();
        c.subtitle = "this week".into();
        c.center_text = "100 crates".into();
        assert_eq!(c.description(), "Fruit. This week. 100 crates: Apples 25%, Oranges 75%");
        c.hole = 0.0; // A pie has no hole to write in
        assert_eq!(c.description(), "Fruit. This week: Apples 25%, Oranges 75%");
        c.alt = "Most are oranges.".into();
        assert_eq!(c.description(), "Most are oranges.");
        let mut pie = chart(&[("", 1.0)]);
        pie.hole = 0.0;
        assert_eq!(pie.description(), "Pie chart: 100%");
    }

    #[test]
    fn the_percentages_add_up_to_100() {
        let mut slices = vec![("Big", 90.0)];
        slices.extend([("s", 1.5); 6]);
        let percentages: Vec<i32> = chart(&slices).wedges().iter().map(|w| w.percentage).collect();
        assert_eq!(percentages, [91, 2, 2, 2, 1, 1, 1]);
    }

    #[test]
    fn a_value_that_is_not_above_0_has_no_slice() {
        let c = chart(&[("a", 1.0), ("zero", 0.0), ("nan", f32::NAN), ("inf", f32::INFINITY), ("b", 3.0)]);
        assert_eq!(c.description(), "Donut chart: a 25%, b 75%");
        assert!(!chart(&[("a", 0.0)]).has_slices());
        // Their sum past the largest f32
        assert_eq!(chart(&[("a", 3e38), ("b", 3e38)]).description(), "Donut chart: a 50%, b 50%");
    }

    #[test]
    fn the_last_slice_is_not_the_color_of_the_first_beside_it() {
        let wedges = chart(&[("", 1.0); 11]).wedges();
        assert_eq!(wedges[0].color, PALETTE[0]);
        assert_eq!(wedges[10].color, PALETTE[1]);
    }

    #[test]
    fn a_percentage_is_white_or_dark_by_its_slice() {
        assert_eq!(label_color_on(0x4E79A7), WHITE);
        assert_eq!(label_color_on(0xF28E2C), INK);
        assert_eq!(label_color_on(0xFF0000), DARK);
    }

    #[test]
    fn labels_that_would_meet_are_moved_apart() {
        let label =
            |y: f32| Pointer { text: "a".into(), p1: [0.0, y], p2: [80.0, y], right: true, x_elbow: 80.0, y_end: y };
        let mut pointers = [label(100.0), label(104.0), label(150.0)];
        move_apart(&mut pointers, 12.0, 0.0, 100.0, 85.0);
        assert_eq!(pointers.iter().map(|p| p.y_end).collect::<Vec<_>>(), [100.0, 112.0, 150.0]);
        assert_eq!(pointers[0].x_elbow, 80.0);
        assert!(pointers[1].x_elbow > 99.0, "past the circle: {}", pointers[1].x_elbow);
        assert_eq!(pointers[2].x_elbow, 80.0);
    }
}
