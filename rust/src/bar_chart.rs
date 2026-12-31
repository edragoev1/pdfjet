//! The bar chart of the JSON's barChart: horizontal bars that compare a few
//! values, as PDFjet's SimpleBarChart draws them in Java, C#, Go and Swift. A
//! name at the left of each bar, its value at its end; no axis, grid or
//! legend; a light panel, a title and a subtitle at the top. One bar can be
//! highlighted, navy, its name and value bold: the bar of an index, or of the
//! lowest or the highest value. Each bar is as long as its share of the
//! largest value. A dashed line can mark a value across the bars, a target or
//! an average. One Figure, described from its title and values unless its
//! alt is given; meant to stand beside a table of the same numbers.

use crate::font::{Font, FontId, f, runes_of};
use crate::page::{PageRef, color_to_rgb};

const PANEL: i64 = 0xF1F3F6;
const BAR: i64 = 0xA7AFB8;
const HIGHLIGHT: i64 = 0x1F3A5F;
const INK: i64 = 0x22262B;
const MUTED: i64 = 0x5F6873;

/// Which bar is highlighted
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Highlight {
    None,
    Index(usize),
    Lowest,
    Highest,
}

pub struct BarChart {
    pub title: String,
    pub subtitle: String,
    pub names: Vec<String>,
    pub values: Vec<f64>,
    pub highlight: Highlight,
    /// The reference line: its value and its label
    pub reference: Option<(f64, String)>,
    /// The digits after the decimal point of every value; else as many as
    /// a value needs, two at most
    pub fraction_digits: Option<usize>,
    pub alt: String,
}

/// The fonts of a chart: the bold one for the title and the highlighted bar,
/// the regular one for the rest; the size of the title and of the bars' text
#[derive(Clone, Copy)]
pub struct ChartFonts {
    pub bold: FontId,
    pub regular: FontId,
    pub title_size: f64,
    pub size: f64,
}

impl BarChart {
    /// The index of the highlighted bar: the one given, or the first of the
    /// lowest or of the highest value
    fn highlighted(&self) -> Option<usize> {
        let best = |better: fn(f64, f64) -> bool| {
            let mut best: Option<usize> = None;
            for (i, &v) in self.values.iter().enumerate() {
                if best.is_none_or(|b| better(v, self.values[b])) {
                    best = Some(i);
                }
            }
            best
        };
        match self.highlight {
            Highlight::None => None,
            Highlight::Index(i) => Some(i),
            Highlight::Lowest => best(|a, b| a < b),
            Highlight::Highest => best(|a, b| a > b),
        }
    }

    /// The value of the reference line, when one is drawn: at 0 it needs a
    /// bar to be scaled by
    fn reference_value(&self) -> Option<f64> {
        self.reference.as_ref().map(|r| r.0).filter(|&v| v > 0.0 || (v == 0.0 && self.values.iter().any(|&b| b > 0.0)))
    }

    /// "Target 50", or "50" with no label
    fn reference_text(&self) -> String {
        match &self.reference {
            Some((v, label)) if !label.is_empty() => format!("{label} {}", self.label(*v)),
            Some((v, _)) => self.label(*v),
            None => String::new(),
        }
    }

    /// The value written at the end of a bar: its digits grouped in
    /// thousands, 23,507.5
    pub fn label(&self, value: f64) -> String {
        let digits = self.fraction_digits.unwrap_or(2);
        let mut text = format!("{value:.digits$}");
        if self.fraction_digits.is_none() && text.contains('.') {
            text = text.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        if text.trim_start_matches('-').bytes().all(|b| b == b'0' || b == b'.') {
            text = text.trim_start_matches('-').to_string(); // No -0
        }
        group_digits(&text)
    }

    fn pad(fonts: ChartFonts) -> f64 {
        fonts.size
    }

    fn subtitle_size(fonts: ChartFonts) -> f64 {
        f(0.8 * fonts.size)
    }

    fn row_height(fonts: ChartFonts) -> f64 {
        f(2.4 * fonts.size)
    }

    /// The height above the first bar: the padding, the title, the subtitle
    fn top(&self, all: &[Font], fonts: ChartFonts) -> f64 {
        let mut top = Self::pad(fonts);
        if !self.title.is_empty() {
            let b = &all[fonts.bold];
            top = f(top + f(b.get_ascent(fonts.title_size) + b.get_descent(fonts.title_size)));
        }
        if !self.subtitle.is_empty() {
            top = f(top + f(1.4 * Self::subtitle_size(fonts)));
        }
        if !self.title.is_empty() || !self.subtitle.is_empty() {
            top = f(top + fonts.size);
        }
        top
    }

    /// The height of the chart: its padding, its title and subtitle, a row
    /// for each bar, and the reference line's label under them
    pub fn height(&self, all: &[Font], fonts: ChartFonts) -> f64 {
        let mut h =
            f(f(self.top(all, fonts) + f(self.values.len() as f64 * Self::row_height(fonts))) + Self::pad(fonts));
        if self.reference_value().is_some() {
            h = f(h + f(1.4 * Self::subtitle_size(fonts)));
        }
        h
    }

    /// The alternate description: the alt given, or the title, the subtitle
    /// and the values: "Speed. Seconds, lower is better: A 1.2, B 3.4."
    pub fn description(&self) -> String {
        if !self.alt.trim().is_empty() {
            return self.alt.clone();
        }
        let mut s = join(&self.title, &self.subtitle);
        if s.is_empty() {
            s = "Bar chart".into();
        }
        let mut separator = format!("{} ", punctuation_after(&s, ":"));
        for (name, &value) in self.names.iter().zip(&self.values) {
            s += &format!("{separator}{name} {}", self.label(value));
            separator = ", ".into();
        }
        if let Some(v) = self.reference_value() {
            match &self.reference {
                Some((_, label)) if !label.is_empty() => s += &format!("; {}", self.reference_text()),
                _ => s += &format!("; reference line at {}", self.label(v)),
            }
        }
        let end = punctuation_after(&s, ".");
        s + end
    }

    /// Draws the chart at x, y, w wide, as one Figure; an error when its
    /// names, values and bars have no room in the width
    pub fn draw(&self, p: &mut PageRef, fonts: ChartFonts, x: f64, y: f64, w: f64) -> Result<(), String> {
        let (bold, regular, size) = (fonts.bold, fonts.regular, fonts.size);
        let h = self.height(p.fonts, fonts);
        let pad = Self::pad(fonts);
        let highlight = self.highlighted();
        let font_of = |i: usize| if Some(i) == highlight { bold } else { regular };
        let width =
            |p: &PageRef, font: FontId, size: f64, text: &str| p.fonts[font].string_width(size, &runes_of(text));

        // The widest value, the largest, and the room left for the names:
        // two fifths of the width at most, a name wider shortened
        let labels: Vec<String> = self.values.iter().map(|&v| self.label(v)).collect();
        let mut value_width: f64 = 0.0;
        for (i, label) in labels.iter().enumerate() {
            value_width = value_width.max(width(p, font_of(i), size, label));
        }
        let mut largest = self.values.iter().copied().fold(0.0, f64::max);
        if let Some(v) = self.reference_value() {
            largest = largest.max(v);
        }
        let half = f(size / 2.0);
        let name_room = f(0.4 * f(w - f(2.0 * pad))).min(f(f(f(w - f(3.0 * pad)) - value_width) - half)).max(0.0);
        let mut shown = Vec::with_capacity(self.names.len());
        let mut name_width: f64 = 0.0;
        for (i, name) in self.names.iter().enumerate() {
            let font = font_of(i);
            let text = if width(p, font, size, "…") > name_room {
                String::new()
            } else {
                shorten(p, font, size, name, name_room)
            };
            name_width = name_width.max(width(p, font, size, &text));
            shown.push(text);
        }
        let bar_x = f(f(f(x + pad) + name_width) + pad);
        let bar_room = f(f(f(f(x + w) - pad) - f(value_width + half)) - bar_x).max(0.0);
        let no_name = self.names.iter().zip(&shown).any(|(n, s)| !n.is_empty() && s.is_empty());
        if bar_room <= 0.0 || no_name {
            return Err(format!(
                "a bar chart {w:.0} points wide has no room for its bars: make it wider, or its names or numbers shorter"
            ));
        }

        p.add_bdc("Figure", "", "", &self.description());
        p.save_graphics_state();
        p.set_brush_color(PANEL);
        p.fill_rect(x, y, w, h);

        // The title and the subtitle, each shortened to the width
        let mut baseline = f(y + pad);
        let room = f(w - f(2.0 * pad));
        if !self.title.is_empty() {
            baseline = f(baseline + p.fonts[bold].get_ascent(fonts.title_size));
            let text = shorten(p, bold, fonts.title_size, &self.title, room);
            draw(p, bold, fonts.title_size, &text, f(x + pad), baseline, INK);
            baseline = f(baseline + p.fonts[bold].get_descent(fonts.title_size));
        }
        if !self.subtitle.is_empty() {
            let size = Self::subtitle_size(fonts);
            baseline = f(baseline + f(1.4 * size));
            let text = shorten(p, regular, size, &self.subtitle, room);
            draw(p, regular, size, &text, f(x + pad), baseline, MUTED);
        }

        let row_top = f(y + self.top(p.fonts, fonts));
        let bar_height = f(1.6 * size);
        let ascent = p.fonts[regular].get_ascent(size);
        let descent = p.fonts[regular].get_descent(size);
        let length = |v: f64| if largest > 0.0 && v > 0.0 { f(bar_room * f(v / largest)) } else { 0.0 };
        for (i, name) in shown.iter().enumerate() {
            let font = font_of(i);
            let top = f(row_top + f(i as f64 * Self::row_height(fonts)));
            let text_baseline = f(top + f(f(f(bar_height + ascent) - descent) / 2.0));
            let (name_color, value_color, bar) =
                if Some(i) == highlight { (HIGHLIGHT, INK, HIGHLIGHT) } else { (INK, MUTED, BAR) };
            draw(p, font, size, name, f(x + pad), text_baseline, name_color);
            let len = length(self.values[i]);
            if len > 0.0 {
                p.set_brush_color(bar);
                p.fill_rect(bar_x, top, len.max(1.5), bar_height);
            }
            draw(p, font, size, &labels[i], f(f(bar_x + len) + half), text_baseline, value_color);
        }

        // The reference line, dashed, over the bars, from a little above the
        // first to a little below the last, broken where it would cross a
        // bar's value; its label centered under it, within the chart
        if let Some(value) = self.reference_value() {
            let line_x = f(bar_x + f(bar_room * f(value / largest)));
            let last_top = f(row_top + f((self.names.len() - 1) as f64 * Self::row_height(fonts)));
            let line_bottom = f(f(last_top + bar_height) + f(size / 4.0));
            p.set_pen_color(INK);
            p.set_pen_width(0.75);
            p.set_stroke_dash_pattern("[2 2] 0");
            let mut from = f(row_top - f(size / 4.0));
            for (i, label) in labels.iter().enumerate() {
                let label_x = f(f(bar_x + length(self.values[i])) + half);
                let label_w = width(p, font_of(i), size, label);
                if label_w > 0.0 && line_x > f(label_x - half) && line_x < f(f(label_x + label_w) + half) {
                    let top = f(row_top + f(i as f64 * Self::row_height(fonts)));
                    if top > from {
                        p.draw_line(line_x, from, line_x, top);
                    }
                    from = f(top + bar_height);
                }
            }
            if line_bottom > from {
                p.draw_line(line_x, from, line_x, line_bottom);
            }
            p.set_default_stroke_dash_pattern();
            let size = Self::subtitle_size(fonts);
            let text = self.reference_text();
            let text_w = width(p, regular, size, &text);
            let text_x = f(line_x - f(text_w / 2.0)).min(f(f(f(x + w) - pad) - text_w)).max(f(x + pad));
            draw(p, regular, size, &text, text_x, f(line_bottom + f(1.2 * size)), INK);
        }

        p.restore_graphics_state();
        p.set_figure_bounding_box(x, y, w, h);
        p.add_emc();
        Ok(())
    }
}

fn draw(p: &mut PageRef, font: FontId, size: f64, text: &str, x: f64, y: f64, color: i64) {
    p.draw_string_using_fallback_font(font, font, size, &runes_of(text), x, y, color_to_rgb(color));
}

/// The text, shortened with an ellipsis to fit the width, or the text when
/// it fits: the longest start of it that fits with the ellipsis, its
/// trailing spaces left out
fn shorten(p: &PageRef, font: FontId, size: f64, text: &str, width: f64) -> String {
    let fits = |t: &str| p.fonts[font].string_width(size, &runes_of(t)) <= width;
    if fits(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let shortened = |n: usize| format!("{}…", String::from_iter(&chars[..n]).trim_end_matches(' '));
    let (mut best, mut lo, mut hi) = ("…".to_string(), 0usize, chars.len() as i64 - 1);
    while lo as i64 <= hi {
        let mid = (lo + hi as usize) / 2;
        let shorter = shortened(mid);
        if fits(&shorter) {
            best = shorter;
            lo = mid + 1;
        } else {
            hi = mid as i64 - 1;
        }
    }
    best
}

/// The digits before the decimal point grouped in thousands: 23507 is 23,507
fn group_digits(label: &str) -> String {
    let (sign, rest) = label.strip_prefix('-').map_or(("", label), |r| ("-", r));
    let (whole, fraction) = rest.split_once('.').map_or((rest, None), |(w, f)| (w, Some(f)));
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match fraction {
        Some(fr) => format!("{sign}{grouped}.{fr}"),
        None => format!("{sign}{grouped}"),
    }
}

/// The title and the subtitle as two sentences, "Speed. Seconds", the
/// second's first letter a capital when it is a to z; either left out when
/// empty, the first's own full stop kept
fn join(first: &str, second: &str) -> String {
    if second.is_empty() {
        return first.to_string();
    }
    if first.is_empty() {
        return second.to_string();
    }
    let mut chars = second.chars();
    let head = chars.next().map(|c| c.to_ascii_uppercase()).unwrap_or_default();
    let second = format!("{head}{}", chars.as_str());
    format!("{first}{} {second}", punctuation_after(first, "."))
}

/// The mark after a text, or none when it ends a sentence already
fn punctuation_after<'m>(text: &str, mark: &'m str) -> &'m str {
    if text.ends_with(['.', '?', '!']) { "" } else { mark }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(values: &[f64], digits: Option<usize>) -> BarChart {
        BarChart {
            title: "Time to make 1,000 invoices".into(),
            subtitle: "seconds, lower is better".into(),
            names: (0..values.len()).map(|i| format!("Library {}", i + 1)).collect(),
            values: values.to_vec(),
            highlight: Highlight::Lowest,
            reference: None,
            fraction_digits: digits,
            alt: String::new(),
        }
    }

    #[test]
    fn values_are_written_grouped_with_the_digits_they_need() {
        let c = chart(&[], None);
        assert_eq!(c.label(23507.0), "23,507");
        assert_eq!(c.label(1.5), "1.5");
        assert_eq!(c.label(1.256), "1.26");
        assert_eq!(c.label(-1234567.25), "-1,234,567.25");
        assert_eq!(c.label(-0.001), "0");
        assert_eq!(c.label(100.0), "100");
        let one = chart(&[], Some(1));
        assert_eq!(one.label(2.0), "2.0");
        assert_eq!(one.label(1234.56), "1,234.6");
    }

    #[test]
    fn the_lowest_or_highest_bar_is_found() {
        let mut c = chart(&[3.0, 1.0, 2.0, 1.0], None);
        assert_eq!(c.highlighted(), Some(1));
        c.highlight = Highlight::Highest;
        assert_eq!(c.highlighted(), Some(0));
        c.highlight = Highlight::Index(2);
        assert_eq!(c.highlighted(), Some(2));
    }

    #[test]
    fn the_description_has_the_title_and_the_values() {
        let mut c = chart(&[1.2, 3.0], None);
        assert_eq!(
            c.description(),
            "Time to make 1,000 invoices. Seconds, lower is better: Library 1 1.2, Library 2 3."
        );
        c.reference = Some((2.0, "Target".into()));
        assert!(c.description().ends_with("Library 2 3; Target 2."), "{}", c.description());
        c.alt = "Ours is fastest.".into();
        assert_eq!(c.description(), "Ours is fastest.");
    }
}
