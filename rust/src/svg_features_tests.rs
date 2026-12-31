//! The parts of SVG 1.1 and SVG 2 beyond the shapes, the gradients, the filters
//! and the texts of the other tests, each as a browser draws it, as Go's
//! svgfeatures_test.go checks them, but for those of PDF/A-1.

use crate::pdf::{Compliance, Pdf, PdfOptions, joined};
use crate::svg::{draw_svg_in_fonts, draw_svg_on};
use crate::svg_filter_tests::{PICTURE, draw, letters_of};
use crate::svg_gradient::bounds;
use crate::svg_image::{SvgImage, SvgPath};
use crate::svg_marker::vertices;
use crate::svg_path_data::{path_operations, svg_points};
use crate::svg_recolor_tests::base64;
use std::time::Instant;

pub(crate) fn new_svg(svg: &str) -> SvgImage {
    SvgImage::new_with_text(svg).unwrap_or_else(|error| panic!("{svg:.300}: {error}"))
}

/// The content of the image and the PDF
pub(crate) fn draws(svg: &str) -> (String, String) {
    let (content, pdf) = draw(&new_svg(svg), 1);
    (content, pdf.unwrap())
}

pub(crate) fn sized(svg: &str) -> String {
    format!(r#"<svg width="100" height="100">{svg}</svg>"#)
}

#[track_caller]
fn draws_all(svg: &str, parts: &[&str]) {
    let content = draws(&sized(svg)).0;
    for part in parts {
        assert!(content.contains(part), "{svg}: no {part:?} in {content}");
    }
}

#[track_caller]
fn draws_none(svg: &str, parts: &[&str]) {
    let content = draws(&sized(svg)).0;
    for part in parts {
        assert!(!content.contains(part), "{svg}: {part:?} in {content}");
    }
}

/// The path of the image
fn path_of(image: &SvgImage, index: usize) -> &SvgPath {
    &image.paths[index]
}

/// The forms of the PDF
fn forms_of(pdf: &str) -> Vec<&str> {
    pdf.split("/Subtype /Form").skip(1).map(|form| form.split("endobj").next().unwrap()).collect()
}

const RED: &str = "1 0 0 rg\n";
const LIME: &str = "0 1 0 rg\n";
const BLUE: &str = "0 0 1 rg\n";
const STOPS: &str = r#"<stop stop-color="red"/><stop offset="1" stop-color="blue"/>"#;

#[test]
fn display_and_unknown_elements() {
    let rect = r#"<rect width="9" height="9" fill="red" display="inline"/>"#;
    draws_none(&format!(r#"<g display="none">{rect}</g>"#), &[RED]);
    draws_none(&format!("<nothing>{rect}</nothing>"), &[RED]);
    draws_none(&format!(r#"<g xmlns:x="http://example.org/x"><x:g>{rect}</x:g></g>"#), &[RED]);
    draws_all(&format!("<a>{rect}</a>"), &[RED]);
}

#[test]
fn geometry_in_css() {
    draws_all(
        r#"<rect width="9" height="9" style="width:20px;x:5px" fill="red"/>"#,
        &["5 792 m\n25 792 l\n25 783 l\n"],
    );
    draws_all(r#"<style>path{d:path("M1 2L3 4")}</style><path d="M9 9L8 8" stroke="red"/>"#, &["1 790 m\n3 788 l\n"]);
}

#[test]
fn colors_that_are_errors() {
    draws_all(r#"<g fill="lime"><rect width="9" height="9" fill="rgb(0, 50%, 0)"/></g>"#, &[LIME]);
    draws_all(r#"<g fill="lime"><rect width="9" height="9" fill="nothing"/></g>"#, &[LIME]);
    draws_all(r##"<g fill="lime"><rect width="9" height="9" fill="#zzzzzz"/></g>"##, &[LIME]);
}

#[test]
fn a_style_of_another_type_is_none() {
    let rect = r#"<rect width="9" height="9"/>"#;
    draws_none(&format!(r#"<style type="text/other">rect{{fill:red}}</style>{rect}"#), &[RED]);
    draws_all(&format!(r#"<style type="text/css">rect{{fill:red}}</style>{rect}"#), &[RED]);
}

#[test]
fn background_of_the_file() {
    let image = new_svg(r#"<svg width="100" height="50" viewBox="10 10 10 10" style="background-color:red"/>"#);
    assert!(image.paths.len() == 1 && path_of(&image, 0).fill == 0xff0000);
    assert_eq!(bounds(&path_of(&image, 0).operations), Some((0.0, 0.0, 100.0, 50.0)));
    let image = new_svg(r#"<svg width="100" height="50" background-color="red"/>"#);
    assert!(image.paths.is_empty(), "an attribute");
}

#[test]
fn transform_of_the_file() {
    // Around the middle of the image, after the viewBox is fitted to it
    let image = new_svg(concat!(
        r#"<svg width="100" height="100" viewBox="0 0 10 10" transform="rotate(180)">"#,
        r#"<rect width="2" height="1"/></svg>"#
    ));
    let (x0, y0, x1, y1) = bounds(&path_of(&image, 0).operations).unwrap();
    for (got, want) in [(x0, 80.0), (y0, 90.0), (x1, 100.0), (y1, 100.0)] {
        assert!((got - want).abs() <= 1e-3, "{got}, not {want}");
    }
}

#[test]
fn paint_order_of_markers() {
    for (order, want) in [
        ("markers", "gfs"),
        ("stroke markers", "sgf"),
        ("fill", "fsg"),
        ("markers stroke", "gsf"),
        ("stroke stroke", "fsg"),
        ("stroke other", "fsg"),
        ("normal", "fsg"),
    ] {
        let content = draws(&sized(&format!(
            r##"<marker id="m" markerUnits="userSpaceOnUse"><rect width="2" height="2" fill="lime"/></marker><path d="M10 10H50V50" fill="red" stroke="blue" marker-start="url(#m)" paint-order="{order}"/>"##
        )))
        .0;
        let at = |part: char| {
            content.find(if part == 'g' {
                LIME
            } else if part == 'f' {
                RED
            } else {
                "0 0 1 RG\n"
            })
        };
        let places: Vec<usize> = want.chars().map(|part| at(part).unwrap()).collect();
        assert!(places.is_sorted(), "{order}: {content}");
    }
}

#[test]
fn markers_inherit_and_have_the_colors_of_their_path() {
    let path = r#"<path d="M10 10H50" stroke="blue" marker-end="url(#m)"/>"#;
    draws_all(&format!(r#"<g fill="red"><marker id="m"><rect width="2" height="2"/></marker></g>{path}"#), &[RED]);
    draws_all(&format!(r#"<marker id="m"><rect width="2" height="2" fill="context-stroke"/></marker>{path}"#), &[BLUE]);
    draws_all(
        r##"<defs><rect id="r" width="2" height="2" fill="context-fill"/></defs><use href="#r" fill="lime"/>"##,
        &[LIME],
    );
    // The shorthand is a property, and no attribute
    let marker = r#"<marker id="m"><rect width="2" height="2" fill="red"/></marker>"#;
    draws_none(&format!(r#"{marker}<path d="M10 10H50" stroke="blue" marker="url(#m)"/>"#), &[RED]);
}

#[test]
fn a_context_gradient_is_that_of_the_whole_use() {
    let image = new_svg(&sized(&format!(
        r##"<linearGradient id="g">{STOPS}</linearGradient><defs><g id="r"><rect width="10" height="10" fill="context-fill"/><rect x="90" width="10" height="10" fill="context-fill"/></g></defs><use href="#r" fill="url(#g)"/>"##
    )));
    assert_eq!(image.paths.len(), 2);
    for index in 0..2 {
        assert_eq!(path_of(&image, index).gradient.as_ref().unwrap().matrix[0], 100.0);
    }
}

#[test]
fn dashes_of_a_path_length() {
    let path =
        |length: &str| format!(r#"<path d="M0 10H100" stroke="red" stroke-dasharray="1" pathLength="{length}"/>"#);
    draws_all(&path("10"), &["[10 10] 0 d\n"]);
    draws_none(&path("0"), &["[1 1] 0 d\n"]);
}

#[test]
fn strokes_of_an_uneven_pen() {
    let path =
        |more: &str| format!(r#"<path d="M0 10H10" transform="scale(4 1)" stroke="red" stroke-width="2" {more}/>"#);
    draws_all(&path(""), &["4 w\n", "2 0 0 0.5 "]);
    draws_all(&path(r#"vector-effect="non-scaling-stroke""#), &["2 w\n"]);
    // The image is as much wider than it is high
    let content = draws(concat!(
        r#"<svg width="200" height="100" viewBox="0 0 10 10" preserveAspectRatio="none">"#,
        r#"<path d="M0 0 L10 10" stroke="red" fill="none"/></svg>"#
    ))
    .0;
    let want = "14.14 w\nq\n1.41421 0 0 0.70711 0 231.97 cm\n0 792 m\n141.42 650.58 l\nS\nQ\n";
    assert!(content.contains(want), "{content}");
}

#[test]
fn square_caps_of_a_dot() {
    let dot = |cap: &str| format!(r#"<path d="M10 10L10 10" stroke="red" stroke-linecap="{cap}"/>"#);
    draws_all(&dot("square"), &["10 782 m\n10.02 782 l\n"]);
    draws_all(&dot("round"), &["10 782 m\n10 782 l\n"]);
}

#[test]
fn the_flags_of_an_arc() {
    let path = r#"<path d="M10 10H20A5 5 0 2 0 30 30H90" stroke="red"/>"#;
    draws_all(path, &["10 782 m\n20 782 l\n"]);
    draws_none(path, &[" c\n", "90 762 l\n"]);
}

#[test]
fn gradient_attributes() {
    let matrix = |svg: &str| {
        let image = new_svg(&sized(&format!(r#"{svg}<rect width="10" height="10" fill="url(#g)"/>"#)));
        path_of(&image, 0).gradient.as_ref().expect("a gradient").matrix
    };
    // An error leaves the transform to the gradient it names
    let got = matrix(&format!(
        r##"<linearGradient id="a" gradientTransform="scale(2)">{STOPS}</linearGradient><linearGradient id="g" href="#a" gradientTransform="none"/>"##
    ));
    assert_eq!(got[0], 20.0);
    let got = matrix(&format!(
        r#"<linearGradient id="g" gradientTransform="scale(2)" transform-origin="1 1">{STOPS}</linearGradient>"#
    ));
    assert_eq!((got[0], got[4]), (20.0, -10.0));
    // The colors of linear RGB are in more pieces
    let rect = r#"<rect width="5" height="5" fill="url(#g)"/>"#;
    let pdf = draws(&format!(
        r#"<svg width="10" height="10"><g color-interpolation="linearRGB"><linearGradient id="g">{STOPS}</linearGradient></g>{rect}</svg>"#
    ))
    .1;
    assert_eq!(pdf.matches("/FunctionType 2").count(), 16);
    // A hard edge at an end is drawn
    let pdf = draws(&format!(
        r#"<svg width="10" height="10"><linearGradient id="g"><stop stop-color="lime"/>{STOPS}</linearGradient>{rect}</svg>"#
    ))
    .1;
    assert!(pdf.contains("/Domain [ -1 1 ]") && pdf.contains("/C0 [ 0 1 0 ] /C1 [ 0 1 0 ]"), "no first color");
    // Nothing is drawn with the box of a line, and the last color with a radius of 0
    draws_none(
        &format!(r#"<linearGradient id="g">{STOPS}</linearGradient><path d="M0 9H9" stroke="url(#g)"/>"#),
        &["RG\n", "Do\n"],
    );
    draws_all(&format!(r#"<radialGradient id="g" r="0">{STOPS}</radialGradient>{rect}"#), &[BLUE]);
}

#[test]
fn masks() {
    let rect = |style: &str| format!(r#"<rect width="9" height="9" fill="red" mask="url(#m)" style="{style}"/>"#);
    for (attribute, style, alpha) in [
        ("", "", false),
        ("", "mask-mode:alpha", true),
        ("", "mask-mode:other", false),
        (r#"mask-type="alpha""#, "", true),
        (r#"mask-type="alpha""#, "mask-mode:luminance", false),
    ] {
        let mask = format!(r#"<mask id="m" {attribute}><rect width="9" height="9"/></mask>"#);
        let image = new_svg(&sized(&format!("{mask}{}", rect(style))));
        let path = path_of(&image, 0);
        assert!(
            path.group.as_ref().is_some_and(|group| group.mask.is_some() && group.mask_alpha == alpha),
            "{attribute} {style}"
        );
    }
    let pdf = draws(&sized(&format!(
        r##"<mask id="m" color-interpolation="linearRGB"><rect width="9" height="9" fill="#808080"/></mask>{}"##,
        rect("")
    )))
    .1;
    assert!(forms_of(&pdf).concat().contains("0.22 0.22 0.22 rg"));
    // The box of a line has no height, so nothing of it is in the mask
    draws_none(
        concat!(
            r#"<mask id="m"><rect width="9" height="9" fill="white"/></mask>"#,
            r#"<path d="M0 5H9" stroke="red" mask="url(#m)"/>"#
        ),
        &["RG\n", "Do\n"],
    );
}

#[test]
fn clip_paths() {
    const RECT: &str = r#"<rect width="50" height="50" fill="red" clip-path="url(#c)"/>"#;
    // In the bounding box, and clipped itself
    draws_all(
        &format!(
            r#"<clipPath id="c" clipPathUnits="objectBoundingBox"><rect width=".5" height=".5"/></clipPath>{RECT}"#
        ),
        &["0 792 m\n25 792 l\n25 767 l\n0 767 l\nh\nW\n"],
    );
    draws_all(
        &format!(
            r#"<clipPath id="d"><rect width="7" height="7"/></clipPath><clipPath id="c" clip-path="url(#d)"><rect width="9" height="9"/></clipPath>{RECT}"#
        ),
        &["7 785 l\n", "9 783 l\n"],
    );
    // A union of even-odd shapes is a mask, as is one of shapes and texts
    let (content, pdf) = draws(&sized(&format!(
        r#"<clipPath id="c"><path clip-rule="evenodd" d="M0 0H30V30H0ZM5 5H20V20H5Z"/><rect x="10" y="10" width="5" height="5"/></clipPath>{RECT}"#
    )));
    assert!(pdf.contains("/S /Alpha"), "{content}");
    let (content, pdf) = draws(&sized(&format!(
        r#"<clipPath id="c"><text y="20">Hi</text><rect width="5" height="5"/></clipPath>{RECT}"#
    )));
    let forms = forms_of(&pdf);
    assert!(!content.contains(" Tr\n") && content.contains("/SM") && forms.len() == 2, "{content}");
    assert!(forms[0].contains("BT\n") && forms[0].contains("787 l\nf\n"), "{forms:?}");
    // That of a use is moved with it
    draws_all(
        concat!(
            r#"<clipPath id="c"><rect width="5" height="5"/></clipPath><defs><rect id="r" width="50" height="50"/></defs>"#,
            r##"<use href="#r" x="20" clip-path="url(#c)"/>"##
        ),
        &["20 792 m\n25 792 l\n"],
    );
}

#[test]
fn a_faded_shape_is_one() {
    // The fill does not show under the stroke
    let rect = |more: &str| {
        draws(&sized(&format!(r#"<rect width="50" height="50" fill="red" stroke="blue" {more} opacity=".5"/>"#)))
    };
    let (content, pdf) = rect("");
    assert!(content.contains("\nB\n") && forms_of(&pdf).is_empty(), "{content}");
    assert_eq!(forms_of(&rect(r#"stroke-opacity=".5""#).1).len(), 1, "no group");
}

#[test]
fn a_filled_and_stroked_shape_is_painted_at_once() {
    draws_all(
        r#"<path d="M10 10 H50 V50 Z" fill="green" stroke="blue" stroke-width="4"/>"#,
        &["0 0.5 0 rg\n0 0 1 RG\n4 w\n10 782 m\n50 782 l\n50 742 l\nh\nB\n"],
    );
    // A line after Z starts where the closed subpath did
    draws_all(
        r#"<path d="M10 10 L50 10 L50 50 Z L 90 90" fill="red" stroke="black"/>"#,
        &["1 0 0 rg\n0 0 0 RG\n1 w\n10 782 m\n50 782 l\n50 742 l\nh\n10 782 m\n90 702 l\nB\n"],
    );
}

#[track_caller]
fn letters_are_at(svg: &str, want: &[(&str, f64, f64)]) {
    let letters = letters_of(svg);
    for &(name, x, y) in want {
        let letter = letters.get(name).unwrap_or_else(|| panic!("{svg}: no {name}"));
        let near = (letter.x - x).abs() <= 0.02 && (letter.y - y).abs() <= 0.02;
        assert!(near, "{svg}: {name} at {} {}, not {x} {y}", letter.x, letter.y);
    }
}

#[test]
fn lists_of_places_of_letters() {
    letters_are_at(
        r#"<text x="10 30 50" y="20 25">abc</text>"#,
        &[("a", 10.0, 20.0), ("b", 30.0, 25.0), ("c", 50.0, 25.0)],
    );
    letters_are_at(r#"<text x="10" y="20">a<tspan x="40" dy="5">b</tspan></text>"#, &[("b", 40.0, 25.0)]);
    let letters = letters_of(r#"<text x="10 30" y="20" rotate="0 90">ab</text>"#);
    assert!((letters["b2"].sin - 1.0).abs() <= 1e-6, "not turned");
}

#[test]
fn text_length_and_spacing() {
    let x = |attributes: &str| {
        let image = new_svg(&format!(
            r#"<svg width="300" height="100"><text y="50" font-size="20" {attributes}>iii<tspan id="end" fill="red">x</tspan></text></svg>"#
        ));
        draw(&image, 1).1.unwrap();
        let text = path_of(&image, 0).text.clone().unwrap();
        let text = text.borrow();
        let run = text.runs.iter().find(|run| run.text.starts_with('x')).unwrap();
        run.letters.as_ref().and_then(|letters| letters.first()).map_or(run.px, |letter| letter.x)
    };
    let plain = x("");
    assert!((x(r#"letter-spacing="5""#) - plain - 15.0).abs() <= 0.02);
    assert!(x(r#"textLength="200""#) >= 100.0);
}

#[test]
fn decorations_and_shifts() {
    let count = |attributes: &str| {
        let text = format!(r#"<text x="10" y="50" font-size="20" fill="red" {attributes}>ab</text>"#);
        draws(&sized(&text)).0.matches("h\n").count()
    };
    assert_eq!(count(""), 0);
    assert_eq!(count(r#"text-decoration="underline""#), 1);
    assert_eq!(count(r#"style="text-decoration:underline line-through""#), 2);
    // A line through the letters in another color is over them, and one under them is not
    let content = draws(&sized(concat!(
        r#"<text y="50" fill="red" text-decoration="underline line-through">"#,
        r#"<tspan fill="blue">a</tspan></text>"#
    )))
    .0;
    let (under, over) = (content.find(RED).unwrap(), content.rfind(RED).unwrap());
    let letters = content.find("ET\n").unwrap();
    assert!(under < letters && letters < over, "{content}");
    let image = new_svg(&sized(r#"<text y="50" font-size="20">a<tspan baseline-shift="5">b</tspan></text>"#));
    draw(&image, 1).1.unwrap();
    let text = path_of(&image, 0).text.clone().unwrap();
    let text = text.borrow();
    assert!((text.runs[0].py - text.runs[1].py - 5.0).abs() <= 0.02);
}

#[test]
fn spaces_that_are_kept() {
    let image = new_svg(&sized(r#"<text xml:space="preserve">a  b</text><text>a  b</text>"#));
    for (index, want) in ["a  b", "a b"].into_iter().enumerate() {
        assert_eq!(path_of(&image, index).text.as_ref().unwrap().borrow().runs[0].text, want);
    }
}

#[test]
fn an_svg_in_an_image() {
    let href = |size: &str| {
        let inner = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"{size}><rect width="10" height="10" fill="red"/></svg>"#
        );
        format!("data:image/svg+xml;base64,{}", base64(inner.as_bytes()))
    };
    draws_all(
        &format!(r#"<g fill="blue"><image x="20" y="20" width="30" height="40" href="{}"/></g>"#, href("")),
        &[RED, "20 767 m\n50 767 l\n50 737 l\n20 737 l\nf\n"],
    );
    draws_all(
        &format!(r#"<image x="20" y="20" width="30" height="40" preserveAspectRatio="none" href="{}"/>"#, href("")),
        &["20 772 m\n50 772 l\n50 732 l\n20 732 l\nf\n"],
    );
    draws_all(
        &format!(r#"<image x="20" y="20" href="{}"/>"#, href(r#" width="5" height="5""#)),
        &["20 772 m\n25 772 l\n25 767 l\n20 767 l\nf\n"],
    );
    draws_all(
        concat!(
            r#"<image width="10" height="10" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'%3E"#,
            r#"%3Cpath fill='lime' d='M0 0H9V9'/%3E%3C/svg%3E"/>"#
        ),
        &[LIME],
    );
    // One that is not an SVG is left out
    draws_none(r#"<image width="10" height="10" href="data:image/svg+xml,nothing"/>"#, &[" Do\n", "f\n"]);
}

#[test]
fn a_smooth_picture() {
    for (attributes, compliance, smooth) in [
        ("", Compliance::PdfUa1, true),
        (r#"style="image-rendering:pixelated""#, Compliance::PdfUa1, false),
        ("", Compliance::PdfA3aUa1, false), // Which does not allow it
    ] {
        let image =
            new_svg(&sized(&format!(r#"<image width="50" height="50" {attributes} href="data:;base64,{PICTURE}"/>"#)));
        let mut pdf = Pdf::new(PdfOptions { compliance, ..PdfOptions::default() });
        pdf.set_title("A picture");
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "A picture", "en", None, None).unwrap();
        let pdf = String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned();
        assert_eq!(pdf.contains("/Interpolate true"), smooth, "{attributes}");
    }
}

#[test]
fn numbers_a_pdf_cannot_hold() {
    let rect = r#"<rect width="5" height="5" fill="url(#g)"/>"#;
    draws_all(
        &format!(
            r#"<linearGradient id="g" gradientTransform="scale(1e30)">{STOPS}</linearGradient>{rect}<rect width="5" height="5" fill="lime"/>"#
        ),
        &[LIME],
    );
    // Coordinates that are too large are smaller ones in a larger matrix
    let pdf = draws(&format!(
        r#"<svg width="10" height="10"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="1e10">{STOPS}</linearGradient>{rect}</svg>"#
    ))
    .1;
    assert!(pdf.contains("/Coords [ 0 0 1000 0 ]"), "no coordinates of the gradient");
    assert!(SvgImage::new(r#"<svg viewBox="0 0 200 1e300"/>"#).is_err(), "an image too large for a PDF");
}

#[test]
fn limits_of_work() {
    let colors = r#"<linearGradient id="g"><stop stop-color="red"/><stop offset="1"/></linearGradient>"#;
    let selectors = format!("g {}rect{{fill:red}}", "g ".repeat(200)).repeat(500);
    for (name, svg) in [
        (
            "a text of many colors",
            format!(r#"{colors}<text fill="url(#g)">{}</text>"#, "<tspan>a</tspan>".repeat(20000)),
        ),
        (
            "long selectors",
            format!("<style>{selectors}</style>{}{}{}", "<g>".repeat(40), "<rect/>".repeat(200), "</g>".repeat(40)),
        ),
        (
            "layers that draw nothing",
            format!(
                r#"<filter id="f">{}<feGaussianBlur stdDeviation="2"/></filter>{}"#,
                r#"<feOffset in="SourceAlpha" dx="9999"/>"#.repeat(60),
                r#"<rect width="5" height="5" filter="url(#f)"/>"#.repeat(5000)
            ),
        ),
    ] {
        let start = Instant::now();
        if let Ok(image) = SvgImage::new_with_text(&sized(&svg)) {
            let _ = draw(&image, 1).1;
        }
        assert!(start.elapsed().as_secs() < 60, "{name}: {:?}", start.elapsed()); // Unoptimized
    }
    let attributes: String = (0..1001).map(|i| format!(r#"a{i}="" "#)).collect();
    assert!(SvgImage::new(&format!("<svg {attributes}/>")).is_err(), "too many attributes");
}

#[test]
fn a_filter_list_that_is_not_one_is_none() {
    for list in [
        "url(#f", "url(#f) url(#f", "blur(url(#f))", "url(#(f))", "url()", "url(#f))", ") url(#f)", "url() url()",
        "URL(#f", "blur(1px) url(", "none url(#f)", "url(#a) url(#b)",
    ] {
        draws_all(
            &format!(
                r#"<filter id="f"><feOffset dx="3"/></filter><rect width="9" height="9" fill="red" filter="{list}"/>"#
            ),
            &[RED],
        );
    }
}

#[test]
fn a_path_ends_at_its_first_error() {
    for (data, want) in [
        ("M5 5L60 60 70 L90 9", "M5 5L60 60"),
        ("M5 5L60 60x L90 9", "M5 5L60 60"),
        ("M5 5L50 1in L90 90", "M5 5L50 1"),
        ("M5 5L2em 40L90 90", "M5 5"),
        ("M5 5L60,,60 L9 90", "M5 5"),
        ("M5 M 5 5L60 60", ""),
        ("M5 5h50h h v50", "M5 5L55 5"),
        ("M5 5L60 60 , L9 90", "M5 5L60 60L9 90"),
        ("M5 5L6e1 60-1.5.5", "M5 5L60 60L-1.5 0.5"),
        ("M5 5L60 60Z 5 L9 90", "M5 5L60 60Z"),
        ("M5 5A9 9 0 1130 5 L9 90", "arc"),
        // Numbers of other languages
        ("M5 5L60 60 1d775 5", "M5 5L60 60"),
        ("M5 5L60 60 0x1p3 5", "M5 5L60 60"),
        ("M5 5L60 60 1_0 5", "M5 5L60 60"),
        ("M5 5L60 60 1e40 5", "M5 5L60 60"),
        ("M5 5L60 60 1e 5", "M5 5L60 60"),
        ("M5 5L60 60 -. 5", "M5 5L60 60"),
    ] {
        let (mut got, mut curves) = (String::new(), 0);
        for op in path_operations(data) {
            match op.cmd {
                'C' => curves += 1,
                'Z' => got.push('Z'),
                cmd => got += &format!("{cmd}{} {}", op.x, op.y),
            }
        }
        if want == "arc" {
            assert!(curves > 0 && got.ends_with("L9 90"), "{data}: {got}, {curves} curves");
        } else {
            assert_eq!(got, want, "{data}");
        }
    }
    for (text, count) in [("5,5 60,60 9", 5), ("5 5,,60 60", 2), ("5 60%% 9", 2), ("5,5,", 2), ("", 0)] {
        assert_eq!(svg_points(text).0.len(), count, "{text}");
    }
}

#[test]
fn a_transform_attribute_has_numbers_alone() {
    let x = |attribute: &str| {
        let image = new_svg(&sized(&format!(r#"<rect width="9" height="9" {attribute}/>"#)));
        path_of(&image, 0).operations[0].x
    };
    for (value, moved) in [
        ("translate(20 20)", true),
        (" translate(20,20) , scale(1)", true),
        ("translate(20 20)scale(1)", true),
        ("translate(20px,20px)", false),
        ("translate(20,,20)", false),
        ("translate(20,20),", false),
        ("rotate(10deg)", false),
        ("translateX(9)", false),
        ("scale(50%)", false),
        ("translate(20 20),,scale(1)", false),
        ("translate(20,20,)", false),
    ] {
        assert_eq!(x(&format!(r#"transform="{value}""#)) != 0.0, moved, "{value}");
    }
    assert_eq!(x(r#"style="transform:translateX(20px)""#), 20.0);
}

#[test]
fn a_use_of_a_marker_draws_nothing() {
    draws_none(r##"<marker id="m"><rect width="9" height="9" fill="red"/></marker><use href="#m"/>"##, &[RED]);
}

#[test]
fn viewports_in_units_of_the_font_size() {
    let rect = r#"<rect width="5" height="5" fill="red"/>"#;
    draws_all(&format!(r#"<g font-size="10"><svg x="1em" y="2ex">{rect}</svg></g>"#), &["10 782 m\n15 782 l\n"]);
    draws_all(
        &format!(r##"<defs><g id="r">{rect}</g></defs><use href="#r" x="2em" y="1rem"/>"##),
        &["32 776 m\n37 776 l\n"],
    );
}

#[test]
fn a_clip_path_with_a_hole_in_a_clip_path() {
    let clip = concat!(
        r#"<clipPath id="in"><path d="M10 10H90V90H10zM30 30H70V70H30z" clip-rule="evenodd"/>"#,
        r#"<circle cx="50" cy="50" r="9"/></clipPath>"#
    );
    let clipped = r#"<rect width="100" height="100" clip-path="url(#o)"/>"#;
    let of = |outer: &str| {
        new_svg(&format!(r#"<svg width="200" height="200" viewBox="0 0 100 100">{clip}{outer}{clipped}</svg>"#))
    };
    // A mask of the two shapes, and a clip path in it
    let image = of(r#"<clipPath id="o" clip-path="url(#in)"><rect width="60" height="100"/></clipPath>"#);
    let group = path_of(&image, 0).group.as_ref().unwrap();
    let (mask, group) = (group.mask.as_ref().unwrap(), &group.paths);
    assert_eq!((mask.len(), group.len(), group[0].borrow().clips.len()), (2, 1, 1));
    assert_eq!(mask[0].borrow().operations[0].x, 20.0);
    // A mask of a masked shape and another
    let image = of(concat!(
        r#"<clipPath id="o"><rect width="60" height="100" clip-path="url(#in)"/>"#,
        r#"<rect x="80" width="20" height="99"/></clipPath>"#
    ));
    let mask = path_of(&image, 0).group.as_ref().unwrap().mask.as_ref().unwrap();
    let first = mask[0].borrow();
    let inner = first.group.as_ref().unwrap().mask.as_ref().unwrap();
    assert_eq!((mask.len(), inner.len()), (2, 2));
    assert_eq!(inner[0].borrow().operations[0].x, 20.0);
}

#[test]
fn the_stroke_at_the_edge_is_cut_off() {
    for (shape, cut) in [
        (r#"<path d="M50 5V95" stroke-width="9"/>"#, false),
        (r#"<path d="M50 5V95" stroke-width="12"/>"#, true),
        (r#"<path d="M35 60L50 8L65 60" fill="none" stroke-width="7"/>"#, true), // Its miter
        (r#"<path d="M35 60L50 8L65 60" fill="none" stroke-width="7" stroke-linejoin="round"/>"#, false),
        (r#"<path d="M50 50L95 95" stroke-width="8"/>"#, false),
        (r#"<path d="M50 50L95 95" stroke-width="8" stroke-linecap="square"/>"#, true),
        (r#"<g transform="scale(10 1)"><path d="M9 20V80" stroke-width="4"/></g>"#, true), // Its pen
        (r#"<text x="20" y="30" font-size="12" stroke-width="2">a</text>"#, false),
        (r#"<text x="20" y="30" font-size="12" stroke-width="30" stroke-linejoin="round">a</text>"#, true),
    ] {
        let content = draws(&format!(r#"<svg width="100" height="100" stroke="red">{shape}</svg>"#)).0;
        let clip = "0 792 m\n100 792 l\n100 692 l\n0 692 l\nW\n";
        assert_eq!(content.contains(clip), cut, "{shape}: {content}");
    }
}

#[test]
fn the_font_size_is_read_before_what_is_of_it() {
    for attributes in [
        r#"stroke-width="1em" font-size="20""#,
        r#"font-size="20" stroke-width="1em""#,
        r#"style="stroke-width:1em;font-size:20px""#,
        r#"style="stroke-width:1em;font:20px a""#,
    ] {
        let image = new_svg(&sized(&format!(r#"<path d="M0 0H9" stroke="red" {attributes}/>"#)));
        assert_eq!(path_of(&image, 0).stroke_width, 20.0, "{attributes}");
    }
}

#[test]
fn the_transform_origin_in_the_box_of_a_shape() {
    let rect = r#"<rect x="20" y="20" width="40" height="20" transform="scale(2)""#;
    draws_all(
        &format!(r#"{rect} style="transform-box:fill-box;transform-origin:center"/>"#),
        &["0 782 m\n80 782 l\n80 742 l\n0 742 l\n"],
    );
    // It is no attribute
    draws_all(&format!(r#"{rect} transform-box="fill-box"/>"#), &["40 752 m\n120 752 l\n120 712 l\n40 712 l\n"]);
}

#[test]
fn the_selectors_for_the_copy_of_a_use() {
    let rect = r#"width="9" height="9"/>"#;
    let of = |defs: &str| format!(r##"{defs}<use href="#r"/>"##);
    draws_none(&of(&format!(r#"<style>g rect{{fill:red}}</style><defs><g><rect id="r" {rect}</g></defs>"#)), &[RED]);
    draws_all(&of(&format!(r#"<style>g rect{{fill:red}}</style><defs><g id="r"><rect {rect}</g></defs>"#)), &[RED]);
    // What it names is where it is in the file
    draws_all(
        &of(concat!(
            r#"<style>.d circle{fill:red}</style><defs class="d"><g id="r"><marker id="m" overflow="visible">"#,
            r#"<circle r="5"/></marker><path d="M20 20H40" stroke="blue" marker-end="url(#m)"/></g></defs>"#
        )),
        &[RED],
    );
}

#[test]
fn the_lines_of_a_text_fade_with_it() {
    let image = new_svg(&sized(
        r#"<g opacity="0.5"><text y="20" opacity="0.5" text-decoration="underline">a<tspan>b</tspan></text></g>"#,
    ));
    let mut path = image.paths[0].clone();
    let mut alpha = 1.0;
    while let Some(group) = path.group.take() {
        alpha *= group.opacity;
        path = group.paths[0].borrow().clone();
    }
    let text = path.text.unwrap();
    for run in &text.borrow().runs {
        let line = &run.lines[0];
        assert!(alpha * line.alpha == 0.25 && line.alpha == run.fill_alpha, "{alpha} {}", line.alpha);
    }
}

#[test]
fn a_text_with_a_language_fades() {
    let content = draws(&sized(r#"<text y="20" opacity="0.5">a<tspan systemLanguage="en">b</tspan></text>"#)).0;
    assert!(content.contains(" gs\n"), "{content}");
}

#[test]
fn the_marker_at_the_start_of_a_closed_path() {
    let vertices = vertices(&path_operations("M10 10H50V50H10Z"));
    assert_eq!((vertices[0].2, vertices[4].2), (-45.0, -45.0));
}

/// The seeds of Go's fuzz test: the steps of a filter that make a picture; the
/// places, the lengths and the lines of texts, and the styles of CSS; and clip
/// paths, markers, uneven pens and an SVG in another
const SEEDS: [&str; 3] = [
    r##"<svg width="50" height="50"><filter id="f" primitiveUnits="objectBoundingBox"><feTurbulence baseFrequency=".1 .2" numOctaves="3" seed="2" stitchTiles="stitch" type="fractalNoise" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale=".2" xChannelSelector="R"/><feConvolveMatrix order="3 2" kernelMatrix="1 0 1 0 -1 2" divisor="2" bias=".1" edgeMode="wrap" preserveAlpha="true"/><feTile result="t"/><feSpecularLighting surfaceScale="3" specularExponent="9" lighting-color="lime"><feSpotLight x="9" y="9" z="9" pointsAtX="1" limitingConeAngle="30"/></feSpecularLighting><feDiffuseLighting in="t"><feDistantLight azimuth="9" elevation="40"/></feDiffuseLighting><feComposite in2="t" operator="lighter"/><feImage href="#c"/></filter><circle id="c" r="9" cx="20" cy="20" fill="red" filter="url(#f) blur(1px) url(#f)"/></svg>"##,
    r##"<!DOCTYPE svg [<!ENTITY e "fill:red">]><svg width="50" height="50" style="background:lime" transform="rotate(9)"><style>:root{--a:blue}[id^="t"] tspan{fill:var(--a,red)!important}#r{width:2em;transform:rotate(9deg);transform-origin:50% 1px}</style><text id="t" style="&e;" x="1 9 20" dy="9,1" rotate="9 20" textLength="40" lengthAdjust="spacingAndGlyphs" letter-spacing="1" text-decoration="underline">ab <tspan baseline-shift="super" xml:space="preserve" text-decoration="line-through"> cd</tspan></text><rect id="r" height="9"/></svg>"##,
    r##"<svg width="50" height="50"><clipPath id="d"><text y="9">a</text></clipPath><clipPath id="c" clip-path="url(#d)" clipPathUnits="objectBoundingBox"><path clip-rule="evenodd" d="M0 0H1V1H0ZM.2 .2H.8V.8H.2Z"/><circle r=".3"/></clipPath><marker id="m" orient="auto-start-reverse" viewBox="0 0 9 9" refX="50%"><path d="M0 0L9 5" fill="context-stroke"/></marker><g clip-path="url(#c)" transform="scale(3 1)"><path d="M1 9H9L4 20Z" stroke="red" stroke-dasharray="1 2" pathLength="9" marker-mid="url(#m)" marker-start="url(#m)" paint-order="markers stroke"/><path d="M5 5L5 5" stroke-linecap="square" stroke="lime" vector-effect="non-scaling-stroke"/></g><image width="9" height="9" href="data:image/svg+xml,&lt;svg viewBox='0 0 9 9'>&lt;circle r='9'/>&lt;/svg>"/></svg>"##,
];

#[test]
fn cut_and_broken_images_do_not_panic() {
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let program: std::sync::Arc<[u8]> = std::fs::read(path).unwrap().into();
    let draw = |svg: &str| {
        crate::svg_cost::svg_cost(svg.as_bytes(), 1_000_000);
        let image = SvgImage::new_with_text(svg).ok()?;
        let mut pdf = Pdf::new(PdfOptions::default());
        pdf.set_title("Cut");
        let font = pdf.add_font(program.clone()).unwrap();
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_in_fonts(&mut pdf.page(page), &image, "Cut", "en", Some(font), None, None).ok()?;
        pdf.complete().ok()
    };
    for seed in SEEDS {
        assert!(draw(seed).is_some(), "{seed}");
        for at in (0..seed.len()).step_by(7) {
            draw(&format!("{}{}", &seed[..at], &seed[(at + 3).min(seed.len())..]));
        }
    }
}
