//! The line chart of the JSON's lineChart, as PDFjet's SimpleLineChart draws
//! it in Java, C#, Go and Swift: a few lines over time, or over any
//! categories in their order, left to right, each line labeled at its right
//! end with its name and its last value, so that it needs no legend; one
//! line highlighted navy, its label bold, the others gray. A light
//! horizontal grid alone, no border, on a light panel, with a title and a
//! subtitle at the top left. A value missing (null) leaves a gap in its
//! line. A value outside a range that is set cuts its line at the edge of
//! the plot, and the chart says how many are, under the plot and in its
//! description. One Figure, described from its data unless its alt is given.
//!
//! In f32, as the four ports compute it (chart_scale.rs).

use crate::chart_scale::{
    Axis, GRID, HIGHLIGHT, MUTED, PlotFonts, ascent, axis_label_step, axis_of, begin_plot_figure, body_height,
    chart_pad, descent, digits_of, draw_axis_titles, draw_text, draw_titles, format, format_significant,
    fraction_digits_of, group_digits, held, join, no_room_message, on_axis, outside_note, placed, placed_step,
    plot_left, plot_top_and_bottom, punctuation_after, scaled, shorten, step_significant, subtitle_size, title_top,
    width, with_note,
};
use crate::font::FontId;
use crate::page::{PageRef, ROUND_JOIN};

/// The gray of the lines that are not highlighted
const LINE: i64 = 0x8C96A3;

/// A line: its name and a value for each category, NaN where it has none
pub struct Line {
    pub name: String,
    pub values: Vec<f32>,
}

pub struct LineChart {
    pub title: String,
    pub subtitle: String,
    pub x_axis_title: String,
    pub y_axis_title: String,
    pub alt: String,
    pub categories: Vec<String>,
    pub lines: Vec<Line>,
    pub highlight: Option<usize>,
    pub markers: bool,
    pub value_labels: bool,
    pub area_filled: bool,
    /// The range of the vertical axis, set; else that of the values
    pub y_range: Option<(f32, f32)>,
}

impl Line {
    /// The value at the category, when the line has one there
    fn value_of(&self, i: usize) -> Option<f32> {
        self.values.get(i).copied().filter(|v| v.is_finite())
    }
}

impl LineChart {
    /// The number of categories: those set, or the longest line's values
    fn count(&self) -> usize {
        if !self.categories.is_empty() {
            return self.categories.len();
        }
        self.lines.iter().map(|l| l.values.len()).max().unwrap_or(0)
    }

    /// Every value of the lines, in their order
    fn values(&self) -> Vec<f32> {
        let n = self.count();
        self.lines.iter().flat_map(|l| (0..n).filter_map(|j| l.value_of(j))).collect()
    }

    /// The axis of the values, and the digits its numbers and the values
    /// are written with
    fn axis(&self) -> (Axis, i32) {
        let values = self.values();
        if values.is_empty() {
            return (Axis { min: 0.0, max: 1.0, lines: 1 }, 2);
        }
        let axis = axis_of(&values, self.y_range);
        (axis, digits_of((axis.max - axis.min) / axis.lines as f32))
    }

    /// A number of the axis, with the decimals its step needs, its digits
    /// grouped
    fn label(value: f32, step: f32, digits: i32) -> String {
        let least = fraction_digits_of(step, digits);
        group_digits(&format_significant(value, least, digits, step_significant(value, step)))
    }

    /// A value of a line, as its label writes it
    fn value(v: f32, digits: i32) -> String {
        group_digits(&format(v, 0, digits))
    }

    fn category(&self, i: usize) -> &str {
        self.categories.get(i).map_or("", String::as_str)
    }

    fn font_of(&self, index: usize, fonts: PlotFonts) -> FontId {
        if Some(index) == self.highlight { fonts.bold } else { fonts.regular }
    }

    /// The label at the end of the line of the index, its name shortened to
    /// a quarter of the chart and its last value; and that value's category
    fn end_of(&self, p: &PageRef, fonts: PlotFonts, index: usize, w: f32, digits: i32) -> Option<(String, usize)> {
        let line = &self.lines[index];
        let i = self.last_of(line)?;
        let font = &p.fonts[self.font_of(index, fonts)];
        let name = shorten(font, fonts.size, &line.name, 0.25 * w);
        Some((format!("{name} {}", Self::value(line.values[i], digits)), i))
    }

    fn last_of(&self, line: &Line) -> Option<usize> {
        (0..self.count()).rev().find(|&i| line.value_of(i).is_some())
    }

    /// What the chart says of its values outside a range that is set
    fn outside_note(&self) -> String {
        let Some((lo, hi)) = self.y_range else {
            return String::new();
        };
        let range = Axis { min: lo, max: hi, lines: 1 };
        let count = self.values().iter().filter(|&&v| !on_axis(v, range)).count();
        outside_note(count, "value")
    }

    /// The alternate description: the alt given, or the title, the
    /// categories and, for each line, its first and last values and its
    /// highest; and the values outside a range that is set
    pub fn description(&self) -> String {
        if !self.alt.trim().is_empty() {
            return with_note(&self.alt, &self.outside_note());
        }
        let (_, digits) = self.axis();
        let mut s = join(&self.title, &self.subtitle);
        if s.is_empty() {
            s = "Line chart".into();
        }
        let n = self.count();
        if n > 0 && !self.category(0).is_empty() {
            let mut end = n - 1;
            while end > 0 && self.category(end).is_empty() {
                end -= 1;
            }
            s = format!("{s}{} {}", punctuation_after(&s, ","), self.category(0));
            if end > 0 {
                s += &format!(" to {}", self.category(end));
            }
        }
        s += punctuation_after(&s, ":");
        for (i, line) in self.lines.iter().enumerate() {
            let (mut first, mut last, mut high): (Option<usize>, usize, usize) = (None, 0, 0);
            for j in 0..n {
                let Some(v) = line.value_of(j) else { continue };
                if first.is_none() || v > line.values[high] {
                    high = j;
                }
                first.get_or_insert(j);
                last = j;
            }
            if i > 0 {
                s += ";";
            }
            s += &format!(" {}", line.name);
            let Some(first) = first else {
                s += " has no values";
                continue;
            };
            if first == last {
                s += &format!(" {}", Self::value(line.values[first], digits));
                continue;
            }
            let (from, to) = (Self::value(line.values[first], digits), Self::value(line.values[last], digits));
            s += &format!(" from {from} to {to}");
            if high != first && high != last {
                s += &format!(", highest {}", Self::value(line.values[high], digits));
                if !self.category(high).is_empty() {
                    s += &format!(" in {}", self.category(high));
                }
            }
        }
        let note = self.outside_note();
        if !note.is_empty() {
            s += &format!("; {note}");
        }
        let end = punctuation_after(&s, ".");
        s + end
    }

    /// Draws the chart at x, y, w by h, as one Figure; an error when its
    /// plot, its numbers and its labels have no room in it
    pub fn draw(&self, p: &mut PageRef, fonts: PlotFonts, x: f32, y: f32, w: f32, h: f32) -> Result<(), String> {
        let n = self.count();
        let values = self.values();
        if values.is_empty() {
            return Err("a line chart has a value to draw at least".into());
        }
        let regular = fonts.regular;
        let size = fonts.size;
        let pad = chart_pad(fonts);
        let asc = ascent(&p.fonts[regular], size);
        let body = body_height(&p.fonts[regular], size);
        let (axis, digits) = self.axis();
        let step = (axis.max - axis.min) / axis.lines as f32;

        // The plot: right of the y title and the widest number, left of the
        // widest label at the end of a line, above the categories and the x
        // title
        let mut widest: f32 = 0.0;
        for i in 0..=axis.lines {
            let label = Self::label(axis.min + step * i as f32, step, digits);
            widest = widest.max(width(&p.fonts[regular], size, &label));
        }
        let mut end_width: f32 = 0.0;
        for i in 0..self.lines.len() {
            if let Some((label, _)) = self.end_of(p, fonts, i, w, digits) {
                end_width = end_width.max(width(&p.fonts[self.font_of(i, fonts)], size, &label));
            }
        }
        let mut left = plot_left(fonts, x, widest, &self.y_axis_title);
        let mut right = x + w - pad - end_width - size / 2.0;
        // Room for the halves of the first and the last category, centered
        // under the ends of the plot
        if n > 1 {
            left = left.max(x + pad / 2.0 + width(&p.fonts[regular], size, self.category(0)) / 2.0);
            right = right.min(x + w - pad / 2.0 - width(&p.fonts[regular], size, self.category(n - 1)) / 2.0);
        }
        let top_of_plot = title_top(p.fonts, fonts, &self.title, &self.subtitle);
        let (top, bottom, note) =
            plot_top_and_bottom(p.fonts, fonts, y, h, top_of_plot, &self.x_axis_title, self.outside_note());
        if right <= left || bottom <= top {
            return Err(no_room_message("a line chart", w, h));
        }
        let x_at = |i: usize| {
            if n == 1 { (left + right) / 2.0 } else { left + (i as f32 * (right - left)) / (n - 1) as f32 }
        };
        let y_at = |v: f32| bottom - scaled(held(v, axis) - axis.min, bottom - top, axis.max - axis.min);
        let fx = |v: f32| v as f64;

        begin_plot_figure(p, &self.description(), x, y, w, h);
        draw_titles(p, fonts, &self.title, &self.subtitle, x, y, w);

        // The horizontal grid and its numbers, and the categories under the
        // plot, each where it leaves the one before it room
        p.set_pen_color(GRID);
        p.set_pen_width(0.5);
        let every = axis_label_step((bottom - top) / axis.lines as f32, body, axis.lines);
        for i in 0..=axis.lines {
            let v = axis.min + step * i as f32;
            let gy = y_at(v);
            p.draw_line(fx(left), fx(gy), fx(right), fx(gy));
            if i % every == 0 {
                let label = Self::label(v, step, digits);
                let lw = width(&p.fonts[regular], size, &label);
                draw_text(p, regular, size, &label, left - size / 2.0 - lw, gy + asc / 2.0, MUTED);
            }
        }
        let widths: Vec<f32> = (0..n).map(|i| width(&p.fonts[regular], size, self.category(i))).collect();
        let widest_category = widths.iter().copied().fold(0.0, f32::max);
        let mut every = 1;
        if n > 1 {
            every = axis_label_step((right - left) / (n - 1) as f32, widest_category + pad, n as i32 - 1) as usize;
        }
        let centers: Vec<f32> = (0..n).map(x_at).collect();
        let (lo, hi) = (x + pad / 2.0, x + w - pad / 2.0);
        let every = placed_step(every, &centers, &widths, lo, hi, pad / 2.0);
        for i in (0..n).step_by(every) {
            let at = placed(centers[i], widths[i], lo, hi);
            draw_text(p, regular, size, self.category(i), at, bottom + 1.4 * size, MUTED);
        }
        draw_axis_titles(
            p,
            fonts,
            &self.x_axis_title,
            &self.y_axis_title,
            &note,
            (left, right, top, bottom),
            (x, y, w, h),
        );

        // The lines, the highlighted one last, over the others, broken where
        // a value is missing
        let highlight = self.highlight.filter(|&i| i < self.lines.len());
        let mut order: Vec<usize> = (0..self.lines.len()).filter(|&i| Some(i) != highlight).collect();
        order.extend(highlight);
        // A value outside a range that is set is drawn past the plot, and
        // the lines are clipped at its edges, and as far past them as a dot
        // is wide
        let outside = values.iter().any(|&v| !on_axis(v, axis));
        if outside {
            let edge = 0.25 * size + 1.0;
            p.save_graphics_state();
            p.clip_rect(fx(left - edge), fx(top - edge), fx(right - left + 2.0 * edge), fx(bottom - top + 2.0 * edge));
        }
        // The areas of the lines, each run of values to 0, or to the edge of
        // the plot nearest 0 when 0 is outside it, in a tint of its color
        if self.area_filled {
            let zero = y_at(0f32.max(axis.min).min(axis.max));
            for &i in &order {
                let line = &self.lines[i];
                p.set_brush_color(tint(if Some(i) == highlight { HIGHLIGHT } else { LINE }));
                let mut start: Option<usize> = None;
                for j in 0..=n {
                    if j < n && line.value_of(j).is_some() {
                        start.get_or_insert(j);
                        continue;
                    }
                    if let Some(s) = start.filter(|&s| j - 1 > s) {
                        p.move_to(fx(x_at(s)), fx(zero));
                        for k in s..j {
                            p.line_to(fx(x_at(k)), fx(y_at(line.values[k])));
                        }
                        p.line_to(fx(x_at(j - 1)), fx(zero));
                        p.fill_path();
                    }
                    start = None;
                }
            }
        }
        for &i in &order {
            let line = &self.lines[i];
            let (color, pen) = if Some(i) == highlight { (HIGHLIGHT, 2.0) } else { (LINE, 1.5) };
            p.set_pen_color(color);
            p.set_pen_width(pen);
            p.set_line_join_style(ROUND_JOIN); // No spike at a sharp peak
            let mut drawing = false;
            for j in 0..n {
                let Some(v) = line.value_of(j) else {
                    if drawing {
                        p.stroke_path();
                    }
                    drawing = false;
                    continue;
                };
                if drawing {
                    p.line_to(fx(x_at(j)), fx(y_at(v)));
                } else {
                    p.move_to(fx(x_at(j)), fx(y_at(v)));
                    drawing = true;
                }
            }
            if drawing {
                p.stroke_path();
            }
            // A dot at each value, or at a value alone between gaps, which a
            // line of no length did not show
            p.set_brush_color(color);
            for j in 0..n {
                let before = j > 0 && line.value_of(j - 1).is_some();
                let after = j + 1 < n && line.value_of(j + 1).is_some();
                if let Some(v) = line.value_of(j)
                    && (self.markers || (!before && !after))
                {
                    p.fill_circle(fx(x_at(j)), fx(y_at(v)), fx(0.25 * size));
                }
            }
        }
        if outside {
            p.restore_graphics_state();
        }

        // The values by their points, where the line leaves them room: above
        // a peak, under a valley, above and before a point on a rise, above
        // and after one on a fall; but those outside the axis and the last
        // of each line, which its label at the end has
        if self.value_labels {
            let small = subtitle_size(fonts);
            let gap = 0.5 * size;
            let small_ascent = ascent(&p.fonts[regular], small);
            let small_descent = descent(&p.fonts[regular], small);
            for &i in &order {
                let line = &self.lines[i];
                let last = self.last_of(line).unwrap_or(0);
                let color = if Some(i) == highlight { HIGHLIGHT } else { MUTED };
                for j in 0..last {
                    let Some(v) = line.value_of(j).filter(|&v| on_axis(v, axis)) else { continue };
                    let previous = if j > 0 { line.value_of(j - 1) } else { None };
                    let opens = previous.is_none(); // The first of its run
                    let before = previous.unwrap_or(v);
                    let after = line.value_of(j + 1).unwrap_or(v);
                    let text = Self::value(v, digits);
                    let tw = width(&p.fonts[regular], small, &text);
                    let (px, py) = (x_at(j), y_at(v));
                    let mut lx = px - tw / 2.0;
                    let mut at = py - gap;
                    if opens && after > v {
                        // The start of a rise
                        lx = px + gap;
                        at = (py + gap + small_ascent).min(bottom - small_descent);
                    } else if opens && after < v {
                        // The start of a fall
                        lx = px + gap;
                    } else if before > v && after > v {
                        // A valley
                        at = py + gap + small_ascent;
                        if at > bottom {
                            at = py - gap;
                        }
                    } else if before < v && after > v {
                        // A rise
                        lx = px - gap - tw;
                    } else if before > v && after < v {
                        // A fall
                        lx = px + gap;
                    }
                    if at - small_ascent < top - asc / 2.0 {
                        at = py + gap + small_ascent; // Under a point at the top
                    }
                    draw_text(p, regular, small, &text, lx, at, color);
                }
            }
        }

        // The labels at the ends of the lines, moved apart where they would
        // meet
        struct EndLabel {
            text: String,
            index: usize,
            y: f32,
        }
        let mut labels: Vec<EndLabel> = Vec::new();
        for i in 0..self.lines.len() {
            if let Some((text, j)) = self.end_of(p, fonts, i, w, digits) {
                // At the end of its line, or at the edge of the plot it is past
                let end = top.max(bottom.min(y_at(self.lines[i].values[j])));
                labels.push(EndLabel { text, index: i, y: end + asc / 2.0 });
            }
        }
        // As many as the height of the plot holds, a line apart, the
        // highlighted one first and then the others in their order
        let mut room = labels.len();
        let rows = (bottom - top) / body;
        if body > 0.0 && rows < room as f32 {
            room = rows.max(0.0) as usize + 1;
        }
        if labels.len() > room {
            let (mut kept, rest): (Vec<EndLabel>, Vec<EndLabel>) =
                labels.into_iter().partition(|l| Some(l.index) == highlight);
            for label in rest {
                if kept.len() < room {
                    kept.push(label);
                }
            }
            labels = kept;
        }
        labels.sort_by(|a, b| a.y.total_cmp(&b.y));
        for k in 1..labels.len() {
            labels[k].y = labels[k].y.max(labels[k - 1].y + body);
        }
        // and up from the bottom of the plot, when the last is pushed past it
        if let Some(last) = labels.len().checked_sub(1) {
            labels[last].y = labels[last].y.min(bottom + asc / 2.0);
            for k in (0..last).rev() {
                labels[k].y = labels[k].y.min(labels[k + 1].y - body);
            }
        }
        for label in &labels {
            let color = if Some(label.index) == highlight { HIGHLIGHT } else { MUTED };
            let font = self.font_of(label.index, fonts);
            draw_text(p, font, size, &label.text, right + size / 2.0, label.y, color);
        }

        p.restore_graphics_state();
        p.set_figure_bounding_box(fx(x), fx(y), fx(w), fx(h));
        p.add_emc();
        Ok(())
    }
}

/// A tint of the color, a quarter of it over three quarters of white
fn tint(c: i64) -> i64 {
    let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    (((r + 3 * 255) / 4) << 16) | (((g + 3 * 255) / 4) << 8) | ((b + 3 * 255) / 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart() -> LineChart {
        LineChart {
            title: "Revenue".into(),
            subtitle: "thousands of dollars".into(),
            x_axis_title: String::new(),
            y_axis_title: String::new(),
            alt: String::new(),
            categories: ["2022", "2023", "2024", "2025"].map(String::from).to_vec(),
            lines: vec![
                Line { name: "North".into(), values: vec![10.0, 30.0, 20.0, 25.0] },
                Line { name: "South".into(), values: vec![5.0, f32::NAN, 15.0, 15.0] },
                Line { name: "West".into(), values: vec![f32::NAN; 4] },
            ],
            highlight: Some(0),
            markers: false,
            value_labels: false,
            area_filled: false,
            y_range: None,
        }
    }

    #[test]
    fn the_description_has_each_line_from_its_first_to_its_last_value() {
        assert_eq!(
            chart().description(),
            "Revenue. Thousands of dollars, 2022 to 2025: North from 10 to 25, highest 30 in 2023; \
             South from 5 to 15, highest 15 in 2024; \
             West has no values."
        );
    }

    #[test]
    fn values_outside_a_range_set_are_counted() {
        let mut c = chart();
        c.y_range = Some((0.0, 20.0));
        assert!(c.description().ends_with("; 2 values outside the range."), "{}", c.description());
        c.alt = "Revenue grew".into();
        assert_eq!(c.description(), "Revenue grew. 2 values outside the range.");
    }

    #[test]
    fn the_tint_is_a_quarter_of_the_color() {
        assert_eq!(tint(0x000000), 0xBFBFBF);
        assert_eq!(tint(0xFFFFFF), 0xFFFFFF);
    }
}
