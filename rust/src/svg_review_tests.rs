//! What the code review of 29 December 2026 found in the drawing of SVGs, as
//! Go's svgreview_test.go checks it, but for what is of PDF/A-1 and of pictures
//! added to a PDF that was read.

use crate::svg_features_tests::{draws, new_svg, sized};
use crate::svg_filter_tests::letters_of;
use crate::svg_image::parse_svg_transform;
use crate::svg_pixels_tests::{BLUE, NONE, pixel_is, pixels_of};

/// Each pair is drawn the same: what a browser draws for the first is plain in
/// the second
#[test]
fn the_same_is_drawn_for_the_same() {
    let rect = r#"<rect width="40" height="30"/>"#;
    let filled = r##"<rect width="40" height="30" fill="url(#g)"/>"##;
    let tiled = r##"<circle r="9"/></pattern><rect width="40" height="30" fill="url(#p)"/>"##;
    let marked = format!(r##"{rect}</marker><path d="M20 20H50" marker-end="url(#m)"/>"##);
    let stops = r#"<stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>"#;
    let faded = format!(r#"<g opacity=".5">{rect}</g>"#);
    let shape = r#"<rect x="20" y="20" width="10" height="10"/>"#;
    let to_origin = "transform-box:fill-box;transform-origin:0 0;transform";
    let symbol = format!(r#"<symbol id="s" style="{to_origin}:scale(2)">{shape}</symbol>"#);
    let use_symbol = r##"<use href="#s" width="50" height="50"/>"##;
    let turned = concat!(
        r#"style="transform-box:fill-box;transform-origin:center;transform:rotate(45deg)">"#,
        r#"<rect width="50%" height="10"/></g>"#
    );
    let half = format!(r#"<g id="h" {turned}"#);
    for (name, first, second) in [
        // A font is before the font-size that is after it
        (
            "font",
            r#"<text y="50" style="font:10px serif;font-size:30px">a</text>"#.to_string(),
            r#"<text y="50" font-family="serif" font-size="30">a</text>"#.to_string(),
        ),
        (
            "font last",
            r#"<text y="50" style="font-size:30px;font:10px serif">a</text>"#.into(),
            r#"<text y="50" font-family="serif" font-size="10">a</text>"#.into(),
        ),
        // A size that is no length leaves the attribute
        ("calc", r#"<rect width="40" height="30" style="width:calc(1px + 2px);height:none"/>"#.into(), rect.into()),
        ("negative", r#"<rect width="40" height="30" style="width:-4px"/>"#.into(), rect.into()),
        ("auto", r#"<rect width="40" height="30" rx="5" style="rx:auto"/>"#.into(), rect.into()),
        ("auto width", format!(r#"{rect}<rect width="40" height="30" style="width:auto"/>"#), rect.into()),
        ("em", r#"<rect width="4" height="30" font-size="10" style="width:4em"/>"#.into(), rect.into()),
        (
            "negative x",
            r#"<rect x="4" width="40" height="30" style="x:-9px"/>"#.into(),
            r#"<rect x="-9" width="40" height="30"/>"#.into(),
        ),
        // An svg element in another has those of its attributes
        (
            "nested",
            format!(r#"<svg x="5" width="40" height="30" style="x:20px;width:9px">{rect}</svg>"#),
            format!(r#"<svg x="5" width="40" height="30">{rect}</svg>"#),
        ),
        // What is not inherited is not taken from the element around it
        ("unset", r#"<g opacity=".5"><rect width="40" height="30" style="opacity:unset"/></g>"#.into(), faded.clone()),
        (
            "no variable",
            r#"<g opacity=".5"><rect width="40" height="30" style="opacity:var(--none)"/></g>"#.into(),
            faded,
        ),
        (
            "inherit",
            r#"<g opacity=".5"><rect width="40" height="30" style="opacity:inherit"/></g>"#.into(),
            r#"<g opacity=".5"><rect width="40" height="30" opacity=".5"/></g>"#.into(),
        ),
        (
            "unset fill",
            r#"<g fill="red"><rect width="40" height="30" fill="lime" style="fill:unset"/></g>"#.into(),
            format!(r#"<g fill="red">{rect}</g>"#),
        ),
        // Lengths in the font size
        (
            "pattern",
            format!(r#"<pattern id="p" font-size="10" width="2em" height="4ex" patternUnits="userSpaceOnUse">{tiled}"#),
            format!(r#"<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse">{tiled}"#),
        ),
        (
            "gradient",
            format!(r#"<linearGradient id="g" font-size="10" x2="3em" gradientUnits="userSpaceOnUse">{stops}{filled}"#),
            format!(r#"<linearGradient id="g" x2="30" gradientUnits="userSpaceOnUse">{stops}{filled}"#),
        ),
        (
            "marker",
            format!(r#"<marker id="m" font-size="10" markerWidth="2em" markerHeight="1em" refX=".5em">{marked}"#),
            format!(r#"<marker id="m" markerWidth="20" markerHeight="10" refX="5">{marked}"#),
        ),
        // The variables of a stop
        (
            "stop-opacity",
            format!(
                "{}{filled}",
                concat!(
                    r#"<g style="--o:.2"><linearGradient id="g"><stop stop-color="red" "#,
                    r#"style="stop-opacity:var(--o)"/></linearGradient></g>"#
                )
            ),
            format!(r#"<linearGradient id="g"><stop stop-color="red" stop-opacity=".2"/></linearGradient>{filled}"#),
        ),
        // The fill-box of a group and a use is that of what is in it
        (
            "fill-box",
            format!(
                concat!(
                    r#"<g style="transform-box:fill-box;transform-origin:center;transform:scale(2)">{0}"#,
                    r#"<g transform="translate(20 20)">{0}</g></g>"#
                ),
                shape
            ),
            format!(
                concat!(
                    r#"<g transform="translate(35 35) scale(2) translate(-35 -35)">{0}"#,
                    r#"<g transform="translate(20 20)">{0}</g></g>"#
                ),
                shape
            ),
        ),
        (
            "fill-box use",
            format!(
                r##"<defs>{}</defs><use href="#r" x="10" style="{to_origin}:scale(2)"/>"##,
                shape.replace("<rect", r#"<rect id="r""#)
            ),
            r#"<g transform="translate(30 20) scale(2)"><rect width="10" height="10"/></g>"#.into(),
        ),
        ("fill-box symbol", format!("{symbol}{use_symbol}"), format!("<defs>{symbol}</defs>{use_symbol}")),
        (
            "fill-box in two viewports",
            format!(r##"{half}<svg width="40" height="40"><use href="#h"/></svg>"##),
            format!(r#"{half}<svg width="40" height="40"><g {turned}</svg>"#),
        ),
        (
            "fill-box around",
            format!(r#"<g style="{to_origin}:scale(2)"><g style="{to_origin}:scale(3)">{shape}</g></g>"#),
            r#"<g transform="translate(20 20) scale(6)"><rect width="10" height="10"/></g>"#.into(),
        ),
    ] {
        let (got, want) = (draws(&sized(&first)).0, draws(&sized(&second)).0);
        assert!(got == want && got.contains('\n'), "{name}: {got}\nnot {want}");
    }
}

#[test]
fn the_size_of_the_root_in_its_style() {
    for (attributes, w, h) in [
        (r#"width="80" height="40" style="width:100%;height:auto""#, 80.0, 40.0),
        (r#"width="80" height="40" style="width:calc(1px);height:9vh""#, 80.0, 40.0),
        (r#"width="80" height="40" style="width:20px;height:2em;font-size:10px""#, 20.0, 20.0),
        (r#"width="2em" height="1ex""#, 32.0, 8.0),
        (r#"width="10vw" height="5vw" viewBox="0 0 100 50""#, 100.0, 50.0),
    ] {
        let image = new_svg(&format!(r#"<svg {attributes}><rect width="9" height="9"/></svg>"#));
        assert_eq!((image.get_width(), image.get_height()), (w, h), "{attributes}");
    }
}

#[test]
fn the_region_of_a_filter_in_the_font_size() {
    let rect = r#"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"#;
    let place = r#"x="6em" y="6em" width="2em" height="1em""#;
    let flood = r#"color-interpolation-filters="sRGB"><feFlood flood-color="blue" "#;
    for filter in [
        format!(r#"<filter id="f" font-size="10" {flood}{place}/></filter>"#),
        format!(r#"<filter id="f" font-size="10" filterUnits="userSpaceOnUse" {place} {flood}/><feTile/></filter>"#),
    ] {
        let at = pixels_of(&format!("{filter}{rect}"));
        pixel_is(&filter, at(75.0, 65.0), BLUE);
        pixel_is(&filter, at(85.0, 65.0), NONE);
        pixel_is(&filter, at(75.0, 75.0), NONE);
    }
}

#[test]
fn the_variables_of_a_flood() {
    let at = pixels_of(concat!(
        r#"<g style="--o:.2"><filter id="f" color-interpolation-filters="sRGB">"#,
        r#"<feFlood flood-color="blue" style="flood-opacity:var(--o)"/><feTile/></filter></g>"#,
        r#"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"#
    ));
    pixel_is("flood", at(75.0, 65.0), [0, 0, 255, 51]);
}

#[test]
fn the_bias_of_a_convolution() {
    // The bias is of what is there: none is added around the shape
    let at = pixels_of(concat!(
        r#"<filter id="f" color-interpolation-filters="sRGB"><feConvolveMatrix order="1" kernelMatrix="0" "#,
        r#"divisor="1" bias=".5"/></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" fill-opacity=".4" filter="url(#f)"/>"#
    ));
    let alpha = at(75.0, 65.0)[3];
    assert!((48..=54).contains(&alpha), "{alpha}");
    pixel_is("around", at(47.0, 47.0), NONE);
}

#[test]
fn a_text_length_around_another() {
    for adjust in ["", r#" lengthAdjust="spacingAndGlyphs""#] {
        let one = r#"<tspan textLength="30">At</tspan>"#;
        for content in [
            format!("AV{one}o"),
            format!("{one}o"),
            format!("AV{one}"),
            one.to_string(),
            format!(r#"A<tspan textLength="60">V{one}o</tspan>x"#),
            "A<tspan>V</tspan>t".to_string(),
        ] {
            // One thing has no space to spread
            let want = if adjust.is_empty() && content == one { 30.0 } else { 120.0 };
            let end = "<tspan>|</tspan></text>";
            let letters = letters_of(&format!(
                r#"<text y="50" font-size="20"><tspan textLength="120"{adjust}>{content}</tspan>{end}"#
            ));
            let got = letters["|"].x;
            assert!((got - want).abs() <= 0.02, "{content}{adjust}: {got}");
        }
    }
}

#[test]
fn the_root_of_a_file_in_an_image() {
    let content = draws(&sized(concat!(
        r#"<image width="50" height="50" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' "#,
        r#"width='100' height='100' style='background:red;transform:scale(.5)'%3E%3Crect width='100' height='100' "#,
        r#"fill='blue'/%3E%3C/svg%3E"/>"#
    )))
    .0;
    let (background, shape) = (content.find("1 0 0 rg\n").unwrap(), content.find("0 0 1 rg\n").unwrap());
    assert!(background < shape && content[shape..].contains("12.5 779.5 m\n37.5 779.5 l\n"), "{content}");
}

#[test]
fn fill_boxes_in_each_other_are_measured_once() {
    let group = r#"<g style="transform-box:fill-box;transform-origin:center;transform:scale(.99)">"#;
    let content = format!(r#"{}<rect width="50" height="50"/>{}"#, group.repeat(40), "</g>".repeat(40));
    new_svg(&sized(&content));
}

#[test]
fn sines_are_steady() {
    assert_eq!(parse_svg_transform("rotate(90)", None), Some([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]));
    let flat = parse_svg_transform("matrix(1 1.8 0 0 0 0) rotate(10)", None).unwrap();
    assert_eq!((flat[0], flat[2]), (0.98480775301221, -0.17364817766693));
}
