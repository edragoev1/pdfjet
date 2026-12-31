//! Paths, as PDFjet for Java's Path draws them, with the engine's own Path:
//! a filled triangle, a dashed line of round caps and joins, a closed curve
//! of Bézier control points, a "v" and a "y" curve, and a path scaled by 2.
//! npm's test.mjs draws the same with @pdfjet/core/draw's Path and Point,
//! and the two PDFs are the same, their date and ID aside.
//!
//!   cargo run --example path_draw out.pdf

use pdfjet::page::{Point, control_point_c, point};
use pdfjet::path::{Path, dash_pattern};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};

fn control(x: f64, y: f64, c: u8) -> Point {
    Point { control: Some(c), ..point(x, y) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfA3aUa1, ..PdfOptions::default() });
    pdf.set_title("Paths");
    pdf.set_language("en-US");
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let paths = [
        Path {
            points: vec![point(0.0, 100.0), point(50.0, 0.0), point(100.0, 100.0)],
            color: 0x006400,
            fill_shape: true,
            x: 50.0,
            y: 50.0,
            ..Path::default()
        },
        Path {
            points: vec![point(0.0, 0.0), point(80.0, 60.0), point(160.0, 0.0), point(240.0, 60.0)],
            color: 0x0000ff,
            width: 4.0,
            pattern: dash_pattern("[8 6] 0").unwrap(),
            line_cap_style: 1,
            line_join_style: 1,
            x: 250.0,
            y: 70.0,
            ..Path::default()
        },
        Path {
            points: vec![
                point(50.0, 20.0),
                control_point_c(50.0, -10.0),
                control_point_c(0.0, -10.0),
                point(0.0, 30.0),
                control_point_c(0.0, 60.0),
                control_point_c(40.0, 70.0),
                point(50.0, 100.0),
                control_point_c(60.0, 70.0),
                control_point_c(100.0, 60.0),
                point(100.0, 30.0),
                control_point_c(100.0, -10.0),
                control_point_c(50.0, -10.0),
                point(50.0, 20.0),
            ],
            color: 0x8b0000,
            width: 2.0,
            closed: true,
            x: 50.0,
            y: 250.0,
            ..Path::default()
        },
        Path {
            points: vec![
                point(0.0, 0.0),
                control(60.0, 80.0, b'v'),
                point(120.0, 0.0),
                control(180.0, 80.0, b'y'),
                point(240.0, 0.0),
            ],
            width: 1.0,
            x: 250.0,
            y: 260.0,
            ..Path::default()
        },
        Path {
            points: vec![point(0.0, 0.0), point(40.0, 0.0), point(40.0, 30.0), point(0.0, 30.0), point(0.0, 0.0)]
                .into_iter()
                .map(|p| point(p.x * 2.0, p.y * 2.0))
                .collect(),
            color: 0x800080,
            width: 1.5,
            line_join_style: 2,
            x: 50.0,
            y: 450.0,
            ..Path::default()
        },
    ];
    for path in &paths {
        assert!(path.problem().is_none());
        path.draw_on(&mut pdf.page(page));
    }
    std::fs::write(&args[1], joined(pdf.complete().unwrap())).unwrap();
}
