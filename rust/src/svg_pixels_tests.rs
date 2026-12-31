//! The filters that are drawn as pixels, as Go's svgpixels_test.go checks them,
//! but for those of PDF/A-1.

use crate::pdf::{Pdf, PdfOptions};
use crate::svg::draw_svg_on;
use crate::svg_filter_tests::{alpha_at, drawn, filter_parts, picture};
use crate::svg_image::SvgImage;
use std::time::Instant;

/// The pixels of the picture that the filter of the element draws, their red,
/// green, blue and alpha
#[track_caller]
pub(crate) fn pixels_of(svg: &str) -> impl Fn(f64, f64) -> [i32; 4] + use<> {
    let parts = filter_parts(svg);
    assert!(parts.len() == 1 && parts[0].picture.is_some(), "{svg:.200}: {parts:?}");
    move |x, y| {
        let (alpha, [red, green, blue]) = alpha_at(picture(&parts[0]), x, y);
        [red, green, blue, alpha]
    }
}

#[track_caller]
pub(crate) fn pixel_is(name: &str, got: [i32; 4], want: [i32; 4]) {
    let near = got.iter().zip(want).all(|(got, want)| (got - want).abs() <= 3);
    assert!(near || got[3] == 0 && want[3] == 0, "{name}: {got:?}, not {want:?}");
}

pub(crate) const NONE: [i32; 4] = [0; 4];
const RED: [i32; 4] = [255, 0, 0, 255];
const LIME: [i32; 4] = [0, 255, 0, 255];
pub(crate) const BLUE: [i32; 4] = [0, 0, 255, 255];
const ORANGE: [i32; 4] = [255, 128, 0, 255];
const BLACK: [i32; 4] = [0, 0, 0, 255];
/// The start of a filter whose steps are in sRGB
const SRGB: &str = r#"<filter id="f" color-interpolation-filters="sRGB">"#;
/// A step that changes nothing, and is drawn as pixels
const SAME: &str = r#"<feConvolveMatrix kernelMatrix="0 0 0 0 1 0 0 0 0"/>"#;

#[test]
fn the_steps_of_a_filter() {
    let flood = r#"<feFlood flood-color="blue" x="60" y="60" width="10" height="10"/>"#;
    let tile = concat!(
        r#"<feFlood flood-color="blue" x="60" y="60" width="4" height="4"/>"#,
        r#"<feOffset x="60" y="60" width="10" height="10"/><feTile/>"#
    );
    let table = r#"<feComponentTransfer><feFuncA type="table" tableValues="1 0.5"/></feComponentTransfer>"#;
    let spot = concat!(
        r#"<feDiffuseLighting><feSpotLight x="80" y="70" z="50" pointsAtX="80" pointsAtY="70" "#,
        r#"limitingConeAngle="10"/></feDiffuseLighting>"#
    );
    let displaced = concat!(
        r#"<feFlood flood-color="red" result="a"/><feDisplacementMap in="SourceGraphic" in2="a" scale="20" "#,
        r#"xChannelSelector="R" yChannelSelector="A"/>"#
    );
    for (steps, x, y, want) in [
        // A flood in its subregion, given in the units of the filter
        (flood, 65.0, 65.0, BLUE),
        (flood, 75.0, 65.0, NONE),
        (
            concat!(
                r#"<feFlood flood-color="blue" x="60" y="60" width="0" height="10"/>"#,
                r#"<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>"#
            ),
            65.0,
            65.0,
            ORANGE,
        ),
        // The tile repeats what is in the subregion of its input
        (tile, 82.0, 82.0, BLUE),
        (tile, 87.0, 87.0, NONE),
        // The luminance of the color becomes the alpha
        (r#"<feColorMatrix type="luminanceToAlpha"/>"#, 80.0, 70.0, [0, 0, 0, 146]),
        (table, 80.0, 70.0, [255, 128, 0, 128]),
        (table, 47.0, 70.0, BLACK),
        // The light of a flat surface is that of its angle
        (
            r#"<feDiffuseLighting lighting-color="white"><feDistantLight elevation="30"/></feDiffuseLighting>"#,
            80.0,
            70.0,
            [128, 128, 128, 255],
        ),
        (
            r#"<feSpecularLighting lighting-color="lime"><feDistantLight elevation="90"/></feSpecularLighting>"#,
            80.0,
            70.0,
            LIME,
        ),
        (spot, 80.0, 70.0, [255; 4]),
        (spot, 100.0, 70.0, BLACK),
        // The kernel moves the element by its one number
        (r#"<feConvolveMatrix order="3" kernelMatrix="0 0 0 0 0 1 0 0 0"/>"#, 110.4, 70.0, ORANGE),
        (
            r#"<feConvolveMatrix order="1" kernelMatrix="1" divisor="2" preserveAlpha="true"/>"#,
            80.0,
            70.0,
            [128, 64, 0, 255],
        ),
        // A displacement by a color that is the same everywhere is an offset
        (displaced, 47.0, 47.0, ORANGE),
        (displaced, 105.0, 85.0, NONE),
        (
            concat!(
                r#"<feFlood flood-color="blue" result="a"/>"#,
                r#"<feComposite in="SourceGraphic" in2="a" operator="lighter"/>"#
            ),
            80.0,
            70.0,
            [255, 128, 255, 255],
        ),
    ] {
        let rect = r##"<rect x="50" y="50" width="60" height="40" fill="#ff8000" filter="url(#f)"/>"##;
        pixel_is(steps, pixels_of(&format!("{SRGB}{steps}</filter>{rect}"))(x, y), want);
    }
}

#[test]
fn a_filter_in_linear_rgb() {
    let at = pixels_of(concat!(
        r#"<filter id="f"><feFlood flood-color="white" flood-opacity=".5"/><feBlend in2="SourceGraphic"/></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" fill="black" filter="url(#f)"/>"#
    ));
    pixel_is("white over black", at(80.0, 70.0), [188, 188, 188, 255]);
}

const RECT: &str = r#"<rect x="50" y="50" width="60" height="40" filter="url(#f)"/>"#;

#[test]
fn an_image_of_a_filter() {
    let at = pixels_of(&format!(
        r##"<defs><circle id="c" cx="10" cy="10" r="5" fill="red"/></defs><filter id="f"><feImage href="#c" x="60" y="60"/></filter>{RECT}"##
    ));
    pixel_is("element", at(70.0, 70.0), RED);
    pixel_is("beside", at(63.0, 63.0), NONE);
    // An element of a gradient of its bounding box
    let at = pixels_of(&format!(
        r##"<linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="red" stop-opacity=".5"/></linearGradient><defs><rect id="c" width="30" height="30" fill="url(#g)"/></defs><filter id="f"><feImage href="#c" x="60" y="60"/></filter>{RECT}"##
    ));
    pixel_is("gradient", at(61.0, 70.0), [255, 0, 0, 252]);
    // One that names the element that has the filter does not end in a circle
    drawn(&format!(r##"<filter id="f"><feImage href="#r"/></filter><g id="r">{RECT}</g>"##));
}

#[test]
fn turbulence() {
    let noise = |attributes: &str| {
        pixels_of(&format!(
            r#"<filter id="f" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feTurbulence {attributes}/></filter>{RECT}"#
        ))
    };
    let at = noise(r#"baseFrequency=".05" type="fractalNoise""#);
    let again = noise(r#"baseFrequency=".05" type="fractalNoise""#);
    let other = noise(r#"baseFrequency=".05" type="fractalNoise" seed="4""#);
    let places = || (0..8).map(|k| 52.0 + 7.0 * f64::from(k));
    assert!(places().all(|x| at(x, 63.0) == again(x, 63.0)), "not the same noise each time");
    assert!(places().any(|x| at(x, 63.0) != other(x, 63.0)), "the seed changes nothing");
    // The points of the lattice are 0, which a fractalNoise takes to the middle
    pixel_is("lattice", at(60.0, 60.0), [128; 4]);
}

#[test]
fn a_pattern() {
    let at = pixels_of(concat!(
        r#"<pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><rect width="10" height="20" "#,
        r#"fill="red"/></pattern><filter id="f"><feConvolveMatrix order="1" kernelMatrix="1"/></filter>"#,
        r#"<rect x="40" y="40" width="80" height="40" fill="url(#p)" filter="url(#f)"/>"#
    ));
    pixel_is("stripe", at(65.0, 60.0), RED);
    pixel_is("between", at(75.0, 60.0), NONE);
}

#[test]
fn filters_in_a_list() {
    let at = pixels_of(concat!(
        r#"<filter id="a" x="0" y="0" width="1" height="1"><feFlood flood-color="red"/></filter>"#,
        r#"<filter id="b" x="0" y="0" width=".5" height="1"><feOffset/></filter>"#,
        r#"<rect x="50" y="50" width="60" height="40" filter="url(#a) url(#none) url(#b) opacity(.5)"/>"#
    ));
    pixel_is("in both", at(60.0, 70.0), [255, 0, 0, 128]);
    pixel_is("in one", at(100.0, 70.0), NONE);
    // A function that is an error undoes all of them
    let content = drawn(r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="opacity(.5) none(1)"/>"#).0;
    assert!(content.contains("1 0 0 rg\n") && !content.contains(" gs\n"), "{content}");
}

#[test]
fn a_filter_that_draws_nothing_hides_the_element() {
    for filter in [
        r#"<filter id="f"/>"#,
        r#"<filter id="f" width="0"><feOffset/></filter>"#,
        r#"<filter id="f"><feOffset/><feTurbulence numOctaves="0"/></filter>"#,
        r#"<filter id="f"><feDiffuseLighting/></filter>"#,
        r#"<filter id="f"><feConvolveMatrix order="3" kernelMatrix="1 1 1 1 1 1 1 1"/></filter>"#,
    ] {
        let rect = r#"<rect x="50" y="50" width="60" height="40" fill="red" filter="url(#f)"/>"#;
        let content = drawn(&format!("{filter}{rect}")).0;
        assert!(!content.contains(" rg\n") && !content.contains(" Do\n"), "{filter}: {content}");
    }
}

#[test]
fn a_filter_fills_a_region_with_nothing_in_it() {
    for element in
        [r#"<g filter="url(#f)"/>"#, r#"<rect x="5" y="5" width="9" height="9" fill="none" filter="url(#f)"/>"#]
    {
        let at = pixels_of(&format!(
            r#"<filter id="f" filterUnits="userSpaceOnUse" x="20" y="20" width="30" height="30"><feFlood flood-color="lime"/></filter>{element}"#
        ));
        pixel_is(element, at(30.0, 30.0), LIME);
    }
}

#[test]
fn what_a_filter_draws() {
    const GREEN: [i32; 4] = [0, 128, 0, 255];
    let same = format!("{SRGB}{SAME}</filter>");
    let green = r#"fill="green" filter="url(#f)""#;
    let inputs = r#"<feMergeNode in="SourceGraphic"/>"#.repeat(18);
    let file = concat!(
        "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10'%3E",
        "%3Crect width='5' height='10' fill='lime'/%3E%3C/svg%3E"
    );
    let srgb = r#"color-interpolation-filters="sRGB""#;
    for (name, svg, pixels) in [
        (
            "a blend mode",
            format!(
                r#"{same}<g filter="url(#f)"><rect x="50" y="50" width="60" height="40" fill="red"/><rect x="50" y="50" width="30" height="40" fill="blue" style="mix-blend-mode:screen"/></g>"#
            ),
            vec![(60.0, 70.0, [255, 0, 255, 255]), (100.0, 70.0, RED)],
        ),
        (
            "an uneven pen",
            format!(
                r#"{same}<g filter="url(#f)"><path transform="scale(4 1)" d="M10 80H30V20" fill="none" stroke="red" stroke-width="4"/></g>"#
            ),
            vec![(113.0, 60.0, RED), (127.0, 60.0, RED), (60.0, 81.0, RED), (60.0, 84.0, NONE)],
        ),
        (
            "two stops at the start",
            format!(
                r#"{same}<linearGradient id="g" x1=".5"><stop stop-color="blue"/><stop stop-color="red"/><stop offset="1" stop-color="red"/></linearGradient><rect x="50" y="50" width="60" height="40" fill="url(#g)" filter="url(#f)"/>"#
            ),
            vec![(60.0, 70.0, BLUE), (100.0, 70.0, RED)],
        ),
        (
            "a dash of no length",
            format!(
                r#"{same}<path d="M60 70H140V71" fill="none" stroke="red" stroke-width="10" stroke-linecap="round" stroke-dasharray="0 20" filter="url(#f)"/>"#
            ),
            vec![(60.0, 70.0, RED), (70.0, 70.0, NONE), (80.0, 70.0, RED)],
        ),
        (
            "a large cell of a pattern",
            format!(
                r#"{same}<pattern id="p" width="9000" height="9000" patternUnits="userSpaceOnUse"><rect x="60" y="60" width="1" height="20" fill="red"/></pattern><rect x="50" y="50" width="60" height="40" fill="url(#p)" filter="url(#f)"/>"#
            ),
            vec![(60.5, 70.0, RED), (61.5, 70.0, NONE), (59.5, 70.0, NONE)],
        ),
        (
            "more than 16 inputs",
            format!(
                r#"{SRGB}<feFlood flood-color="lime" result="g"/><feMerge>{inputs}<feMergeNode in="g"/></feMerge></filter>{RECT}"#
            ),
            vec![(70.0, 70.0, LIME)],
        ),
        (
            "BackgroundImage after a step",
            format!(
                r#"{SRGB}<feFlood flood-color="lime"/><feOffset dx="0" in="BackgroundImage"/>{SAME}</filter>{RECT}"#
            ),
            vec![(70.0, 70.0, LIME)],
        ),
        (
            "the box of a step without a width",
            format!(
                r#"{SRGB}<feFlood x="60" y="60" width="20" height="10" flood-color="lime"/><feOffset dx="0" x="65"/></filter>{RECT}"#
            ),
            vec![(70.0, 65.0, LIME), (62.0, 65.0, NONE), (70.0, 75.0, NONE)],
        ),
        (
            "an SVG file",
            format!(
                r#"<filter id="f" primitiveUnits="userSpaceOnUse" x="0" y="0" width="1" height="1" {srgb}><feImage preserveAspectRatio="none" href="{file}"/></filter>{RECT}"#
            ),
            vec![(60.0, 70.0, LIME), (100.0, 70.0, NONE)],
        ),
        (
            "the parts of a region outside it",
            format!(
                r#"<filter id="f" filterUnits="userSpaceOnUse" x="70" y="60" width="40" height="20" {srgb}><feGaussianBlur stdDeviation="4"/>{SAME}</filter><rect x="40" y="30" width="100" height="80" {green}/>"#
            ),
            vec![(71.0, 61.0, GREEN), (109.0, 79.0, GREEN)],
        ),
        (
            "a filter in a turned group",
            format!(
                r#"<filter id="f" x="-3" y="-3" width="7" height="7" {srgb}>{SAME}</filter><filter id="i" x="-1" y="-1" width="3" height="3" {srgb}><feMorphology operator="dilate" radius="20 0"/></filter><g filter="url(#f)"><rect x="90" y="-100" width="20" height="20" fill="red" transform="rotate(90)" filter="url(#i)"/></g>"#
            ),
            vec![(90.0, 75.0, RED), (90.0, 125.0, RED), (75.0, 100.0, NONE)],
        ),
        (
            "no units of a filter in a list",
            format!(
                r#"<filter id="f" x="0" y="0" width="1" height="1" primitiveUnits="objectBoundingBox" {srgb}><feFlood flood-color="lime" x="0" y="0" width=".5" height="1"/></filter>{RECT}"#
            ),
            vec![(60.0, 70.0, LIME), (100.0, 70.0, NONE)],
        ),
    ] {
        let at = pixels_of(&svg);
        for (x, y, want) in pixels {
            pixel_is(name, at(x, y), want);
        }
    }
    // A filter in a filter that draws outside its shapes
    filter_parts(&format!(
        r#"{same}<filter id="i" x="-1" y="-1" width="3" height="3" {srgb}><feOffset dx="50"/></filter><g filter="url(#f)"><g filter="url(#f)"><rect x="50" y="50" width="40" height="40" fill="red" filter="url(#i)"/></g></g>"#
    ));
}

#[test]
fn layers_are_mixed_as_one() {
    let shadow = r#"<filter id="f"><feDropShadow stdDeviation="0"/></filter>"#;
    for (name, svg) in [
        (
            "blurred layers",
            format!(
                r#"{SRGB}<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="SourceGraphic"/></feMerge><feGaussianBlur stdDeviation="5"/></filter>{RECT}"#
            ),
        ),
        (
            "a see-through element over its shadow",
            format!(r#"{shadow}<rect x="50" y="50" width="60" height="40" fill-opacity=".5" filter="url(#f)"/>"#),
        ),
    ] {
        let parts = filter_parts(&svg);
        assert!(parts.len() == 1 && parts[0].picture.is_some(), "{name}: {parts:?}");
    }
    let parts = filter_parts(&format!("{shadow}{RECT}"));
    assert!(parts.len() == 2 && parts[0].picture.is_none(), "an opaque one: {parts:?}");
}

#[test]
fn filters_that_are_too_much_end() {
    let (mut clips, mut open) = (String::new(), String::new());
    for i in 0..15 {
        clips += &format!(r#"<clipPath id="c{i}"><path d="M0 0h200v{}H0z"/></clipPath>"#, 140 + i);
        open += &format!(r##"<g clip-path="url(#c{i})">"##);
    }
    let gamma = r#"<feComponentTransfer><feFuncR type="gamma" exponent="2.1"/></feComponentTransfer>"#;
    for (name, svg) in [
        (
            "clip paths",
            format!(
                r#"<filter id="o">{SAME}</filter><filter id="i">{SAME}</filter>{clips}<g filter="url(#o)">{open}{}{}"#,
                r#"<rect width="200" height="150" filter="url(#i)"/>"#.repeat(60),
                "</g>".repeat(16)
            ),
        ),
        (
            "gammas",
            format!(
                r#"<filter id="f">{}</filter>{}"#,
                gamma.repeat(60),
                r#"<rect width="9" height="9" filter="url(#f)"/>"#.repeat(100)
            ),
        ),
        (
            "numbers that are none",
            concat!(
                r#"<filter id="f"><feConvolveMatrix kernelMatrix="1 1 1 1 1 1 1 1 1" divisor="1e-310"/></filter>"#,
                r#"<filter id="g"><feSpecularLighting specularExponent="-1e6"><feDistantLight/></feSpecularLighting>"#,
                r#"</filter><filter id="h"><feTurbulence baseFrequency="1e6" numOctaves="9"/></filter>"#,
                r#"<rect width="9" height="9" filter="url(#f)"/><rect width="9" height="9" filter="url(#g)"/>"#,
                r#"<rect width="9" height="9" filter="url(#h)"/>"#
            )
            .to_string(),
        ),
    ] {
        let image = SvgImage::new(&format!(r#"<svg width="200" height="150">{svg}</svg>"#)).unwrap();
        let mut pdf = Pdf::new(PdfOptions::default());
        pdf.set_title(name);
        let page = pdf.new_page(612.0, 792.0).unwrap();
        let start = Instant::now();
        draw_svg_on(&mut pdf.page(page), &image, name, "en", None, None).unwrap();
        if let Err(error) = pdf.complete() {
            assert!(error.contains("too many to draw"), "{name}: {error}");
        }
        assert!(start.elapsed().as_secs() < 90, "{name} took {:?}", start.elapsed()); // Unoptimized
    }
}
