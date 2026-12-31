//! The blend modes of the SVG images, as Go's svgblend_test.go checks them,
//! with the same expected trees. The engine has no PDF/A-1.

use crate::pdf::{Pdf, PdfOptions, joined};
use crate::svg::draw_svg_on;
use crate::svg_blend::BLEND_MODES;
use crate::svg_filter::Kind;
use crate::svg_filter_tests::{drawn, filter_parts};
use crate::svg_image::{SvgImage, SvgPath};
use std::time::Instant;

/// A picture of 2 by 1 pixels
const PICTURE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC";

/// An image of 100 by 100 with the content
fn image_of(svg: &str) -> SvgImage {
    SvgImage::new_with_text(&format!(r#"<svg width="100" height="100">{svg}</svg>"#)).unwrap()
}

/// What is drawn: a shape is s, a text t, a picture i, and a group what is in
/// it in parentheses, after ! when it is isolated, each after its blend mode
fn tree_of<P: std::ops::Deref<Target = SvgPath>>(paths: impl Iterator<Item = P>) -> String {
    let mut tree = String::new();
    for path in paths {
        if !path.blend.is_empty() {
            tree += &format!("{}:", path.blend);
        }
        if let Some(group) = &path.group {
            let isolated = if path.isolated { "!" } else { "" };
            tree += &format!("{isolated}({})", tree_of_shared(&group.paths));
        } else {
            tree.push(if path.text.is_some() {
                't'
            } else if path.picture.is_some() {
                'i'
            } else {
                's'
            });
        }
    }
    tree
}

fn tree_of_shared(paths: &[crate::svg_image::Clip]) -> String {
    paths.iter().map(|path| tree_of(std::iter::once(path.borrow()))).collect()
}

#[test]
fn an_element_is_blended_up_to_the_one_that_isolates_it() {
    const UNDER: &str = r##"<rect width="50" height="50" fill="#e08020"/>"##;
    const DEFS: &str = concat!(
        r#"<defs><clipPath id="c"><rect width="50" height="50"/></clipPath><mask id="m"><rect width="50" height="50" "#,
        r##"fill="#fff"/></mask><filter id="f"><feDropShadow/></filter><rect id="r" width="50" height="50" "##,
        r#"style="mix-blend-mode:multiply"/></defs>"#
    );
    // <b/> stands for a blended rectangle
    let blended = r##"<rect x="20" width="50" height="50" fill="#3080c0" style="mix-blend-mode:multiply"/>"##;
    let picture =
        format!(r#"<image width="9" height="9" style="mix-blend-mode:hue" href="data:image/png;base64,{PICTURE}"/>"#);
    let check = |svg: String, want: &str| {
        let image = image_of(&format!("{DEFS}{svg}"));
        assert_eq!(tree_of(image.paths.iter()), want, "{svg}");
    };
    for (svg, want) in [
        ("", "s"),
        ("<b/>", "!(sMultiply:s)"),
        ("<g><b/></g>", "!(sMultiply:s)"),
        (r#"<g transform="rotate(5)"><b/></g>"#, "!(sMultiply:s)"),
        (r#"<svg width="50" height="50"><b/></svg>"#, "!(sMultiply:s)"),
        (r##"<use href="#r"/>"##, "!(sMultiply:s)"),
        (r#"<g opacity=".5"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g clip-path="url(#c)"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g clip-path="url(#none)"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g mask="url(#m)"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g filter="url(#f)"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g filter="url(#f)" mask="url(#m)" opacity=".5"><b/></g>"#, "s!(!(Multiply:s))"),
        (r#"<g style="isolation:isolate"><b/></g>"#, "s!(Multiply:s)"),
        (r#"<g isolation="isolate"><b/></g>"#, "!(sMultiply:s)"),
        (r#"<g style="isolation:isolate"><circle r="9"/></g>"#, "ss"),
        (r#"<g style="mix-blend-mode:screen"><b/></g>"#, "!(sScreen:!(Multiply:s))"),
        (r#"<g style="mix-blend-mode:normal"><b/></g>"#, "!(sMultiply:s)"),
        (
            r#"<g style="isolation:isolate"><g opacity=".5" style="mix-blend-mode:screen"><b/></g></g>"#,
            "s!(Screen:!(Multiply:s))",
        ),
        // Nothing drawn is not blended
        (r#"<g style="mix-blend-mode:multiply"/>"#, "s"),
        (r#"<rect width="9" height="9" fill="none" style="mix-blend-mode:multiply"/>"#, "s"),
        // A shape of a fill and a stroke, two shapes and a text are blended as
        // one
        (r#"<rect width="9" height="9" stroke="red" style="mix-blend-mode:multiply"/>"#, "!(sMultiply:!(s))"),
        (r#"<g style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>"#, "!(sDarken:!(ss))"),
        (r#"<text y="9" style="mix-blend-mode:darken">a</text>"#, "!(sDarken:!(t))"),
        (r#"<g opacity=".5" style="mix-blend-mode:darken"><circle r="9"/><circle r="8"/></g>"#, "!(sDarken:(ss))"),
        (&picture, "!(sHue:i)"),
        // A property of CSS, no attribute, in any case, the last one that is
        // one, and not inherited
        (r#"<circle r="9" mix-blend-mode="multiply"/>"#, "ss"),
        (r#"<circle r="9" style="mix-blend-mode:MULTIPLY"/>"#, "!(sMultiply:s)"),
        (r#"<circle r="9" style="mix-blend-mode:multiply;mix-blend-mode:plus-lighter"/>"#, "!(sMultiply:s)"),
        (r#"<circle r="9" style="mix-blend-mode:plus-lighter"/>"#, "ss"),
        (r#"<style>.a{mix-blend-mode:color-dodge}</style><circle r="9" class="a"/>"#, "!(sColorDodge:s)"),
        (
            r#"<g style="mix-blend-mode:screen"><circle r="9" style="mix-blend-mode:inherit"/></g>"#,
            "!(sScreen:!(Screen:s))",
        ),
    ] {
        check(format!("{UNDER}{}", svg.replace("<b/>", blended)), want);
    }
}

#[test]
fn the_modes_are_those_of_the_pdf() {
    let mut names = 0;
    for (name, mode) in BLEND_MODES.iter().filter(|(_, mode)| !mode.is_empty()) {
        names += 1;
        let (content, pdf) = drawn(&format!(
            r#"<rect width="50" height="50" fill="red"/><circle r="30" style="mix-blend-mode:{name}"/>"#
        ));
        // The image is one isolated group, so nothing is blended with the page
        assert!(!content.contains(" gs\n"), "{name}: {content}");
        assert_eq!(pdf.matches(&format!("/BM /{mode} ")).count(), 1, "{name}");
        assert_eq!(pdf.matches("/Group << /S /Transparency /CS /DeviceRGB /I true >>").count(), 1, "{name}");
        assert!(name.replace('-', "").eq_ignore_ascii_case(mode), "{name} is {mode}");
    }
    assert_eq!(names, 15);
}

#[test]
fn an_image_without_blend_modes_has_no_group() {
    let (_, pdf) = drawn(r#"<g style="isolation:isolate;mix-blend-mode:normal"><circle r="30"/></g>"#);
    assert!(!pdf.contains("/Group") && !pdf.contains("/BM"), "{pdf}");
}

#[test]
fn what_a_tile_or_a_mask_blends_is_in_a_group_of_its_own() {
    const BLENDED: &str = r#"<rect width="9" height="9" fill="red"/><circle r="5" style="mix-blend-mode:screen"/>"#;
    let image = image_of(&format!(
        r#"<pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse">{BLENDED}</pattern><mask id="m">{BLENDED}</mask><rect width="50" height="50" fill="url(#p)"/><rect width="50" height="50" mask="url(#m)"/>"#
    ));
    assert_eq!(tree_of(image.paths.iter()), "s(s)");
    assert_eq!(tree_of_shared(&image.paths[0].pattern.as_ref().unwrap().tile.paths), "!(sScreen:s)");
    let mask = image.paths[1].group.as_ref().unwrap().mask.as_ref().unwrap();
    assert_eq!(tree_of_shared(mask), "!(sScreen:s)");
}

#[test]
fn a_marker_is_not_blended_but_what_is_in_it_is() {
    for (marker, want) in [
        (r#"<marker id="k" style="mix-blend-mode:screen"><circle r="5"/></marker>"#, "ss"),
        (r#"<marker id="k"><circle r="5" style="mix-blend-mode:screen"/></marker>"#, "!(sScreen:s)"),
    ] {
        let image = image_of(&format!(r#"{marker}<path d="M5 5L50 50" stroke="red" marker-end="url(#k)"/>"#));
        assert_eq!(tree_of(image.paths.iter()), want, "{marker}");
    }
}

#[test]
fn a_step_of_a_filter_blends_its_layers() {
    const FLOOD: &str = r##"<feFlood flood-color="#e08020" result="a"/>"##;
    const SHAPE: &str = r##"<rect x="20" y="20" width="60" height="60" fill="#3080c0" filter="url(#f)"/>"##;
    const MULTIPLY: &str = r#"<feBlend in="SourceGraphic" in2="a" mode="multiply"/>"#;
    let filter = |steps: &str| format!(r#"<filter id="f" color-interpolation-filters="sRGB">{steps}</filter>{SHAPE}"#);
    for (steps, want) in [
        (format!("{FLOOD}{MULTIPLY}"), &["", "Multiply"][..]),
        (format!(r#"{FLOOD}<feBlend in="SourceGraphic" in2="a"/>"#), &["", ""]),
        (format!(r#"{FLOOD}<feBlend in="a" in2="SourceGraphic" mode="soft-light"/>"#), &["", "SoftLight"]),
        // Nothing is under it
        (
            r#"<feFlood flood-opacity="0" result="a"/><feBlend in="SourceGraphic" in2="a" mode="overlay"/>"#
                .to_string(),
            &[""],
        ),
        // In one color, whatever was blended
        (format!(r#"{FLOOD}{MULTIPLY}<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/>"#), &["", ""]),
    ] {
        let modes: Vec<&str> = filter_parts(&filter(&steps)).iter().map(|part| part.blend).collect();
        assert_eq!(modes, want, "{steps}");
    }
    // With what the filter draws, not with what is under the element
    let (_, pdf) = drawn(&filter(&format!("{FLOOD}{MULTIPLY}")));
    assert_eq!(pdf.matches("/CS /DeviceRGB /I true >>").count(), 1);
    assert_eq!(pdf.matches("/BM /Multiply ").count(), 1);
}

#[test]
fn a_shadow_under_a_blended_element_is_not_cut_by_it() {
    // The shadow shows through the element that is multiplied with it
    let parts = filter_parts(concat!(
        r#"<filter id="f" color-interpolation-filters="sRGB">"#,
        r#"<feFlood flood-color="red" result="a"/><feComposite in="a" in2="SourceAlpha" "#,
        r#"operator="out" result="b"/><feBlend in="SourceGraphic" in2="b" mode="multiply"/></filter>"#,
        r#"<rect x="20" y="20" width="60" height="60" filter="url(#f)"/>"#
    ));
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert!(parts[0].cut == Some(Kind::Out) && parts[1].blend == "Multiply", "{parts:?}");
}

#[test]
fn deep_and_many_blend_modes_are_read_in_time() {
    const G: &str = r#"<g style="mix-blend-mode:multiply;isolation:isolate" opacity=".9">"#;
    let start = Instant::now();
    let screen = r#"<path d="M0 0L9 9 9 0" style="mix-blend-mode:screen"/>"#;
    for svg in [
        format!("{}{}{}", G.repeat(40), screen.repeat(20000), "</g>".repeat(40)),
        format!(r#"{G}<path d="M0 0L9 9 9 0"/><path d="M0 0L9 9"/></g>"#).repeat(20000),
    ] {
        let mut pdf = Pdf::new(PdfOptions::default());
        pdf.set_title("Blend modes");
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image_of(&svg), "Many", "en", None, None).unwrap();
        joined(pdf.complete().unwrap());
    }
    assert!(start.elapsed().as_secs() < 30, "took {:?}", start.elapsed()); // Unoptimized
}

/// Go's seed of its fuzz test: blend modes, in each other, in a mask, in a
/// pattern and in a filter
const SEED: &str = r##"<svg width="50" height="50"><style>.m{mix-blend-mode:multiply}.i{isolation:isolate}</style><filter id="f"><feFlood flood-color="red" result="a"/><feBlend in="SourceGraphic" in2="a" mode="screen"/></filter><pattern id="p" width=".5" height=".5"><circle r="9" class="m"/></pattern><mask id="k"><rect width="40" height="40" fill="#fff" class="m"/></mask><g class="m" filter="url(#f)" mask="url(#k)"><circle r="20" fill="url(#p)" class="m"/><g class="i" opacity=".5"><text y="20" class="m">a</text></g></g></svg>"##;

#[test]
fn cut_and_broken_blend_modes_do_not_panic() {
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let program: std::sync::Arc<[u8]> = std::fs::read(path).unwrap().into();
    // The PDF of an SVG that can be read, or None
    let draw = |svg: &str| {
        crate::svg_cost::svg_cost(svg.as_bytes(), 1_000_000);
        let image = SvgImage::new_with_text(svg).ok()?;
        let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
        pdf.set_title("Blend modes");
        let font = pdf.add_font(program.clone()).unwrap();
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "A blend", "en", Some(font), None).ok()?;
        Some(String::from_utf8_lossy(&joined(pdf.complete().ok()?)).into_owned())
    };
    assert!(draw(SEED).unwrap().contains("/BM /Multiply "));
    for at in 0..SEED.len() {
        draw(&format!("{}{}", &SEED[..at], &SEED[(at + 3).min(SEED.len())..]));
    }
}

#[test]
fn what_blend_modes_cost() {
    let cost = |svg: &str| crate::svg_cost::svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 1_000_000);
    // Two forms, of the element and of what isolates it
    let circle = |attributes: &str| cost(&format!(r#"<g><circle r="9" {attributes}/></g>"#));
    let plain = circle("");
    assert_eq!(circle(r#"style="mix-blend-mode:Multiply""#) - plain, 40);
    assert_eq!(circle(r#"style="mix-blend-mode:inherit""#) - plain, 40);
    for none in [
        r#"mix-blend-mode="multiply""#, r#"style="mix-blend-mode:normal""#, r#"style="mix-blend-mode:plus-lighter""#,
        r#"style="isolation:isolate""#,
    ] {
        assert_eq!(circle(none), plain, "{none}");
    }
}
