//! The filters of the SVG images, their shadows and their blurs, and their
//! texts on a path, as Go's svgfilter_test.go and svgtextpath_test.go check
//! them, with the same expected numbers but for the widths of the letters,
//! which are those of IBM Plex Sans here. The engine draws on pages it makes
//! and has no PDF/A-1.

use crate::pdf::{Pdf, PdfOptions, joined};
use crate::svg::draw_svg_on;
use crate::svg_cost::svg_cost;
use crate::svg_filter::Kind;
use crate::svg_filter_draw::FilterPart;
use crate::svg_gradient::finite_inverse;
use crate::svg_image::SvgImage;
use crate::svg_picture::Picture;
use crate::svg_recolor_tests::{PHOTO, base64};
use crate::svg_text_path::Letter;
use std::collections::HashMap;
use std::f64::consts::SQRT_2;
use std::rc::Rc;
use std::time::Instant;

const SHADOW: &str = r##"<filter id="f" x="-1" y="-1" width="3" height="3"><feDropShadow dx="10" dy="20" stdDeviation="4" flood-color="#0000ff" flood-opacity="0.5"/></filter>"##;
/// A picture of 2 by 1 pixels
pub(crate) const PICTURE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC";

/// The image drawn as many times, each on a page of its own, in IBM Plex Sans:
/// the content of the first page inside its Figure, and the PDF, uncompressed,
/// or its error
pub(crate) fn draw(image: &SvgImage, times: usize) -> (String, Result<String, String>) {
    let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
    pdf.set_title("Filters");
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let font = pdf.add_font(std::fs::read(path).unwrap().into()).unwrap();
    let mut content = String::new();
    for _ in 0..times {
        let page = pdf.new_page(612.0, 792.0).unwrap();
        let mut p = pdf.page(page);
        draw_svg_on(&mut p, image, "A filter", "en", Some(font), None).unwrap();
        if content.is_empty() {
            let buf = String::from_utf8_lossy(&p.page.buf).into_owned();
            content = buf[buf.find("BDC\n").unwrap() + 4..buf.rfind("EMC\n").unwrap()].to_string();
        }
    }
    (content, pdf.complete().map(|bytes| String::from_utf8_lossy(&joined(bytes)).into_owned()))
}

/// An image of 300 by 300 with the content
fn image_of(svg: &str) -> SvgImage {
    SvgImage::new_with_text(&format!(r#"<svg width="300" height="300">{svg}</svg>"#)).unwrap()
}

pub(crate) fn drawn(svg: &str) -> (String, String) {
    let (content, pdf) = draw(&image_of(svg), 1);
    (content, pdf.unwrap())
}

/// What the filters of the image drew, the parts of each after those of the one
/// before
fn parts_of(image: &SvgImage) -> Vec<FilterPart> {
    let filters = image.paths.iter().filter_map(|path| path.filter.as_ref());
    filters.flat_map(|filter| filter.drawn_parts()).collect()
}

pub(crate) fn filter_parts(svg: &str) -> Vec<FilterPart> {
    let image = image_of(svg);
    draw(&image, 1).1.unwrap();
    parts_of(&image)
}

pub(crate) fn picture(part: &FilterPart) -> &Picture {
    part.picture.as_ref().expect("a picture")
}

/// The alpha, 0 to 255, of the picture at the point of the image, and its color
/// there
pub(crate) fn alpha_at(picture: &Picture, x: f64, y: f64) -> (i32, [i32; 3]) {
    let m = finite_inverse(&picture.matrix).unwrap();
    let image = &picture.data.image;
    let (width, height) = (image.pixel_width as usize, image.pixel_height as usize);
    let column = ((m[0] * x + m[2] * y + m[4]) * width as f64).floor();
    let row = ((m[1] * x + m[3] * y + m[5]) * height as f64).floor();
    if column < 0.0 || row < 0.0 || column >= width as f64 || row >= height as f64 {
        return (0, [0; 3]);
    }
    let inflate = |data: &[u8], size: usize| {
        let bytes = crate::inflate::zlib_inflate(data, size, &String::new).unwrap();
        assert_eq!(bytes.len(), size);
        bytes
    };
    let alpha = inflate(image.alpha.as_ref().unwrap(), width * height);
    let at = row as usize * width + column as usize;
    let color = match &image.palette {
        Some(palette) => palette.clone(),
        None => inflate(&image.stream, 3 * alpha.len())[3 * at..][..3].to_vec(),
    };
    (alpha[at].into(), [color[0].into(), color[1].into(), color[2].into()])
}

#[track_caller]
fn alpha_is(name: &str, part: &FilterPart, x: f64, y: f64, alpha: i32) {
    let got = alpha_at(picture(part), x, y).0;
    assert!((got - alpha).abs() <= 5, "{name}: an alpha of {got} at {x} {y}, not {alpha}");
}

#[test]
fn a_shadow_is_a_picture_under_the_element() {
    let svg = format!(r#"{SHADOW}<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#);
    let parts = filter_parts(&svg);
    assert!(parts.len() == 2 && parts[1].graphic, "{parts:?}");
    // The rectangle moved by 10, 20: half of it at its edge, a quarter at a
    // corner
    alpha_is("middle", &parts[0], 90.0, 90.0, 127);
    alpha_is("edge", &parts[0], 60.0, 90.0, 64);
    alpha_is("corner", &parts[0], 60.0, 70.0, 32);
    alpha_is("a deviation out", &parts[0], 56.0, 90.0, 20);
    alpha_is("outside", &parts[0], 46.0, 90.0, 0);
    assert_eq!(alpha_at(picture(&parts[0]), 90.0, 90.0).1, [0, 0, 255]);
    let (content, pdf) = drawn(&svg);
    assert!(content.find(" Do\n").unwrap() < content.find("1 0 0 rg\n50 742 m\n").unwrap(), "{content}");
    assert_eq!(pdf.matches("/Subtype /Image").count(), 2);
}

#[test]
fn a_shadow_with_no_blur_is_no_picture() {
    let (content, pdf) = drawn(concat!(
        r#"<filter id="f"><feDropShadow dx="1" dy="2" stdDeviation="0" flood-color="blue" flood-opacity=".5"/></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#
    ));
    assert!(!pdf.contains("/Subtype /Image") && pdf.contains("/S /Alpha"));
    assert!(content.contains("1 0 0 1 1 -2 cm\n") && content.contains("0 0 1 rg\n"), "{content}");
}

#[test]
fn a_blur_is_in_the_colors_of_the_element() {
    let blur = |space: &str| {
        format!(
            r#"<filter id="f" x="-1" y="-1" width="3" height="3"{space}><feGaussianBlur stdDeviation="4"/></filter>"#
        )
    };
    let rect = r##"<rect x="50" y="50" width="60" height="40" fill="#c80" opacity="0.4" filter="url(#f)"/>"##;
    let parts = filter_parts(&(blur("") + rect));
    assert!(parts.len() == 1 && picture(&parts[0]).data.image.palette.is_some(), "{parts:?}");
    alpha_is("one color", &parts[0], 80.0, 70.0, 255); // The opacity is that of the group
    // Of two colors they mix in linear RGB, where half and half is lighter
    for (space, mixed) in [("", [188, 188, 0]), (r#" color-interpolation-filters="sRGB""#, [128, 128, 0])] {
        let two = concat!(
            r#"<g filter="url(#f)"><rect x="50" y="50" width="30" height="60" fill="red"/>"#,
            r#"<rect x="80" y="50" width="30" height="60" fill="lime"/></g>"#
        );
        let parts = filter_parts(&(blur(space) + two));
        assert_eq!(parts.len(), 1);
        let left = alpha_at(picture(&parts[0]), 80.0, 80.0).1;
        let right = alpha_at(picture(&parts[0]), 79.7, 80.0).1;
        for k in 0..3 {
            let mean = (left[k] + right[k]) / 2;
            assert!((mean - mixed[k]).abs() <= 8, "{space}: {left:?} and {right:?}, not {mixed:?}");
        }
    }
}

#[test]
fn the_steps_of_an_exported_shadow_are_one() {
    let filter = concat!(
        r#"<filter id="f" x="0" y="0" width="300" height="300" filterUnits="userSpaceOnUse" "#,
        r#"color-interpolation-filters="sRGB"><feFlood flood-opacity="0" result="bg"/><feColorMatrix in="SourceAlpha" "#,
        r#"values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0" result="hard"/><feOffset dy="20"/>"#,
        r#"<feGaussianBlur stdDeviation="4"/><feComposite in2="hard" operator="out"/>"#,
        r#"<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.5 0"/><feBlend in2="bg" result="shadow"/>"#,
        r#"<feBlend in="SourceGraphic" in2="shadow"/></filter>"#
    );
    let rect = |fill: &str| {
        filter_parts(&format!(r#"{filter}<rect x="50" y="50" width="60" height="40" {fill} filter="url(#f)"/>"#))
    };
    let parts = rect(r#"fill="white""#);
    assert!(parts.len() == 2 && parts[0].cut.is_none() && parts[1].graphic, "{parts:?}");
    alpha_is("shadow", &parts[0], 80.0, 95.0, 125);
    assert_eq!(alpha_at(picture(&parts[0]), 80.0, 95.0).1, [255, 0, 0]);
    // Under an element that is see-through the shadow is cut out by its shape
    let parts = rect(r#"fill-opacity=".5""#);
    assert_eq!(parts.len(), 2);
    alpha_is("cut", &parts[0], 80.0, 80.0, 0);
}

#[test]
fn a_shadow_does_not_show_through_an_element_faded_with_it() {
    let parts = filter_parts(concat!(
        r#"<filter id="f"><feDropShadow dx="0" dy="9" stdDeviation="2"/><feComponentTransfer>"#,
        r#"<feFuncA type="linear" slope="0.5"/></feComponentTransfer></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#
    ));
    assert!(parts.len() == 2 && parts[0].cut == Some(Kind::Out) && parts[1].alpha == 0.5, "{parts:?}");
    alpha_is("beside", &parts[0], 80.0, 93.0, 125);
}

#[test]
fn an_inner_shadow_is_cut_by_the_element() {
    let svg = concat!(
        r#"<filter id="f" color-interpolation-filters="sRGB">"#,
        r#"<feOffset in="SourceAlpha" dx="8"/><feGaussianBlur stdDeviation="3"/>"#,
        r#"<feComposite in2="SourceAlpha" operator="arithmetic" k2="-1" k3="1"/>"#,
        r#"<feColorMatrix values="0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 1 0"/><feBlend in2="SourceGraphic"/></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#
    );
    let parts = filter_parts(svg);
    assert!(parts.len() == 2 && parts[0].graphic && parts[1].cut == Some(Kind::In), "{parts:?}");
    alpha_is("left", &parts[1], 51.0, 70.0, 250);
    alpha_is("middle", &parts[1], 80.0, 70.0, 0);
    assert_eq!(drawn(svg).1.matches("/S /Alpha").count(), 1);
}

#[test]
fn the_functions_of_a_filter_property() {
    let rect = |filter: &str| {
        filter_parts(&format!(r#"<rect x="50" y="50" width="60" height="40" color="lime" style="filter:{filter}"/>"#))
    };
    let parts = rect("drop-shadow(rgba(0, 0, 255, 0.5) 10px 20px 4px)");
    assert_eq!(parts.len(), 2);
    alpha_is("edge", &parts[0], 60.0, 90.0, 64);
    let parts = rect("grayscale(1) blur(4px) opacity(50%)");
    assert_eq!(parts.len(), 1);
    alpha_is("blur", &parts[0], 50.0, 70.0, 64);
    let parts = rect("drop-shadow(1px 2px)");
    assert!(parts.len() == 2 && parts[0].picture.is_none(), "{parts:?}");
    assert_eq!((parts[0].color, parts[0].dx, parts[0].dy), (0x00FF00, 1.0, 2.0));
}

#[test]
fn a_filter_that_is_not_drawn_leaves_the_element_as_it_is() {
    let rect = r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#;
    let plain = drawn(rect).0;
    let many = format!(r#"<filter id="f">{}</filter>"#, r#"<feGaussianBlur stdDeviation="3"/>"#.repeat(65));
    for filter in ["", r#"<filter id="f"><feOffset/><feGaussianBlur stdDeviation="0"/></filter>"#, &many] {
        let content = drawn(&format!("{filter}{rect}")).0;
        assert!(content.contains("1 0 0 rg\n50 742 m\n110 742 l\n110 702 l\n50 702 l\nf\n"), "{filter}: {content}");
        assert!(!content.contains(" Do\n") && content.len() < plain.len() + 100, "{filter}: {content}");
    }
}

#[test]
fn a_filter_of_a_text_and_under_a_clip_path() {
    let parts = filter_parts(&format!(r#"{SHADOW}<text x="50" y="90" font-size="80" filter="url(#f)">l</text>"#));
    assert_eq!(parts.len(), 2);
    let most = (60..90).map(|x| alpha_at(picture(&parts[0]), x.into(), 80.0).0).max().unwrap();
    assert!((60..=127).contains(&most), "an alpha of {most}");
    // The clip path of the element clips its shadow, but not what is blurred
    let svg = format!(
        r#"{SHADOW}<clipPath id="c"><rect x="50" y="50" width="70" height="70"/></clipPath><rect x="50" y="50" width="90" height="40" clip-path="url(#c)" filter="url(#f)"/>"#
    );
    let content = drawn(&svg).0;
    assert_eq!(content.matches("120 672 l\n").count(), 2, "{content}");
    alpha_is("past the clip", &filter_parts(&svg)[0], 135.0, 90.0, 127);
}

#[test]
fn a_filter_of_a_stroke_a_gradient_and_a_picture() {
    let filter = concat!(
        r#"<filter id="f" x="-1" y="-1" width="3" height="3" color-interpolation-filters="sRGB">"#,
        r#"<feDropShadow dx="0" dy="0" stdDeviation="2"/></filter>"#
    );
    let of = |svg: &str| filter_parts(&format!("{filter}{svg}"));
    let dashed = r#"stroke="red" fill="none" stroke-width="20" stroke-dasharray="40 20" filter="url(#f)""#;
    // A box of no height, and so nothing of it is in the filter
    assert_eq!(of(&format!(r#"<path d="M40 60 H140" {dashed}/>"#)).len(), 0);
    let parts = of(&format!(r#"<path d="M40 60 H140 V100" {dashed}/>"#));
    alpha_is("dash", &parts[0], 60.0, 60.0, 255);
    alpha_is("gap", &parts[0], 90.0, 60.0, 0);
    alpha_is("end of a dash", &parts[0], 80.0, 60.0, 124);
    let parts = of(concat!(
        r#"<linearGradient id="g"><stop/><stop offset="1" stop-opacity="0"/></linearGradient>"#,
        r#"<rect x="50" y="50" width="100" height="40" fill="url(#g)" filter="url(#f)"/>"#
    ));
    alpha_is("gradient", &parts[0], 75.0, 70.0, 191);
    alpha_is("gradient", &parts[0], 125.0, 70.0, 64);
    let parts = of(&format!(
        r#"<image x="50" y="50" width="100" height="100" href="data:;base64,{PICTURE}" filter="url(#f)"/>"#
    ));
    assert_eq!(parts.len(), 2);
    alpha_is("picture", &parts[0], 100.0, 100.0, 255);
}

#[test]
fn a_pattern_of_a_jpeg_is_drawn_as_it_is_each_time() {
    // The colors of a JPEG are not read
    let pattern = format!(
        r##"<pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse"><image width="4" href="data:;base64,{}"/></pattern>"##,
        base64(PHOTO)
    );
    for shape in [
        r##"<rect x="50" y="50" width="60" height="40" fill="url(#p)" style="filter:blur(2px)"/>"##,
        r##"<text x="50" y="90" font-size="40" fill="none" stroke="url(#p)" style="filter:blur(2px)">Text</text>"##,
    ] {
        let mut image = image_of(&format!("{pattern}{shape}"));
        // Drawn again once it is scaled, when the mean of the tile is known
        for _ in 0..2 {
            draw(&image, 1).1.unwrap();
            let parts = parts_of(&image);
            assert!(parts.len() == 1 && parts[0].graphic && parts[0].picture.is_none(), "{shape}: {parts:?}");
            image.scale_by(0.5);
        }
    }
}

#[test]
fn a_filter_is_scaled_with_the_image_and_drawn_once() {
    let mut image = image_of(&format!(
        r#"{SHADOW}<rect x="50" y="50" width="60" height="40" filter="url(#f)"/><rect x="150" y="50" width="60" height="40" filter="url(#f)"/>"#
    ));
    draw(&image, 1).1.unwrap(); // Drawn again once it is scaled
    image.scale_by(0.5);
    let pdf = draw(&image, 3).1.unwrap();
    assert_eq!(pdf.matches("/Subtype /Image").count(), 2); // A picture and its soft mask
    let parts = parts_of(&image);
    alpha_is("half", &parts[0], 45.0, 45.0, 127);
    alpha_is("half", &parts[2], 95.0, 45.0, 127);
    // What was drawn is that of the copies of the image too, until they are
    // scaled, and of the copies of a scale
    let id = |image: &SvgImage| picture(&parts_of(image)[0]).data.id;
    assert_eq!(id(&image), id(&image.deep_clone()));
    let copy = image.scaled_copy(2.0);
    assert!(parts_of(&copy).is_empty());
    draw(&copy, 1).1.unwrap();
    assert_eq!(id(&copy), id(&image.scaled_copy(2.0)));
    assert!(parts_of(&image.scaled_copy(3.0)).is_empty());
}

#[test]
fn filters_are_limited() {
    const PAGE: &str = r#"<rect width="300" height="300" filter="url(#f)"/>"#;
    let wide = r#"<filter id="f"><feGaussianBlur stdDeviation="1"/>"#;
    let doubled = r#"<feComposite operator="arithmetic" k1=".5" k2=".3" k3=".3"/>"#.repeat(60);
    let merged = "<feMerge><feMergeNode/><feMergeNode/></feMerge>".repeat(60);
    for (name, svg) in [
        ("many", format!("{wide}</filter>{}", PAGE.repeat(20))),
        (
            "doubled",
            format!(
                r#"{wide}{doubled}<feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/></filter>{PAGE}"#
            ),
        ),
        ("merged", format!("{wide}{merged}</filter>{PAGE}")),
        (
            "far",
            format!(r#"{wide}</filter><path d="M0 0L1e8 1e8" stroke="red" stroke-dasharray="1 1" filter="url(#f)"/>"#),
        ),
        (
            "huge",
            format!(
                r#"<filter id="f"><feDropShadow dx="1e30" dy="1e5" stdDeviation="1e30"/></filter>{PAGE}<rect x="1e30" width="1e35" height="1e38" stroke="red" stroke-width="1e20" filter="url(#f)"/>"#
            ),
        ),
    ] {
        let start = Instant::now();
        filter_parts(&svg);
        assert!(start.elapsed().as_secs() < 60, "{name} took {:?}", start.elapsed()); // Unoptimized
    }
    let lines = "L300 300L1 0".repeat(400000);
    let image = image_of(&format!(r#"{wide}</filter><path filter="url(#f)" d="M0 0{lines}"/>"#));
    let error = draw(&image, 1).1.unwrap_err();
    assert!(error.contains("The shadows and the blurs of the SVG are too many to draw."), "{error}");
}

#[test]
fn a_shadow_too_far_away_leaves_the_element() {
    let content = drawn(concat!(
        r#"<filter id="f" filterUnits="userSpaceOnUse" x="-1e6" y="0" width="2e6" height="300">"#,
        r#"<feDropShadow dx="1e6" dy="0" stdDeviation="0"/></filter><g transform="scale(1e5)">"#,
        r#"<rect width="9e-5" height="9e-5" fill="red" filter="url(#f)"/></g>"#
    ))
    .0;
    assert!(content.contains("1 0 0 rg\n0 792 m\n"), "{content}");
}

#[test]
fn filters_in_filters_draw_what_they_hold_once() {
    let hard = concat!(
        r#"<filter id="f" x="-9" y="-9" width="19" height="19" "#,
        r#"color-interpolation-filters="sRGB"><feDropShadow dx="1" dy="1" stdDeviation="0"/></filter>"#
    );
    let (open, close) = (r#"<g filter="url(#f)">"#.repeat(40), "</g>".repeat(40));
    let pdf = drawn(&format!(r#"{hard}{open}<rect width="9" height="9"/>{close}"#)).1;
    assert_eq!(pdf.matches("/Subtype /Form").count(), 40);
}

#[test]
fn a_filter_of_a_gradient_that_has_no_inverse() {
    for attributes in [
        r#"gradientTransform="matrix(1e160 1e160 1e160 1e160 0 0)""#,
        r#"gradientTransform="matrix(1e-160 0 0 1e-160 0 0)""#,
        r#"gradientTransform="scale(1e-120)" x2="1e200""#,
        r#"x1="1e300" x2="-1e300""#,
        r#"x1="5" x2="5""#,
    ] {
        for blurred in ["", r#" in="SourceAlpha""#] {
            filter_parts(&format!(
                r#"<filter id="f"><feGaussianBlur{blurred} stdDeviation="2"/></filter><linearGradient id="g" gradientUnits="userSpaceOnUse" {attributes}><stop/><stop offset="1" stop-color="red" stop-opacity=".5"/></linearGradient><rect width="50" height="50" fill="url(#g)" filter="url(#f)"/>"#
            ));
        }
    }
}

#[test]
fn a_filter_of_a_mask_has_the_clips_of_the_mask() {
    for clip in ["", r#" clip-path="url(#c)""#] {
        let parts = filter_parts(&format!(
            r#"<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="300" height="300"><feDropShadow dx="0" dy="120" stdDeviation="2"/></filter><clipPath id="c"><rect width="300" height="300"/></clipPath><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="50" height="100"><rect width="300" height="300" fill="white"/></mask><g filter="url(#f)"{clip}><g mask="url(#m)"><rect width="200" height="80"/></g></g>"#
        ));
        alpha_is("masked", &parts[0], 25.0, 160.0, 255);
        alpha_is("masked out", &parts[0], 90.0, 160.0, 0);
    }
}

#[test]
fn a_filter_of_many_lines_in_no_order_and_of_many_clips() {
    let mut path = String::from("M0 0");
    let mut x = 1i64;
    for i in 0..40000 {
        x = x * 7919 % 299993;
        path += &format!("L{}.{} {}", x / 1000, x % 1000, 1 - i % 2);
    }
    let blur = r#"<filter id="f" x="-1" width="3" y="-9" height="19"><feGaussianBlur stdDeviation="2"/></filter>"#;
    let clips = r#"<g clip-path="url(#c)">"#.repeat(40);
    let rects = r#"<rect width="300" height="300"/>"#.repeat(100);
    let round = format!(
        r#"<path filter="url(#f)" fill="none" stroke="red" stroke-width="9" stroke-dasharray="1 1" stroke-linejoin="round" stroke-linecap="round" d="M0 0{}"/>"#,
        "L300 300L0 299".repeat(2000)
    );
    for (name, svg) in [
        ("dashes", format!("{blur}{round}")),
        (
            "functions",
            format!(
                "<style>rect{{filter:{}blur(1px)}}g{{filter:{}blur(1px)}}</style>{}",
                "a() ".repeat(250000),
                "a() ".repeat(450),
                "<g/><rect/>".repeat(20000)
            ),
        ),
        ("sorted", format!(r#"{blur}<path filter="url(#f)" d="{path}"/>"#)),
        (
            "clips",
            format!(
                r#"{blur}<clipPath id="c"><rect width="300" height="300"/></clipPath><g filter="url(#f)">{clips}{rects}{}"#,
                "</g>".repeat(41)
            ),
        ),
    ] {
        let start = Instant::now();
        let drawn = draw(&image_of(&svg), 1);
        assert_eq!(drawn.1.is_err(), name == "clips" || name == "dashes", "{name}"); // Too many to draw
        assert!(start.elapsed().as_secs() < 60, "{name} took {:?}", start.elapsed()); // Unoptimized
    }
}

#[test]
fn the_blurred_stroke_of_a_text_is_closed() {
    // The left side of the E, which closes its contour, is as dark as its other
    // upright
    let parts = filter_parts(
        r##"<filter id="f" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="1"/></filter><text x="50" y="200" font-size="200" font-family="IBM Plex Sans" fill="none" stroke="#f00" stroke-width="6" filter="url(#f)">BDEH</text>"##,
    );
    assert_eq!(parts.len(), 1);
    // Across the middle of the lower half of each letter there are the edges of
    // its contours, in pairs
    let (mut edges, mut inside) = (0, false);
    for i in 0..1120 {
        let x = 40.0 + 0.5 * f64::from(i);
        if (alpha_at(picture(&parts[0]), x, 165.0).0 > 100) != inside {
            inside = !inside;
            edges += 1;
        }
    }
    assert_eq!(edges, 2 * (4 + 4 + 2 + 4));
}

#[test]
fn what_a_switch_and_a_font_change_is_drawn_again() {
    let image = image_of(&format!(
        r#"{SHADOW}<g filter="url(#f)"><switch><rect systemLanguage="fr" x="50" y="50" width="20" height="40"/><rect x="50" y="50" width="60" height="40"/></switch></g>"#
    ));
    let mut pdf = Pdf::new(PdfOptions::default());
    let page = pdf.new_page(612.0, 792.0).unwrap();
    for (language, alpha) in [("en", 127), ("fr", 0), ("en", 127)] {
        draw_svg_on(&mut pdf.page(page), &image, "A filter", language, None, None).unwrap();
        alpha_is(language, &parts_of(&image)[0], 100.0, 90.0, alpha);
    }
    let image = image_of(&format!(r#"{SHADOW}<text x="50" y="90" font-size="80" filter="url(#f)">m</text>"#));
    let mut widths = Vec::new();
    for name in ["Regular", "Bold", "Regular"] {
        let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-{name}.otf", env!("CARGO_MANIFEST_DIR"));
        let font = pdf.add_font(std::fs::read(path).unwrap().into()).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "A filter", "en", Some(font), None).unwrap();
        widths.push(picture(&parts_of(&image)[0]).matrix[0]);
    }
    assert!(widths[0] == widths[2] && widths[0] < widths[1], "{widths:?}");
}

const LINE: &str = r#"<defs><path id="l" d="M20 50 H220"/></defs>"#;

/// The letters of the texts of the image drawn, by their characters, "a", or
/// "a2" for the second a
pub(crate) fn letters_of(svg: &str) -> HashMap<String, Letter> {
    let image = image_of(svg);
    draw(&image, 1).1.unwrap();
    let mut letters = HashMap::new();
    for text in image.paths.iter().filter_map(|path| path.text.as_ref()) {
        for run in &text.borrow().runs {
            if run.curve.is_none() && !run.text.is_empty() {
                let letter = Letter { width: run.width, ..Letter::at(Vec::new(), run.px, run.py) };
                letters.insert(run.text.clone(), letter);
            }
            for letter in run.letters.iter().flatten() {
                let mut name: String = letter.text.iter().filter_map(|&c| char::from_u32(c)).collect();
                if letters.contains_key(&name) {
                    name.push('2');
                }
                letters.insert(name, letter.clone());
            }
        }
    }
    letters
}

#[track_caller]
fn letter_at(name: &str, letters: &HashMap<String, Letter>, at: (&str, f64, f64, f64)) {
    let letter = letters.get(at.0).unwrap_or_else(|| panic!("{name}: no {}", at.0));
    let angle = letter.sin.atan2(letter.cos).to_degrees();
    let near = (letter.x - at.1).abs() <= 0.02 && (letter.y - at.2).abs() <= 0.02 && (angle - at.3).abs() <= 0.5;
    assert!(near && letter.width > 0.0, "{name}: at {} {}, turned {angle}, not {at:?}", letter.x, letter.y);
}

/// The width of the text at 10 points
fn width_of(text: &str) -> f64 {
    letters_of(&format!(r#"<text font-size="10">{text}</text>"#))[text].width
}

#[test]
fn a_text_path_places_the_letters_along_the_path() {
    let [a, b, ab, space] = ["a", "b", "ab", "a b"].map(width_of);
    let (after_a, after_ab) = (ab - b, width_of("abc") - width_of("c"));
    let space = space - b;
    for (name, svg, at) in [
        (
            "line",
            r##"<textPath href="#l">abc</textPath>"##,
            vec![("a", 20.0, 50.0, 0.0), ("b", 20.0 + after_a, 50.0, 0.0), ("c", 20.0 + after_ab, 50.0, 0.0)],
        ),
        ("startOffset", r##"<textPath href="#l" startOffset="30">a</textPath>"##, vec![("a", 50.0, 50.0, 0.0)]),
        ("percent", r##"<textPath href="#l" startOffset="25%">a</textPath>"##, vec![("a", 70.0, 50.0, 0.0)]),
        (
            "anchor",
            r##"<textPath href="#l" startOffset="50%" text-anchor="middle">ab</textPath>"##,
            vec![("a", 120.0 - ab / 2.0, 50.0, 0.0), ("b", 120.0 - ab / 2.0 + after_a, 50.0, 0.0)],
        ),
        ("end", r##"<textPath href="#l">a</textPath>b"##, vec![("a", 20.0, 50.0, 0.0), ("b", 220.0, 50.0, 0.0)]),
        (
            "tspans",
            r##"<textPath href="#l">a<tspan x="100" y="7">b</tspan><tspan dx="4" dy="-6">c</tspan></textPath>"##,
            vec![("a", 20.0, 50.0, 0.0), ("b", 120.0, 50.0, 0.0), ("c", 124.0 + b, 44.0, 0.0)],
        ),
        ("side", r##"<textPath href="#l" side="right">a</textPath>"##, vec![("a", 220.0, 50.0, 180.0)]),
        ("path", r##"<textPath path="M9 9 V99" href="#l">a</textPath>"##, vec![("a", 9.0, 9.0, 90.0)]),
        (
            "past the ends",
            r##"<textPath href="#l" startOffset="-4">ab</textPath><textPath href="#l" startOffset="196">cd</textPath>"##,
            vec![("b", 16.0 + after_a, 50.0, 0.0), ("c", 216.0, 50.0, 0.0)],
        ),
        (
            "marks",
            "<textPath href=\"#l\">a\u{301} b</textPath>",
            vec![("a\u{301}", 20.0, 50.0, 0.0), ("b", 20.0 + space, 50.0, 0.0)],
        ),
    ] {
        let letters = letters_of(&format!(r#"{LINE}<text font-size="10">{svg}</text>"#));
        assert_eq!(letters.len(), at.len(), "{name}");
        for at in at {
            letter_at(name, &letters, at);
        }
    }
    assert!(a > 0.0);
    // The x, dx and dy of the text move the text on the path, and its y does not
    let letters = letters_of(&format!(
        r##"{LINE}<text font-size="10" x="40" y="9" dx="3" dy="5">
        <textPath href="#l">a</textPath></text>"##
    ));
    letter_at("text", &letters, ("a", 63.0, 55.0, 0.0));
    // The transform of the path, its pathLength, and a shape
    let letters = letters_of(concat!(
        r#"<rect id="r" x="10" y="10" width="50" height="100" pathLength="30" transform="translate(5 0)" fill="none"/>"#,
        r##"<text font-size="10"><textPath href="#r" startOffset="6">a</textPath></text>"##
    ));
    letter_at("shape", &letters, ("a", 65.0, 20.0, 90.0));
}

#[test]
fn a_text_path_turns_the_letters_on_a_curve() {
    // A half circle of a radius of 100, from its left to its right
    let on_arc = |offset: &str| {
        letters_of(&format!(
            r##"<path id="c" fill="none" d="M50 150 A100 100 0 0 1 250 150"/><text font-size="10"><textPath href="#c" startOffset="{offset}" text-anchor="middle">a</textPath></text>"##
        ))
    };
    let half = width_of("a") / 2.0;
    letter_at("top", &on_arc("50%"), ("a", 150.0 - half, 50.0, 0.0));
    let (x, y) = (150.0 - 50.0 * SQRT_2, 150.0 - 50.0 * SQRT_2);
    letter_at("eighth", &on_arc("78.54"), ("a", x - half * SQRT_2 / 2.0, y + half * SQRT_2 / 2.0, -45.0));
}

#[test]
fn a_text_path_of_no_path_is_not_drawn() {
    for svg in [
        r##"<textPath href="#none">a</textPath>"##,
        "<textPath>a</textPath>",
        r#"<textPath path="M9 9">a</textPath>"#,
        r##"<textPath href="#l"><textPath href="#l">a</textPath></textPath>"##,
        r##"<textPath href="#t">a</textPath>"##,
    ] {
        assert!(letters_of(&format!(r#"{LINE}<text id="t" font-size="10">{svg}</text>"#)).is_empty(), "{svg}");
    }
}

#[test]
fn a_text_path_is_text_in_one_text_object() {
    let content = drawn(r#"<text font-size="10" fill="red"><textPath path="M20 50 V200">ab</textPath></text>"#).0;
    let counts = ["BT\n", "0 -1 1 0 20 742 Tm\n", " Tm\n"].map(|part| content.matches(part).count());
    assert_eq!(counts, [1, 1, 2], "{content}");
    // A gradient is across all of it, and a clip path clips with it
    let pdf = drawn(concat!(
        r#"<linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>"#,
        r#"<clipPath id="c"><text font-size="10"><textPath path="M0 90 H90">abc</textPath></text></clipPath>"#,
        r#"<text font-size="10" fill="url(#g)"><textPath path="M20 50 V200">ab</textPath></text>"#,
        r#"<rect width="99" height="99" clip-path="url(#c)"/>"#
    ))
    .1;
    let forms: Vec<&str> =
        pdf.split("/Subtype /Form").skip(1).map(|form| form.split("endobj").next().unwrap()).collect();
    assert!(forms.len() == 1 && forms[0].matches(" Tm\n").count() == 2, "{forms:?}");
    assert_eq!((pdf.matches("7 Tr\n").count(), pdf.matches(" Tm\n").count()), (1, 5));
}

#[test]
fn text_paths_read_a_path_once() {
    let path = format!(r#"<path id="p" fill="none" d="M0 0{}"/>"#, " c1 1 2 2 3 0".repeat(50000));
    let text = r##"<text font-size="3"><textPath href="#p" startOffset="50%">ab</textPath></text>"##;
    let start = Instant::now();
    let image = image_of(&(path + &text.repeat(2000)));
    let curve = |i: usize| image.paths[i].text.as_ref().unwrap().borrow().runs[0].curve.clone().unwrap();
    assert!(Rc::ptr_eq(&curve(1).curve, &curve(1999).curve));
    assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed()); // Unoptimized
}

#[test]
fn what_filters_and_texts_on_a_path_cost() {
    let cost = |svg: &str| svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 1_000_000);
    let blur = |steps: usize, elements: &str| {
        cost(&format!(r#"<filter id="f">{}</filter>{elements}"#, "<feGaussianBlur/>".repeat(steps)))
    };
    let path = |filter: &str| format!(r#"<path {filter} d="M0 0 9 9 0 9z"/>"#);
    let plain = blur(1, &path(""));
    // A form, a step that blurs, and the numbers and the closing of the path
    // again
    assert_eq!(blur(1, &path(r#"filter="url(#f)""#)) - plain, 20 + 101 + 8);
    assert_eq!(blur(2, &path(r#"filter="url(#f)""#)) - blur(2, &path("")), 20 + 202 + 8);
    assert_eq!(blur(1, &path(r#"style="filter: blur(2px) opacity(.5)""#)) - blur(1, &path("style=\"\"")), 20 + 102 + 8);
    for none in ["none", "url(#no)", "url(#g)"] {
        assert_eq!(blur(1, &path(&format!(r#"filter="{none}""#))), plain, "{none}");
    }
    // Of a group, what is in it
    let group = |filter: &str| blur(1, &format!("<g {filter}>{}<text>abcd</text></g>", path("").repeat(3)));
    assert_eq!(group(r#"filter="url(#f)""#) - group(""), 20 + 101 + 3 * 8 + 4);
    // The letters on a path, a matrix each, and the numbers of its own path
    assert_eq!(cost("<text><textPath>abcd</textPath></text>"), 60 + 8);
    assert_eq!(cost(r#"<text><textPath path="M0 0 9 9">a<tspan>b</tspan></textPath></text>"#), 80 + 4 + 4);
}

#[test]
fn what_letters_placed_one_by_one_and_lines_cost() {
    let cost = |svg: &str| svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 1_000_000);
    let text = |attributes: &str| cost(&format!("<text {attributes}>abcdefgh</text>"));
    let plain = text("");
    // A matrix for each letter
    for placed in [
        r#"rotate="5""#, r#"rotate="0 5""#, r#"letter-spacing="1""#, r#"letter-spacing="-.1em""#,
        r#"style="letter-spacing:2px""#, r#"word-spacing="1""#, r#"textLength="40""#, r#"x="1 2 3 4 5 6 7 8 9 10""#,
        r#"dy="0,1,0,1,0,1,0,1""#,
    ] {
        assert_eq!(text(placed) - plain, 8 * 2, "{placed}");
    }
    // For those that a list places
    assert_eq!(text(r#"x="1 2 3" dx="1 2 3 4 5""#) - plain, 5 * 2);
    for none in
        [r#"rotate="0""#, r#"letter-spacing="0""#, r#"letter-spacing="normal""#, r#"word-spacing="0em""#, r#"x="12""#]
    {
        assert_eq!(text(none), plain, "{none}");
    }
    // Of the elements around it, unless it has its own
    let inner = |group: &str, own: &str| cost(&format!("<g {group}><text><tspan {own}>abcdefgh</tspan></text></g>"));
    let plain_inner = inner("", "");
    assert_eq!(inner(r#"letter-spacing="1""#, "") - plain_inner, 8 * 2);
    assert_eq!(inner(r#"letter-spacing="1""#, r#"letter-spacing="0""#), plain_inner);
    let rule = r#"<style>g{word-spacing:1px}</style>"#;
    let ruled = |group: &str| cost(&format!("{rule}<{group}><text>abcdefgh</text></{group}>"));
    assert_eq!(ruled("g") - ruled("a"), 8 * 2);
    let around = |attributes: &str| cost(&format!("<text {attributes}><tspan>abcdefgh</tspan></text>"));
    for placed in [r#"rotate="5""#, r#"textLength="40""#, r#"y="1 2 3 4 5 6 7 8""#] {
        assert_eq!(around(placed) - around(""), 8 * 2, "{placed}");
    }
    // The lines of a run, and of each letter placed by itself
    let lines = r#"text-decoration="underline overline line-through""#;
    assert_eq!(text(r#"text-decoration="underline""#) - plain, 9);
    assert_eq!(text(r#"text-decoration="none""#), plain);
    assert_eq!(text(lines) - plain, 3 * 9);
    assert_eq!(text(&format!(r#"{lines} rotate="5""#)) - plain, 8 * 2 + 3 * (8 + 9));
    // Those of the elements around it are drawn too
    assert_eq!(inner(lines, r#"text-decoration="underline""#) - plain_inner, 4 * 9);
    // 250 KB of such letters are past the limit of a document
    let letters = "abcdefgh ".repeat(27_000);
    for attributes in [r#"rotate="5""#, r#"letter-spacing="1""#, r#"textLength="400""#] {
        let svg = format!("<svg><text {attributes}>{letters}</text></svg>");
        assert_eq!(svg_cost(svg.as_bytes(), 15_000), 15_001, "{attributes}");
    }
}

#[test]
fn what_the_steps_that_work_on_pixels_cost() {
    let cost = |step: &str| {
        svg_cost(
            format!(r#"<svg><filter id="f">{step}</filter><path filter="url(#f)" d="M0 0 9 9"/></svg>"#).as_bytes(),
            1_000_000,
        )
    };
    // Beside a step that only moves the picture
    let step = |step: &str| cost(step) - cost("<feOffset/>");
    let blur = step("<feGaussianBlur/>");
    assert_eq!(blur, 100);
    for name in ["feMorphology", "feDisplacementMap"] {
        assert_eq!(step(&format!("<{name}/>")), 150, "{name}");
    }
    for name in ["feDiffuseLighting", "feSpecularLighting"] {
        // The light in it is an element
        assert_eq!(step(&format!("<{name}><feDistantLight/></{name}>")), 150 + 20, "{name}");
    }
    // By its octaves, of which 9 are drawn
    let noise = |octaves: &str| step(&format!(r#"<feTurbulence numOctaves="{octaves}"/>"#));
    assert_eq!(step("<feTurbulence/>"), 225);
    assert_eq!(["1", "2", "9", "99", "1e9", "-1", "x"].map(noise), [225, 250, 425, 425, 425, 225, 225]);
    // By its kernel
    let convolve = |order: usize| {
        step(&format!(r#"<feConvolveMatrix order="{order}" kernelMatrix="{}"/>"#, "1 ".repeat(order * order)))
    };
    assert_eq!([1, 3, 5, 15, 32].map(convolve), [104, 136, 200, 1000, 1400]);
}

/// Each way of drawing an SVG again and again draws what is blurred once for
/// each scale, not once for each drawing
#[test]
fn a_document_that_shows_an_image_again_blurs_it_once() {
    let svg = format!(
        r#"<svg width="100" height="100">{SHADOW}<rect x="20" y="20" width="60" height="40" filter="url(#f)"/></svg>"#
    );
    // The numbers of the pictures, a picture and its soft mask each
    let pictures = |pieces: Result<crate::pdf::Pieces, String>| {
        String::from_utf8_lossy(&joined(pieces.unwrap())).matches("/Subtype /Image").count() / 2
    };
    let fonts = |name: &str| -> Result<std::sync::Arc<[u8]>, String> {
        let path = format!("{}/fonts/{}/{name}.otf", env!("CARGO_MANIFEST_DIR"), name.split('-').next().unwrap());
        std::fs::read(path).map(Into::into).map_err(|error| error.to_string())
    };
    let base64 = |bytes: &[u8]| -> String {
        const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let digits = |three: &[u8; 3]| {
            let bits = three.iter().fold(0, |bits, &byte| bits << 8 | u32::from(byte));
            [18, 12, 6, 0].map(|shift| char::from(DIGITS[(bits >> shift & 63) as usize]))
        };
        bytes.as_chunks::<3>().0.iter().flat_map(digits).collect()
    };
    let options = || PdfOptions { compression: false, ..PdfOptions::default() };
    // A document of content
    let images = |widths: [i32; 2]| -> Vec<serde_json::Value> {
        (0..20).map(|i| serde_json::json!({"image": "logo", "alt": "A logo", "width": widths[i % 2]})).collect()
    };
    let content = |widths| {
        let doc = serde_json::json!({"title": "Logos", "language": "en", "content": images(widths)}).to_string();
        let (none, logo) = (HashMap::new(), HashMap::from([("logo".to_string(), svg.clone().into_bytes())]));
        pictures(crate::flow::write_json(doc.as_bytes(), &logo, &none, &fonts, &HashMap::new(), options()))
    };
    assert_eq!((content([50, 50]), content([50, 80])), (1, 2));
    // A placed document
    let padded = format!("{svg}{}", " ".repeat(3 - svg.len() % 3));
    let element = |i: i32| {
        let width = [60, 90][i as usize % 2];
        serde_json::json!({"id": "e", "type": "image", "x": 50, "y": 50, "width": width, "image": "logo",
            "altDescription": "A logo"})
    };
    let doc = serde_json::json!({
        "pages": [{"size": "letter.portrait", "elements": (0..20).map(element).collect::<Vec<_>>()}],
        "images": {"logo": {"data": base64(padded.as_bytes())}}
    });
    assert_eq!(pictures(crate::draw::write_document(&doc, "Logos", "en", &fonts, options())), 2);
    // The drawing calls
    let mut session =
        crate::draw_api::Session::new(&serde_json::json!({"title": "Logos", "language": "en"}), |_| None, None, None)
            .unwrap();
    let page = session.call(&serde_json::json!({"op": "page", "width": 612, "height": 792})).unwrap()["page"].clone();
    let id = session.add_svg(svg.as_bytes()).unwrap()["svg"].clone();
    for i in 0..20 {
        let call = serde_json::json!({"op": "svg", "page": page, "svg": id, "scale": 1 + i % 2,
            "altDescription": "A logo"});
        session.call(&call).unwrap();
    }
    assert_eq!(pictures(session.complete()), 2);
}
