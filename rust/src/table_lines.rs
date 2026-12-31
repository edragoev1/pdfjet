//! The borders of the cells a table draws on a page, written as continuous
//! lines when the table is done with the page, in float32, as the engine
//! has always computed them.
//!
//! It lives in its page (Page::table_lines); a caller takes it out while it
//! draws with the page and puts it back.

use crate::font::f;
use crate::page::{BUTT, PageRef, Rgb, color_to_rgb};

const TOP: i64 = 0x00010000;
const BOTTOM: i64 = 0x00020000;
const LEFT: i64 = 0x00040000;
const RIGHT: i64 = 0x00080000;

#[derive(Clone)]
struct Segment {
    vertical: bool,
    at: f64,
    from: f64,
    to: f64,
    color: Rgb,
    width: f64,
    cap: f64,
}

impl Segment {
    fn same_pen(&self, o: &Segment) -> bool {
        self.color == o.color && self.width == o.width
    }
    fn x0(&self) -> f64 {
        if self.vertical { f(self.at - f(self.width / 2.0)) } else { f(self.from - self.cap) }
    }
    fn y0(&self) -> f64 {
        if self.vertical { f(self.from - self.cap) } else { f(self.at - f(self.width / 2.0)) }
    }
    fn x1(&self) -> f64 {
        if self.vertical { f(self.at + f(self.width / 2.0)) } else { f(self.to + self.cap) }
    }
    fn y1(&self) -> f64 {
        if self.vertical { f(self.to + self.cap) } else { f(self.at + f(self.width / 2.0)) }
    }
    fn overlaps(&self, o: &Segment) -> bool {
        self.x0() < o.x1() && o.x0() < self.x1() && self.y0() < o.y1() && o.y0() < self.y1()
    }
}

pub struct TableLines {
    pending: Vec<Segment>,
    /// The box around the pending segments, x0, y0, x1 and y1: a fill
    /// apart from it is apart from each of them
    bounds: [f64; 4],
    has_cell_pen: bool,
    cell_pen_color: Rgb,
    cell_pen_width: f64,
    pen_changes_at_cell: i64,
}

impl Default for TableLines {
    fn default() -> TableLines {
        TableLines {
            pending: Vec::new(),
            bounds: NO_BOUNDS,
            has_cell_pen: false,
            cell_pen_color: [0.0; 3],
            cell_pen_width: 0.0,
            pen_changes_at_cell: 0,
        }
    }
}

const NO_BOUNDS: [f64; 4] = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];

impl TableLines {
    #[allow(clippy::too_many_arguments)]
    pub fn add_borders(
        &mut self,
        page: &PageRef,
        properties: i64,
        color: i64,
        width: f64,
        x: f64,
        y: f64,
        cell_w: f64,
        cell_h: f64,
    ) {
        self.cell_pen_color = color_to_rgb(color);
        self.cell_pen_width = width;
        self.has_cell_pen = true;
        self.pen_changes_at_cell = page.page.pen_changes;
        let cap_style = page.page.line_cap_style;
        let hw = f(width / 2.0);
        if properties & TOP != 0 {
            self.add(cap_style, false, y, f(x - hw), f(x + cell_w));
        }
        if properties & BOTTOM != 0 {
            self.add(cap_style, false, f(y + cell_h), f(x - hw), f(x + cell_w));
        }
        if properties & LEFT != 0 {
            self.add(cap_style, true, x, f(y - hw), f(f(y + cell_h) + hw));
        }
        if properties & RIGHT != 0 {
            self.add(cap_style, true, f(x + cell_w), f(y - hw), f(f(y + cell_h) + hw));
        }
    }

    fn add(&mut self, cap_style: i64, vertical: bool, at: f64, from: f64, to: f64) {
        let width = self.cell_pen_width;
        let cap = if cap_style != BUTT { f(width / 2.0) } else { 0.0 };
        let line = Segment { vertical, at, from, to, color: self.cell_pen_color, width, cap };
        let b = &mut self.bounds;
        b[0] = b[0].min(line.x0());
        b[1] = b[1].min(line.y0());
        b[2] = b[2].max(line.x1());
        b[3] = b[3].max(line.y1());
        self.pending.push(line);
    }

    /// The pending lines drawn when the fill would cover one of them: a fill
    /// apart from all of them told by their box, the latest looked at first,
    /// as the lines of the cells beside the fill are (each cell's fill
    /// looked at every line of the page's table so far)
    pub fn before_fill(&mut self, page: &mut PageRef, left: f64, top: f64, right: f64, bottom: f64) {
        let b = &self.bounds;
        if b[0] > right || b[1] > bottom || b[2] < left || b[3] < top {
            return;
        }
        for line in self.pending.iter().rev() {
            let x0 = line.x0().max(left);
            let y0 = line.y0().max(top);
            let x1 = line.x1().min(right);
            let y1 = line.y1().min(bottom);
            if x0 > x1 || y0 > y1 {
                continue;
            }
            if (x0 == x1 && f(y1 - y0) <= line.width) || (y0 == y1 && f(x1 - x0) <= line.width) {
                continue;
            }
            self.flush(page);
            return;
        }
    }

    pub fn flush(&mut self, page: &mut PageRef) {
        if self.pending.is_empty() {
            return;
        }
        let (color, width) = if self.has_cell_pen && page.page.pen_changes == self.pen_changes_at_cell {
            (self.cell_pen_color, self.cell_pen_width)
        } else {
            (page.pen_color(), page.pen_width())
        };
        self.has_cell_pen = false;
        self.bounds = NO_BOUNDS;
        let mut groups: Vec<Vec<Segment>> = Vec::new();
        for line in std::mem::take(&mut self.pending) {
            let mut target = None;
            for i in (0..groups.len()).rev() {
                if groups[i][0].same_pen(&line) {
                    target = Some(i);
                    break;
                }
                if groups[i].iter().any(|o| o.overlaps(&line)) {
                    break;
                }
            }
            match target {
                Some(t) => groups[t].push(line),
                None => groups.push(vec![line]),
            }
        }
        page.add_artifact_bmc();
        for mut sorted in groups {
            page.set_pen_color_rgb(sorted[0].color);
            page.set_pen_width(sorted[0].width);
            sorted.sort_by(compare_segments);
            let mut layers: Vec<Vec<Segment>> = Vec::new();
            for next in sorted {
                let mut layer = None;
                for (k, cand) in layers.iter().enumerate() {
                    let last = cand.last().unwrap();
                    if last.vertical != next.vertical
                        || last.at != next.at
                        || f(last.to - next.from) <= f(1.5 * next.width)
                    {
                        layer = Some(k);
                        break;
                    }
                }
                let k = match layer {
                    Some(k) => k,
                    None => {
                        layers.push(Vec::new());
                        layers.len() - 1
                    }
                };
                let merged = match layers[k].last_mut() {
                    Some(last)
                        if layer.is_some()
                            && last.vertical == next.vertical
                            && last.at == next.at
                            && next.from <= last.to =>
                    {
                        if next.to > last.to {
                            last.to = next.to;
                        }
                        true
                    }
                    _ => false,
                };
                if !merged {
                    layers[k].push(next);
                }
            }
            for layer in &layers {
                for line in layer {
                    if line.vertical {
                        page.move_to(line.at, line.from);
                        page.line_to(line.at, line.to);
                    } else {
                        page.move_to(line.from, line.at);
                        page.line_to(line.to, line.at);
                    }
                }
                page.stroke_path();
            }
        }
        page.set_pen_color_rgb(color);
        page.set_pen_width(width);
        page.add_emc();
    }
}

fn compare_segments(a: &Segment, b: &Segment) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    if a.vertical != b.vertical {
        return if a.vertical { Greater } else { Less };
    }
    let c = |x: f64, y: f64| {
        if x < y {
            Less
        } else if x > y {
            Greater
        } else {
            Equal
        }
    };
    c(a.at, b.at).then(c(a.from, b.from)).then(c(a.to, b.to))
}
