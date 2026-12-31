//! A rectangle of pdfjet's Rect, square or with round corners.

use crate::font::f;
use crate::page::{FILL, FILL_AND_STROKE, PageRef, Point, Rgb, STROKE, control_point_c, point};

#[allow(clippy::too_many_arguments)]
pub fn draw_rect_on(
    page: &mut PageRef,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
    fill: Option<Rgb>,
    border: Option<Rgb>,
    border_width: f64,
) {
    let (x, y, w, h) = (f(x), f(y), f(w), f(h));
    let k = f(0.55228);
    let r = f(radius).min(f(w.abs() / 2.0)).min(f(h.abs() / 2.0)).max(0.0);
    page.add_artifact_bmc();
    page.save_graphics_state();
    if r == 0.0 {
        if let Some(fill) = fill {
            page.set_brush_color_rgb(fill);
            page.move_to(x, y);
            page.line_to(f(x + w), y);
            page.line_to(f(x + w), f(y + h));
            page.line_to(x, f(y + h));
            page.line_to(x, y);
            page.fill_path();
        }
        if let Some(border) = border {
            page.set_pen_color_rgb(border);
            page.set_pen_width(border_width);
            page.set_stroke_dash_pattern("[] 0");
            page.move_to(x, y);
            page.line_to(f(x + w), y);
            page.line_to(f(x + w), f(y + h));
            page.line_to(x, f(y + h));
            page.close_path();
        }
    } else {
        if border.is_some() {
            page.set_stroke_dash_pattern("[] 0");
        }
        if let Some(fill) = fill {
            page.set_brush_color_rgb(fill);
        }
        if let Some(border) = border {
            page.set_pen_width(border_width);
            page.set_pen_color_rgb(border);
        }
        let (mut rx, mut ry, mut rw, mut rh) = (x, y, w, h);
        if rw < 0.0 {
            rx = f(rx + rw);
            rw = -rw;
        }
        if rh < 0.0 {
            ry = f(ry + rh);
            rh = -rh;
        }
        let rk = f(r * k);
        let xw = f(rx + rw);
        let yh = f(ry + rh);
        let points: Vec<Point> = vec![
            point(f(rx + r), ry),
            point(f(xw - r), ry),
            control_point_c(f(f(xw - r) + rk), ry),
            control_point_c(xw, f(f(ry + r) - rk)),
            point(xw, f(ry + r)),
            point(xw, f(yh - r)),
            control_point_c(xw, f(f(yh - r) + rk)),
            control_point_c(f(f(xw - r) + rk), yh),
            point(f(xw - r), yh),
            point(f(rx + r), yh),
            control_point_c(f(f(rx + r) - rk), yh),
            control_point_c(rx, f(f(yh - r) + rk)),
            point(rx, f(yh - r)),
            point(rx, f(ry + r)),
            control_point_c(rx, f(f(ry + r) - rk)),
            control_point_c(f(f(rx + r) - rk), ry),
            point(f(rx + r), ry),
        ];
        match (fill.is_some(), border.is_some()) {
            (true, false) => page.draw_path(&points, FILL),
            (false, true) => page.draw_path(&points, STROKE),
            (true, true) => page.draw_path(&points, FILL_AND_STROKE),
            _ => {}
        }
    }
    page.restore_graphics_state();
    page.add_emc();
}
