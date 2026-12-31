//! A path of straight lines and Bézier curves, as PDFjet for Java's Path:
//! its points, any of them control points ('c' two before the point a
//! curve ends at, 'v' or 'y' one), drawn offset by its location, stroked
//! or filled, as decoration.

use crate::font::f;
use crate::page::{BUTT, CLOSE_AND_STROKE, FILL, MITER_JOIN, PageRef, Point, STROKE, path_error};

pub struct Path {
    pub points: Vec<Point>,
    pub color: i64,
    pub width: f64,
    /// The dash pattern, as the PDF's "d" operator takes it: "[] 0" solid
    pub pattern: String,
    pub fill_shape: bool,
    pub closed: bool,
    pub line_cap_style: i64,
    pub line_join_style: i64,
    pub x: f64,
    pub y: f64,
}

impl Default for Path {
    fn default() -> Self {
        Path {
            points: Vec::new(),
            color: 0,
            width: 0.5,
            pattern: "[] 0".into(),
            fill_shape: false,
            closed: false,
            line_cap_style: BUTT,
            line_join_style: MITER_JOIN,
            x: 0.0,
            y: 0.0,
        }
    }
}

/// A dash pattern as the PDF's "d" operator takes it, "[3 2] 0": the
/// lengths of the dashes and the gaps between them, then the phase; or
/// why it is not one. Written as numbers, nothing else of the text
pub fn dash_pattern(pattern: &str) -> Result<String, String> {
    let bad = || format!("a dash pattern is \"[dash gap ...] phase\", as \"[3 2] 0\", not {pattern:?}");
    let rest = pattern.trim().strip_prefix('[').ok_or_else(bad)?;
    let (array, phase) = rest.split_once(']').ok_or_else(bad)?;
    let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).ok_or_else(bad);
    let lengths = array.split_whitespace().map(number).collect::<Result<Vec<_>, _>>()?;
    let phase = number(phase.trim())?;
    if !lengths.is_empty() && lengths.iter().all(|n| *n == 0.0) {
        return Err(bad());
    }
    let text = |n: f64| crate::fastfloat::format_float32(f(n));
    let array: Vec<String> = lengths.into_iter().map(text).collect();
    Ok(format!("[{}] {}", array.join(" "), text(phase)))
}

impl Path {
    /// Why the points are not a path that can be drawn, or none
    pub fn problem(&self) -> Option<&'static str> {
        // Fewer than two points draw nothing (PageRef::draw_path); path_error
        // reads from the second (13 December 2026: an empty path panicked)
        if self.points.len() < 2 {
            return None;
        }
        let problem = path_error(&self.points);
        (!problem.is_empty()).then_some(problem)
    }

    /// Drawn: the largest x and y of its points, where it ends at the right
    /// and at the bottom. Java's drawOn: an artifact, the page's pen and
    /// brush left as they were
    pub fn draw_on(&self, p: &mut PageRef) -> (f64, f64) {
        let (mut x_max, mut y_max) = (0.0f64, 0.0f64);
        let offset: Vec<Point> = self
            .points
            .iter()
            .map(|point| {
                let copy = Point { x: f(point.x + self.x), y: f(point.y + self.y), control: point.control };
                x_max = x_max.max(copy.x);
                y_max = y_max.max(copy.y);
                copy
            })
            .collect();
        p.add_artifact_bmc();
        p.save_graphics_state();
        if self.fill_shape {
            p.set_brush_color(self.color);
            p.draw_path(&offset, FILL);
        } else {
            p.set_pen_width(self.width);
            p.set_pen_color(self.color);
            p.set_stroke_dash_pattern(&self.pattern);
            p.set_line_cap_style(self.line_cap_style);
            p.set_line_join_style(self.line_join_style);
            p.draw_path(&offset, if self.closed { CLOSE_AND_STROKE } else { STROKE });
        }
        p.restore_graphics_state();
        p.add_emc();
        (x_max, y_max)
    }
}
