//! What the charts with an axis share, the port of PDFjet's chartscale.go:
//! the numbers of their labels, the rounding of an axis to steps, the
//! spacing of the labels of an axis, the place of a value on a plot, the
//! shortening of a long name, and the titles, the plot and the axis titles
//! of the line and scatter charts.
//!
//! In f32, as the four ports compute them, so that a chart's axis and its
//! labels are the ones they draw: Rust does not fuse a multiplication with
//! an addition unless asked (mul_add), so these are the same operations, in
//! the same order, as Go's.

use crate::font::{Font, FontId, runes_of};
use crate::page::{PageRef, color_to_rgb};

pub const PANEL: i64 = 0xF1F3F6;
pub const HIGHLIGHT: i64 = 0x1F3A5F;
pub const INK: i64 = 0x22262B;
pub const MUTED: i64 = 0x5F6873;
/// The light gray of the grid of the line and scatter charts
pub const GRID: i64 = 0xD5D9DE;

/// The fonts of a chart with an axis: the bold one for the title and what
/// is highlighted, at the title's size, and the regular one for the rest,
/// at the size of the numbers (Go's f1 and f2, each at its size)
#[derive(Clone, Copy)]
pub struct PlotFonts {
    pub bold: FontId,
    pub regular: FontId,
    pub title_size: f32,
    pub size: f32,
}

/// The width of the text in the font at the size
pub fn width(font: &Font, size: f32, text: &str) -> f32 {
    font.string_width(size as f64, &runes_of(text)) as f32
}

pub fn ascent(font: &Font, size: f32) -> f32 {
    font.get_ascent(size as f64) as f32
}

pub fn descent(font: &Font, size: f32) -> f32 {
    font.get_descent(size as f64) as f32
}

pub fn body_height(font: &Font, size: f32) -> f32 {
    font.get_body_height(size as f64) as f32
}

/// The text drawn at x, y in the font at the size, in the color
#[allow(clippy::too_many_arguments)]
pub fn draw_text(p: &mut PageRef, font: FontId, size: f32, text: &str, x: f32, y: f32, color: i64) {
    let runes = runes_of(text);
    p.draw_string_using_fallback_font(font, font, size as f64, &runes, x as f64, y as f64, color_to_rgb(color));
}

/// A label with min_digits to max_digits decimal places, the exact value
/// rounded half to even: a "." decimal separator and no grouping, and no
/// minus sign on a value that rounds to zero
pub fn format(value: f32, min_digits: i32, max_digits: i32) -> String {
    format_significant(value, min_digits, max_digits, 3)
}

/// A label as format writes it, a number of 16 digits or more with the
/// significant digits and a power of ten: 3e38, 1.23e20
pub fn format_significant(value: f32, min_digits: i32, max_digits: i32, significant: i32) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-Infinity".into() } else { "Infinity".into() };
    }
    if value.abs() >= 1e15 {
        let digits = (significant.max(1) - 1) as usize;
        let short = format!("{:.*e}", digits, value as f64);
        let (mantissa, exponent) = short.split_once('e').unwrap_or((&short, "0"));
        let mantissa =
            if mantissa.contains('.') { mantissa.trim_end_matches('0').trim_end_matches('.') } else { mantissa };
        return format!("{mantissa}e{}", exponent.parse::<i32>().unwrap_or(0));
    }
    // A minimum above the maximum is lowered to it, as in Java's NumberFormat
    let max_digits = max_digits.max(0);
    let min_digits = min_digits.max(0).min(max_digits);
    let mut label = format!("{:.*}", max_digits as usize, value as f64);
    if let Some(point) = label.find('.') {
        let mut end = label.len();
        while end - point - 1 > min_digits as usize && label.as_bytes()[end - 1] == b'0' {
            end -= 1;
        }
        if end - point - 1 == 0 {
            end = point;
        }
        label.truncate(end);
    }
    if label.trim_matches(['-', '0', '.']).is_empty() {
        label = label.trim_start_matches('-').to_string();
    }
    label
}

/// The decimal places, at most max_digits, that write the axis step
/// exactly: 0 for 10, 1 for 2.5, 2 for 0.25
pub fn fraction_digits_of(step: f32, max_digits: i32) -> i32 {
    for digits in 0..max_digits {
        let scaled = step as f64 * 10f64.powi(digits);
        if scaled.round() != 0.0 && (scaled - scaled.round()).abs() < 1e-4 {
            return digits;
        }
    }
    max_digits.max(0)
}

/// The significant digits of a number of an axis written with a power of
/// ten that show it apart from the next, a step away: three, or more, up to
/// nine
pub fn step_significant(value: f32, step: f32) -> i32 {
    (power_of_ten(value as f64) - power_of_ten(step as f64) + 1).clamp(3, 9)
}

/// The power of ten of the number's first digit, 0 for 0 or a number that
/// is not one, counted by division, so that the ports agree
fn power_of_ten(value: f64) -> i32 {
    let mut value = value.abs();
    if value == 0.0 || !value.is_finite() {
        return 0;
    }
    let mut power = 0;
    while value >= 10.0 {
        value /= 10.0;
        power += 1;
    }
    while value < 1.0 {
        value *= 10.0;
        power -= 1;
    }
    power
}

/// The span of the range of flat data at the value: 1, or a hundred
/// thousandth of the value when that is more
fn flat_data_span(value: f32) -> f32 {
    (value.abs() * 1e-5).max(1.0)
}

/// The range of flat data at the value: from it up by its span, or up to it
/// when that is past the largest f32
fn flat_range(value: f32) -> (f32, f32) {
    let span = flat_data_span(value);
    if is_value(value + span) { (value, value + span) } else { (value - span, value) }
}

/// The range of an axis and its number of grid lines
struct RoundedRange {
    min: f32,
    max: f32,
    lines: i32,
}

/// The axis range rounded to "nice" values for clean grid lines, by the
/// span, so that negative values and zero crossings are rounded too: the
/// largest up and the smallest down to the step, the lines counted again
fn round_max_and_min(max_value: f32, min_value: f32) -> RoundedRange {
    let mut span = max_value - min_value;
    if !is_value(span) {
        return RoundedRange { min: 0.0, max: 1.0, lines: 1 };
    }
    if span <= 0.0 {
        span = flat_data_span(min_value);
    }
    let exponent = ((span as f64).ln() / 10f64.ln()).floor() as i32;
    let normalized = span * 10f64.powf(-exponent as f64) as f32;
    let (nice, lines): (f32, i32) = if normalized > 9.00 {
        (10.0, 10)
    } else if normalized > 8.00 {
        (9.0, 9)
    } else if normalized > 7.00 {
        (8.0, 8)
    } else if normalized > 6.00 {
        (7.0, 7)
    } else if normalized > 5.00 {
        (6.0, 6)
    } else if normalized > 4.00 {
        (5.0, 5)
    } else if normalized > 3.50 {
        (4.0, 8)
    } else if normalized > 3.00 {
        (3.5, 7)
    } else if normalized > 2.50 {
        (3.0, 6)
    } else if normalized > 2.00 {
        (2.5, 5)
    } else if normalized > 1.75 {
        (2.0, 8)
    } else if normalized > 1.50 {
        (1.75, 7)
    } else if normalized > 1.25 {
        (1.5, 6)
    } else if normalized > 1.00 {
        (1.25, 5)
    } else {
        (1.0, 10)
    };
    let step = (nice * 10f64.powf(exponent as f64) as f32) / lines as f32;
    let mut round = RoundedRange {
        max: ((max_value / step) as f64).ceil() as f32 * step,
        min: ((min_value / step) as f64).floor() as f32 * step,
        lines: 0,
    };
    if !is_value(round.max - round.min) {
        return RoundedRange { min: min_value, max: max_value, lines: round_lines(min_value, max_value, lines) };
    }
    // The product of a step can round to inside the values: 591 steps of
    // 0.1 are 59.100002
    round.max = round.max.max(max_value);
    round.min = round.min.min(min_value);
    round.lines = (((round.max - round.min) / step) as f64).round() as i32;
    if round.lines < 1 || round.max <= round.min {
        round.max = round.min + step;
        round.lines = 1;
    }
    round
}

/// How many grid lines apart the labels of the value axis are drawn: 1
/// when a label fits the spacing of the lines, more when it needs more room
pub fn axis_label_step(spacing: f32, needed: f32, lines: i32) -> i32 {
    let mut every = 1;
    while every < lines && spacing * (every as f32) < needed {
        every += 1;
    }
    every
}

/// Where a label under an axis starts: centered on its place, but inside lo
/// to hi
pub fn placed(center: f32, width: f32, lo: f32, hi: f32) -> f32 {
    lo.max((center - width / 2.0).min(hi - width))
}

/// How many places apart the labels under an axis are drawn: every places,
/// or more when a label held inside lo to hi would come nearer to the one
/// before it than the gap
pub fn placed_step(every: usize, centers: &[f32], widths: &[f32], lo: f32, hi: f32, gap: f32) -> usize {
    let mut every = every.max(1);
    while every < centers.len() && !fits(every, centers, widths, lo, hi, gap) {
        every += 1;
    }
    every
}

fn fits(every: usize, centers: &[f32], widths: &[f32], lo: f32, hi: f32, gap: f32) -> bool {
    let mut end = f32::NEG_INFINITY;
    for i in (0..centers.len()).step_by(every) {
        let at = placed(centers[i], widths[i], lo, hi);
        if at < end {
            return false;
        }
        end = at + widths[i] + gap;
    }
    true
}

/// The error of a chart too small for what it has to show
pub fn no_room_message(chart: &str, w: f32, h: f32) -> String {
    format!(
        "{chart} of {w:.0} by {h:.0} points has no room for its plot: make it larger, or its title, names or numbers \
         shorter"
    )
}

/// Whether the value is a number to draw: NaN, a value missing, is not
pub fn is_value(value: f32) -> bool {
    value.is_finite()
}

/// The value held to the axis and to one span of it past each end, so that
/// a value far outside a range that is set is drawn just past the plot,
/// where it is clipped
pub fn held(value: f32, axis: Axis) -> f32 {
    let span = axis.max as f64 - axis.min as f64;
    (axis.min as f64 - span).max((axis.max as f64 + span).min(value as f64)) as f32
}

/// Whether the value is on the axis, its ends included
pub fn on_axis(value: f32, axis: Axis) -> bool {
    value >= axis.min && value <= axis.max
}

/// The words of a chart for its values outside a range that is set, "" for
/// none: "1 value outside the range", "2 values outside the range"
pub fn outside_note(count: usize, noun: &str) -> String {
    match count {
        0 => String::new(),
        1 => format!("1 {noun} outside the range"),
        n => format!("{n} {noun}s outside the range"),
    }
}

/// The description given with the note, if any, as a sentence after it
pub fn with_note(description: &str, note: &str) -> String {
    if note.is_empty() {
        return description.to_string();
    }
    format!("{description}{} {note}.", punctuation_after(description, "."))
}

/// The space around a chart's content, a size of its numbers
pub fn chart_pad(fonts: PlotFonts) -> f32 {
    fonts.size
}

/// The size of a chart's subtitle
pub fn subtitle_size(fonts: PlotFonts) -> f32 {
    0.8 * fonts.size
}

/// The height of the top of a chart: the padding, the title, the subtitle,
/// and under them a size of the numbers when it has either
pub fn title_top(all: &[Font], fonts: PlotFonts, title: &str, subtitle: &str) -> f32 {
    let mut top = chart_pad(fonts);
    let bold = &all[fonts.bold];
    if !title.is_empty() {
        top += ascent(bold, fonts.title_size) + descent(bold, fonts.title_size);
    }
    if !subtitle.is_empty() {
        top += 1.4 * subtitle_size(fonts);
    }
    if !title.is_empty() || !subtitle.is_empty() {
        top += fonts.size;
    }
    top
}

/// The title and the subtitle of the chart at x, y, w wide, each shortened
/// to its width
pub fn draw_titles(p: &mut PageRef, fonts: PlotFonts, title: &str, subtitle: &str, x: f32, y: f32, w: f32) {
    let pad = chart_pad(fonts);
    let mut baseline = y + pad;
    if !title.is_empty() {
        let size = fonts.title_size;
        baseline += ascent(&p.fonts[fonts.bold], size);
        let text = shorten(&p.fonts[fonts.bold], size, title, w - 2.0 * pad);
        draw_text(p, fonts.bold, size, &text, x + pad, baseline, INK);
        baseline += descent(&p.fonts[fonts.bold], size);
    }
    if !subtitle.is_empty() {
        let size = subtitle_size(fonts);
        baseline += 1.4 * size;
        let text = shorten(&p.fonts[fonts.regular], size, subtitle, w - 2.0 * pad);
        draw_text(p, fonts.regular, size, &text, x + pad, baseline, MUTED);
    }
}

/// Begins the figure of a line or a scatter chart at x, y, w by h, in a
/// graphics state of its own, its panel filled
pub fn begin_plot_figure(p: &mut PageRef, description: &str, x: f32, y: f32, w: f32, h: f32) {
    p.add_bdc("Figure", "", "", description);
    p.save_graphics_state();
    p.set_default_stroke_dash_pattern();
    p.set_text_rotation(0.0);
    p.set_brush_color(PANEL);
    p.fill_rect(x as f64, y as f64, w as f64, h as f64);
}

/// The left of the plot of a chart at x: right of the widest number of the
/// y axis, and of its title when it has one
pub fn plot_left(fonts: PlotFonts, x: f32, widest: f32, y_axis_title: &str) -> f32 {
    let size = fonts.size;
    let mut left = x + chart_pad(fonts) + widest + size / 2.0;
    if !y_axis_title.is_empty() {
        left += 1.8 * size;
    }
    left
}

/// The top and the bottom of the plot of a chart at y, h high, whose
/// titles take title_top, and the note on the values outside it, "" when
/// the chart has not the room for it
pub fn plot_top_and_bottom(
    all: &[Font],
    fonts: PlotFonts,
    y: f32,
    h: f32,
    title_top: f32,
    x_axis_title: &str,
    note: String,
) -> (f32, f32, String) {
    let size = fonts.size;
    let top = y + title_top + ascent(&all[fonts.regular], size) / 2.0;
    let mut bottom = y + h - chart_pad(fonts) - 1.4 * size;
    if !x_axis_title.is_empty() {
        bottom -= 1.4 * size;
    }
    let mut note = note;
    if !note.is_empty() {
        let above = bottom - 1.4 * subtitle_size(fonts);
        if above > top {
            bottom = above;
        } else {
            note = String::new();
        }
    }
    (top, bottom, note)
}

/// The axis titles of the plot from left to right and top to bottom of a
/// chart at x, y, w by h, and the note on the values outside it
#[allow(clippy::too_many_arguments)]
pub fn draw_axis_titles(
    p: &mut PageRef,
    fonts: PlotFonts,
    x_axis_title: &str,
    y_axis_title: &str,
    note: &str,
    (left, right, top, bottom): (f32, f32, f32, f32),
    (x, y, w, h): (f32, f32, f32, f32),
) {
    let size = fonts.size;
    let pad = chart_pad(fonts);
    let regular = fonts.regular;
    if !x_axis_title.is_empty() {
        let title = shorten(&p.fonts[regular], size, x_axis_title, right - left);
        let tw = width(&p.fonts[regular], size, &title);
        draw_text(p, regular, size, &title, left + (right - left - tw) / 2.0, bottom + 2.8 * size, INK);
    }
    if !y_axis_title.is_empty() {
        let title = shorten(&p.fonts[regular], size, y_axis_title, bottom - top);
        let tw = width(&p.fonts[regular], size, &title);
        let tx = x + pad + ascent(&p.fonts[regular], size);
        p.set_text_rotation(-90.0);
        draw_text(p, regular, size, &title, tx, bottom - (bottom - top - tw) / 2.0, INK);
        p.set_text_rotation(0.0);
    }
    if !note.is_empty() {
        let small = subtitle_size(fonts);
        let (lo, hi) = (x + pad, x + w - pad);
        let note = shorten(&p.fonts[regular], small, note, hi - lo);
        let nw = width(&p.fonts[regular], small, &note);
        draw_text(p, regular, small, &note, lo.max(right - nw), y + h - pad, MUTED);
    }
}

/// The digits before the decimal point grouped in thousands with commas:
/// 23507 is 23,507; a power of ten and Infinity as they are
pub fn group_digits(label: &str) -> String {
    if label.bytes().any(|c| !c.is_ascii_digit() && c != b'-' && c != b'.') {
        return label.to_string();
    }
    let start = usize::from(label.starts_with('-'));
    let end = label.find('.').unwrap_or(label.len());
    let mut label = label.to_string();
    let mut i = end as i64 - 3;
    while i > start as i64 {
        label.insert(i as usize, ',');
        i -= 3;
    }
    label
}

/// The axis of a range of values: its first and last value, and its steps
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub min: f32,
    pub max: f32,
    pub lines: i32,
}

/// The axis of the values: the range set, or the range of the values
/// rounded to steps
pub fn axis_of(values: &[f32], range: Option<(f32, f32)>) -> Axis {
    if let Some((lo, hi)) = range {
        return Axis { min: lo, max: hi, lines: round_lines(lo, hi, round_max_and_min(hi, lo).lines.max(1)) };
    }
    let (mut lo, mut hi) = (values[0], values[0]);
    for &v in &values[1..] {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if hi == lo {
        (lo, hi) = flat_range(lo);
    }
    let round = round_max_and_min(hi, lo);
    Axis { min: round.min, max: round.max, lines: round.lines }
}

/// The grid lines of a range that is set, from 2 to 10, the nearest to the
/// lines given, fewer first, whose step is a round number, 1, 2, 2.5 or 5
/// times a power of ten; or the lines given when none is
fn round_lines(lo: f32, hi: f32, lines: i32) -> i32 {
    let span = hi as f64 - lo as f64;
    for d in 0..=8 {
        if is_round(span, lines - d) {
            return lines - d;
        }
        if is_round(span, lines + d) {
            return lines + d;
        }
    }
    lines
}

fn is_round(span: f64, lines: i32) -> bool {
    if !(2..=10).contains(&lines) {
        return false;
    }
    let step = span / lines as f64;
    if step.is_nan() || step <= 0.0 || step.is_infinite() {
        return false;
    }
    let m = step / 10f64.powf(step.log10().floor());
    (m - 1.0).abs() < 1e-5
        || (m - 2.0).abs() < 2e-5
        || (m - 2.5).abs() < 2.5e-5
        || (m - 5.0).abs() < 5e-5
        || (m - 10.0).abs() < 1e-4
}

/// The text, shortened with an ellipsis to fit the width, or the text when
/// it fits: the longest start of it that fits with the ellipsis, its
/// trailing spaces left out
pub fn shorten(font: &Font, size: f32, text: &str, room: f32) -> String {
    if width(font, size, text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let shortened = |n: usize| format!("{}…", String::from_iter(&chars[..n]).trim_end_matches(' '));
    let (mut best, mut lo, mut hi) = ("…".to_string(), 0i64, chars.len() as i64 - 1);
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let shorter = shortened(mid as usize);
        if width(font, size, &shorter) <= room {
            best = shorter;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    best
}

/// The distance along a length of a value whose distance from the start of
/// the axis is d, on an axis of the span, in f64 when the f32 product is
/// past the largest f32
pub fn scaled(d: f32, length: f32, span: f32) -> f32 {
    let product = d * length;
    if is_value(product) { product / span } else { (d as f64 * length as f64 / span as f64) as f32 }
}

/// The digits after the decimal point the numbers of an axis of the step
/// need, 2 at least
pub fn digits_of(step: f32) -> i32 {
    step_digits(step).max(2)
}

fn step_digits(step: f32) -> i32 {
    if !is_value(step) || step <= 0.0 {
        return 0;
    }
    let significant = 5 - (step as f64).log10().floor() as i32;
    fraction_digits_of(step, significant.max(6))
}

/// The title and the subtitle as two sentences, "Speed. Seconds", the
/// second's first letter a capital when it is a to z; either left out when
/// empty, the first's own full stop kept
pub fn join(first: &str, second: &str) -> String {
    if second.is_empty() {
        return first.to_string();
    }
    if first.is_empty() {
        return second.to_string();
    }
    let mut chars = second.chars();
    let head = chars.next().map(|c| c.to_ascii_uppercase()).unwrap_or_default();
    format!("{first}{} {head}{}", punctuation_after(first, "."), chars.as_str())
}

/// The mark after a text, or none when it ends a sentence already
pub fn punctuation_after<'m>(text: &str, mark: &'m str) -> &'m str {
    if text.ends_with(['.', '?', '!']) { "" } else { mark }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_written_as_the_four_ports_write_them() {
        assert_eq!(format(2.5, 0, 2), "2.5");
        assert_eq!(format(3.0, 0, 2), "3");
        assert_eq!(format(-0.001, 0, 2), "0");
        assert_eq!(format(1.0, 2, 2), "1.00");
        assert_eq!(format(3e38, 0, 2), "3e38");
        assert_eq!(format_significant(4.845e15, 0, 0, 4), "4.845e15");
        assert_eq!(group_digits("1234567.5"), "1,234,567.5");
        assert_eq!(group_digits("-1234"), "-1,234");
        assert_eq!(group_digits("123"), "123");
        assert_eq!(group_digits("3e38"), "3e38");
    }

    #[test]
    fn axes_round_to_steps() {
        assert_eq!(axis_of(&[3.0, 17.0], None), Axis { min: 2.5, max: 17.5, lines: 6 });
        assert_eq!(axis_of(&[0.0, 100.0], None), Axis { min: 0.0, max: 100.0, lines: 10 });
        assert_eq!(axis_of(&[5.0, 5.0], None), Axis { min: 5.0, max: 6.0, lines: 10 });
        assert_eq!(axis_of(&[], Some((3.0, 17.0))).lines, 7);
        assert_eq!(fraction_digits_of(2.5, 2), 1);
        assert_eq!(fraction_digits_of(10.0, 2), 0);
        assert_eq!(digits_of(0.001), 3);
        assert_eq!(digits_of(10.0), 2);
    }

    #[test]
    fn labels_are_placed_inside_the_chart() {
        assert_eq!(placed(10.0, 40.0, 5.0, 100.0), 5.0);
        assert_eq!(placed(98.0, 40.0, 5.0, 100.0), 60.0);
        assert_eq!(placed(50.0, 20.0, 5.0, 100.0), 40.0);
        let centers = [10.0, 20.0, 30.0, 40.0];
        assert_eq!(placed_step(1, &centers, &[15.0; 4], 0.0, 100.0, 2.0), 2);
        assert_eq!(axis_label_step(10.0, 25.0, 10), 3);
    }

    #[test]
    fn notes_and_titles_read_as_sentences() {
        assert_eq!(outside_note(0, "value"), "");
        assert_eq!(outside_note(1, "value"), "1 value outside the range");
        assert_eq!(outside_note(2, "point"), "2 points outside the range");
        assert_eq!(with_note("Sales", "2 values outside the range"), "Sales. 2 values outside the range.");
        assert_eq!(join("Sales", "by region"), "Sales. By region");
        assert_eq!(join("Sales?", "by region"), "Sales? By region");
    }
}
