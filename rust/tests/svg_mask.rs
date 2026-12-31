// The masks of SVGs, and the gradients of strokes and texts, which are drawn
// in forms of their own, as Go's svgmask_test.go checks them, with the same
// expected strings. The engine draws on pages it makes and has no PDF/A-1:
// Go's tests of PDF/A-1 check both of its compliances here, and Go's test of a
// page that was read, a form that names all it draws with. And what an SVG of
// them costs, as the limits count it.
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_cost::svg_cost;
use pdfjet::svg_image::SvgImage;
use std::sync::Arc;

fn new_pdf(compliance: Compliance) -> Pdf {
    let mut pdf = Pdf::new(PdfOptions {
        compression: false,
        compliance,
        create_date: Some("2026-01-01T00:00:00Z".into()),
        uuid: Some("00000000-0000-0000-0000-000000000000".into()),
        ..PdfOptions::default()
    });
    pdf.set_title("Masks");
    pdf
}

fn font() -> Arc<[u8]> {
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).unwrap().into()
}

/// The image drawn at 0, 0 on a Letter page: the page's content inside its
/// Figure, and the PDF, uncompressed
fn drawn(image: &SvgImage, compliance: Compliance) -> (String, String) {
    let mut pdf = new_pdf(compliance);
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let font = pdf.add_font(font()).unwrap();
    let mut p = pdf.page(page);
    draw_svg_on(&mut p, image, "A mask", "en", Some(font), None).unwrap();
    let buf = String::from_utf8_lossy(&p.page.buf).into_owned();
    let start = buf.find("BDC\n").map_or(0, |i| i + 4);
    let end = buf.rfind("EMC\n").unwrap_or(buf.len());
    let content = buf[start..end].to_string();
    let bytes = joined(pdf.complete().unwrap());
    (content, String::from_utf8_lossy(&bytes).into_owned())
}

/// drawn for an image of 100 by 100 with the content
fn mask_pdf(svg: &str) -> (String, String) {
    let image = SvgImage::new_with_text(&format!(r#"<svg width="100" height="100">{svg}</svg>"#)).unwrap();
    drawn(&image, Compliance::PdfUa1)
}

/// The streams of the forms of an uncompressed PDF, in turn
fn forms_of(pdf: &str) -> Vec<&str> {
    pdf.split("/Subtype /Form")
        .skip(1)
        .map(|part| {
            let from = part.find("stream\n").expect("a stream") + 7;
            &part[from..from + part[from..].find("\nendstream").expect("its end")]
        })
        .collect()
}

const STOPS: &str = r##"<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/>"##;
const FADE: &str =
    r##"<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff" stop-opacity="0"/>"##;
const MASK: &str = r#"<mask id="m"><rect width="60" height="60" fill="white"/></mask>"#;
const MASKED: &str = r#"<g mask="url(#m)"><rect width="50" height="50" fill="red"/><rect x="40" width="50" height="50" fill="blue"/></g>"#;

#[test]
fn a_mask_fades_its_element_as_one_group() {
    let (content, pdf) = mask_pdf(&format!("{MASK}{MASKED}"));
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert!(forms[0].contains("1 1 1 rg\n0 792 m\n60 792 l\n"), "forms {forms:?}");
    assert!(forms[1].contains("1 0 0 rg\n") && forms[1].contains("0 0 1 rg\n"), "forms {forms:?}");
    assert!(content.starts_with("q\n/SM") && !content.contains(" rg\n"), "content {content:?}");
    assert_eq!((content.matches(" gs\n").count(), content.matches(" Do\n").count()), (1, 1), "content {content:?}");
    assert_eq!(pdf.matches("/SMask << /Type /Mask /S /Luminosity /G ").count(), 1);
    assert_eq!(pdf.matches("/BBox [ 0 692 100 792 ] /Group << /S /Transparency /CS /DeviceRGB >>").count(), 2);
    // 10 percent around the bounding box, 90 by 50, is where the mask is
    assert!(forms[0].contains("-9 797 m\n99 797 l\n99 737 l\n-9 737 l\n"), "not cut to its region: {forms:?}");
}

#[test]
fn a_mask_of_type_alpha_fades_by_its_alpha() {
    for mask in [r#"<mask id="m" mask-type="alpha">"#, r#"<mask id="m" style="mask-type:alpha">"#] {
        let (_, pdf) = mask_pdf(&format!(r#"{mask}<rect width="60" height="60" fill-opacity="0.5"/></mask>{MASKED}"#));
        assert!(pdf.contains("/SMask << /Type /Mask /S /Alpha /G ") && pdf.contains("/ca 0.5"), "{mask}");
    }
}

#[test]
fn the_units_of_a_mask_place_its_content_and_its_region() {
    let (_, pdf) = mask_pdf(
        r#"<mask id="m" maskContentUnits="objectBoundingBox" maskUnits="userSpaceOnUse" x="20" y="20" width="30" height="30"><rect width="0.5" height="1" fill="white"/></mask><rect x="10" y="10" width="40" height="20" mask="url(#m)"/>"#,
    );
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert!(forms[0].contains("20 772 m\n50 772 l\n50 742 l\n20 742 l\n"), "forms {forms:?}");
    assert!(forms[0].contains("10 782 m\n30 782 l\n30 762 l\n10 762 l\n"), "forms {forms:?}");
}

#[test]
fn a_mask_inherits_from_the_elements_it_is_in_and_not_from_the_one_it_masks() {
    let (_, pdf) = mask_pdf(
        r#"<g fill="lime"><mask id="m" opacity="0.5" display="none" transform="scale(2)"><rect width="60" height="60"/></mask></g><g fill="red" mask="url(#m)"><rect width="50" height="50"/></g>"#,
    );
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert!(forms[0].contains("0 1 0 rg\n0 792 m\n60 792 l\n") && !pdf.contains("/ca 0.5"), "forms {forms:?}");
}

#[test]
fn a_mask_that_is_not_there_is_left_out_and_an_empty_one_hides_the_element() {
    for mask in ["", r#"<g id="m"/>"#] {
        let (content, pdf) = mask_pdf(&format!("{mask}{MASKED}"));
        assert!(content.contains("1 0 0 rg\n") && !pdf.contains("/SMask"), "{mask}: content {content:?}");
    }
    for mask in [r#"<mask id="m"/>"#, r#"<mask id="m" width="0"><rect width="9" height="9"/></mask>"#] {
        let (content, _) = mask_pdf(&format!("{mask}{MASKED}"));
        assert_eq!(content, "", "{mask}");
    }
    // A mask that masks what it draws with itself is drawn without
    let (content, _) =
        mask_pdf(&format!(r#"<mask id="m"><rect width="60" height="60" fill="white" mask="url(#m)"/></mask>{MASKED}"#));
    assert_eq!(content.matches(" Do\n").count(), 1, "content {content:?}");
}

#[test]
fn masks_are_nested() {
    let (content, pdf) = mask_pdf(
        r#"<mask id="n"><rect width="30" height="30" fill="white"/></mask><mask id="m"><rect width="60" height="60" fill="white" mask="url(#n)"/></mask><g mask="url(#m)"><rect width="50" height="50" fill="red" mask="url(#n)"/></g>"#,
    );
    let forms = forms_of(&pdf);
    // The mask n is one form in the region of the rect of 60 and one in that
    // of 50
    assert_eq!(forms.len(), 6);
    assert_eq!((forms.concat().matches(" gs\n").count(), content.matches(" gs\n").count()), (2, 1));
}

#[test]
fn an_image_drawn_twice_writes_its_forms_once() {
    let mut pdf = new_pdf(Compliance::PdfUa1);
    let image = SvgImage::new(&format!(r#"<svg width="100" height="100">{MASK}{MASKED}</svg>"#)).unwrap();
    for _ in 0..2 {
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "A mask", "en", None, None).unwrap();
    }
    let pdf = String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned();
    assert_eq!((forms_of(&pdf).len(), pdf.matches("/SMask").count()), (2, 1));
    assert_eq!(pdf.matches(" Do\n").count(), 2);
}

// Go's PDF/A-1 tests: both compliances of the engine allow transparency
#[test]
fn masks_and_fades_are_the_same_in_each_compliance() {
    let svg = format!(
        r#"<svg width="100" height="100">{MASK}{MASKED}<linearGradient id="g">{FADE}</linearGradient><path d="M10 10 L90 40" stroke="url(#g)"/></svg>"#
    );
    let image = SvgImage::new(&svg).unwrap();
    let (ua_content, ua) = drawn(&image, Compliance::PdfUa1);
    let (a_content, a) = drawn(&image, Compliance::PdfA3aUa1);
    assert_eq!(ua_content, a_content);
    assert_eq!(forms_of(&ua), forms_of(&a));
    assert_eq!(a.matches("/SMask").count(), 2);
}

#[test]
fn a_gradient_stroke_is_a_pattern_in_a_form() {
    let (content, pdf) = mask_pdf(&format!(
        r#"<linearGradient id="g">{STOPS}</linearGradient><path d="M10 10 L90 40" stroke="url(#g)" stroke-width="4" stroke-dasharray="6 2" stroke-linecap="round"/>"#
    ));
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 1);
    assert!(forms[0].contains("/Pattern CS\n/P1 SCN\n[6 2] 0 d\n1 J\n4 w\n10 782 m\n90 752 l\nS\n"), "forms {forms:?}");
    assert!(content.contains("/Fm") && !pdf.contains("/SMask"), "content {content:?}");
    assert!(pdf.contains(
        "/Pattern << /P1 << /Type /Pattern /PatternType 2 /Matrix [ 80 0 0 -30 10 782 ] /Shading << /ShadingType 2"
    ));
}

#[test]
fn a_gradient_fill_is_a_shading_and_a_gradient_stroke_a_form() {
    let (content, _) = mask_pdf(&format!(
        r##"<defs><linearGradient id="g">{STOPS}</linearGradient><radialGradient id="h" href="#g"/></defs><path d="M10 10 L90 40 L10 40 Z" fill="url(#g)"/><path d="M10 10 L90 40" fill="none" stroke="url('#h')"/>"##
    ));
    // The fill: the shading inside the triangle, its bounding box the space of
    // the gradient. The stroke: a form, whose pattern is the second gradient.
    let fill = "q\n10 782 m\n90 752 l\n10 752 l\nW\nn\n80 0 0 -30 10 782 cm\n/Sh1 sh\nQ\n";
    let stroke = content.split_once(fill).expect("the fill").1;
    assert!(stroke.starts_with("q\n/Fm") && content.contains(" Do\nQ\n"), "content {content:?}");
}

#[test]
fn a_gradient_stroke_fades_through_a_soft_mask() {
    let (_, pdf) = mask_pdf(&format!(
        r#"<linearGradient id="g">{FADE}</linearGradient><path d="M10 10 L90 40" stroke="url(#g)"/>"#
    ));
    assert_eq!((forms_of(&pdf).len(), pdf.matches("/SMask").count()), (2, 1));
    assert!(pdf.contains("/Group << /S /Transparency /CS /DeviceGray >>"));
}

#[test]
fn a_stroke_of_a_repeated_gradient_is_painted_to_its_miters() {
    // 100 wide, and the stroke 2 times 4 past it on both sides: 2 copies more
    let (_, pdf) = mask_pdf(&format!(
        r#"<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" x2="50" spreadMethod="repeat">{STOPS}</linearGradient><rect width="100" height="50" stroke="url(#g)" stroke-width="4"/>"#
    ));
    assert!(pdf.contains("/Coords [ -50 0 150 0 ]"), "the gradient ends inside the stroke");
}

#[test]
fn a_text_of_a_gradient_is_text_in_a_form() {
    let gradient = format!(r#"<linearGradient id="g">{STOPS}</linearGradient>"#);
    let (content, pdf) =
        mask_pdf(&format!(r#"{gradient}<text x="10" y="50" font-size="20" fill="url(#g)">Text</text>"#));
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 1);
    assert!(forms[0].contains("/Pattern cs\n/P1 scn\n") && forms[0].contains("BT\n"), "forms {forms:?}");
    assert!(!content.contains("BT\n") && pdf.contains("/Resources << /Font << /F"), "content {content:?}");
}

#[test]
fn a_gradient_on_the_stroke_of_a_text_is_drawn_in_its_shape() {
    let gradient = format!(r#"<linearGradient id="g">{STOPS}</linearGradient>"#);
    for (attributes, invisible, faded) in [
        (r#"fill="none""#, true, false), // Invisible, so that it is found and read
        (r#"fill="red""#, false, false), // Its fill is read
        (r#"fill="red" paint-order="stroke""#, false, false), // The stroke first
        (r#"fill="none" stroke-opacity="0.5""#, true, true), // Faded as one
    ] {
        let (content, pdf) = mask_pdf(&format!(
            r#"{gradient}<text x="10" y="50" font-size="20" stroke="url(#g)" stroke-width="2" {attributes}>Text</text>"#
        ));
        let forms = forms_of(&pdf);
        // The shape, the gradient, which is a form of its own, and the group of it
        assert_eq!(forms.len(), 3, "{attributes}: forms {forms:?}");
        assert!(forms[0].contains("0 0 0 RG\n2 w\nBT\n") && forms[0].contains("\n1 Tr\n"), "{attributes}: {forms:?}");
        assert!(forms[1].contains("/Pattern cs\n/P1 scn\n0 692 100 100 re\nf\n"), "{attributes}: forms {forms:?}");
        assert!(!forms.concat().contains("/Pattern CS"), "{attributes}: forms {forms:?}");
        assert!(!content.contains(" RG\n") && pdf.contains("/S /Alpha"), "{attributes}: content {content:?}");
        assert_eq!(content.matches("BT\n").count(), 1, "{attributes}: content {content:?}");
        assert_eq!(content.contains("3 Tr\n"), invisible, "{attributes}: content {content:?}");
        assert_eq!(content.contains("/GS1 gs\n"), faded, "{attributes}: content {content:?}");
        let first = content.find("/SM").unwrap() < content.find("BT\n").unwrap();
        assert_eq!(first, attributes.contains("paint-order"), "{attributes}: order {content:?}");
    }
    // A gradient of one color is that color
    let (content, pdf) = mask_pdf(
        r##"<linearGradient id="g"><stop stop-color="#0f0"/></linearGradient><text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>"##,
    );
    assert!(content.contains("0 1 0 RG\n") && forms_of(&pdf).is_empty(), "content {content:?}");
}

#[test]
fn a_fading_gradient_on_the_stroke_of_a_text_has_a_mask_of_its_own() {
    let (_, pdf) = mask_pdf(&format!(
        r#"<linearGradient id="g">{FADE}</linearGradient><text x="10" y="50" font-size="20" fill="none" stroke="url(#g)">Text</text>"#
    ));
    assert_eq!(forms_of(&pdf).len(), 4);
    assert_eq!((pdf.matches("/S /Alpha").count(), pdf.matches("/S /Luminosity").count()), (1, 1));
}

// Go's test of a page that was read, of the forms of a page the engine made
#[test]
fn a_form_names_all_it_draws_with() {
    let (_, pdf) = mask_pdf(&format!(
        r#"<linearGradient id="g">{FADE}</linearGradient><mask id="m"><text x="5" y="50" font-size="30" fill="url(#g)">Mask</text></mask><g mask="url(#m)"><rect width="100" height="100" fill="url(#g)"/><rect width="9" height="9" fill-opacity="0.5"/><path d="M10 10 L90 40" stroke="url(#g)"/></g>"#
    ));
    let mut forms = 0;
    for object in pdf.split("\nendobj\n").filter(|o| o.contains("/BBox [ ")) {
        forms += 1;
        let (dict, stream) = object.split_once("stream\n").unwrap();
        let dict: Vec<&str> = dict.split_whitespace().collect();
        for name in stream.split_whitespace().filter(|t| t.starts_with('/') && *t != "/Pattern") {
            assert!(dict.contains(&name), "no {name} in {dict:?}");
        }
        for (i, _) in dict.iter().enumerate().filter(|(_, t)| **t == "R") {
            assert!(pdf.contains(&format!("\n{} 0 obj\n", dict[i - 2])), "{} is not an object", dict[i - 2]);
        }
    }
    assert_eq!(forms, 6);
}

/// Each mask draws the next one ten times
fn masks_in_masks() -> String {
    let mut svg = String::from(r#"<svg width="10" height="10">"#);
    for i in 0..12 {
        let rect = format!(r#"<rect width="9" height="9" fill="white" mask="url(#m{})"/>"#, i + 1);
        svg += &format!(r#"<mask id="m{i}">{}</mask>"#, rect.repeat(10));
    }
    svg + r#"<rect width="9" height="9" mask="url(#m0)"/></svg>"#
}

#[test]
fn masks_within_masks_are_limited() {
    assert!(SvgImage::new(&masks_in_masks()).is_err());
}

#[test]
fn a_mask_costs_what_it_draws_for_each_element_it_masks() {
    let cost = |svg: &str| svg_cost(svg.as_bytes(), 1_000_000);
    let points = format!("M0 0{}", " L5 5".repeat(1000));
    let plain = |n: usize| format!(r#"<svg><mask id="m"><path d="{points}"/></mask>{}</svg>"#, "<rect/>".repeat(n));
    let masked = |n: usize| plain(n).replace("<rect/>", r#"<rect mask="url(#m)"/>"#);
    assert!(cost(&masked(3)) - cost(&plain(3)) > 3 * 2000);
    assert!(cost(&masked(4)) - cost(&masked(3)) > 2000);
    // What the mask inherits costs too: a marker of the element it is in
    let marked = format!(
        r##"<svg><marker id="k"><path d="{points}"/></marker><g marker="url(#k)"><mask id="m"><line/></mask></g><rect mask="url(#m)"/></svg>"##
    );
    assert!(cost(&marked) > 3 * 2000);
    // A path in elements with a mask, read again for the bounding box of each
    let nested = |n: usize| {
        format!(
            r#"<svg><mask id="m"/>{}<path d="{points}"/>{}</svg>"#,
            r#"<g mask="url(#m)">"#.repeat(n),
            "</g>".repeat(n)
        )
    };
    assert!(cost(&nested(9)) - cost(&nested(8)) > 2000);
    assert_eq!(svg_cost(masks_in_masks().as_bytes(), 10_000), 10_001);
    // And a stroke and a text of a gradient, but not a fill
    let gradient = |rest: &str| format!(r#"<svg><linearGradient id="g">{STOPS}</linearGradient>{rest}</svg>"#);
    let rect = cost(&gradient(r#"<g><rect fill="url(#g)"/></g>"#));
    assert_eq!(cost(&gradient(r#"<g stroke="url(#g)"><rect/></g>"#)), rect + 22);
    assert_eq!(cost(&gradient(r#"<g fill="url(#g)"><text>a</text></g>"#)), rect + 22);
    // Two forms more for the stroke of a text: its shape, and the group
    assert_eq!(cost(&gradient(r#"<g stroke="url(#g)"><text>a</text></g>"#)), rect + 62);
}

#[test]
fn a_copy_of_an_image_scaled_leaves_its_masks_as_they_are() {
    let svg = format!(
        r#"<svg width="100" height="100"><linearGradient id="g">{STOPS}</linearGradient>{MASK}<g mask="url(#m)"><rect width="50" height="50" stroke="url(#g)"/></g></svg>"#
    );
    let image = SvgImage::new(&svg).unwrap();
    let before = drawn(&image, Compliance::PdfUa1).1;
    let mut copy = image.deep_clone();
    copy.scale_by(2.0);
    let scaled = drawn(&copy, Compliance::PdfUa1).1;
    assert_eq!(before, drawn(&image, Compliance::PdfUa1).1);
    assert!(scaled.contains("/BBox [ 0 592 200 792 ]") && scaled.contains("/Matrix [ 100 0 0 -100 0 792 ]"));
    assert!(forms_of(&scaled)[0].contains("0 792 m\n120 792 l\n"));
}

#[test]
fn a_masked_group_is_drawn_in_the_language_of_the_pdf() {
    let svg = format!(
        r#"<svg width="100" height="100">{MASK}<g mask="url(#m)"><switch><rect systemLanguage="fr" width="7" height="7"/><rect width="8" height="8"/></switch></g></svg>"#
    );
    let (_, pdf) = drawn(&SvgImage::new(&svg).unwrap(), Compliance::PdfUa1);
    assert!(forms_of(&pdf)[1].contains("\n8 792 l\n") && !forms_of(&pdf)[1].contains("\n7 792 l\n"));
}

/// The SVG drawn, or refused, with no panic
fn try_to_draw(svg: &str, font: &Arc<[u8]>) {
    svg_cost(svg.as_bytes(), 10_000);
    let Ok(image) = SvgImage::new_with_text(svg) else { return };
    let mut pdf = new_pdf(Compliance::PdfUa1);
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let font = pdf.add_font(font.clone()).unwrap();
    let _ = draw_svg_on(&mut pdf.page(page), &image, "alt", "en", Some(font), None);
    let _ = pdf.complete();
}

#[test]
fn odd_masks_do_not_panic() {
    let font = font();
    for svg in [
        r##"<svg mask="url(#m)"><mask id="m" mask="url(#m)"><use href="#m"/></mask><rect width="1" height="1"/></svg>"##,
        r##"<svg><mask id="m"><g id="g" mask="url(#m)"><rect width="1" height="1"/></g></mask><use href="#g"/></svg>"##,
        r##"<svg><g id="g" mask="url(#m)"><mask id="m"><use href="#g"/></mask><rect width="1" height="1"/></g></svg>"##,
        r##"<svg width="1e38" height="1e38"><mask id="m" x="nan" width="1e308%"><rect width="1" height="1"/></mask><rect width="1e38" height="1e38" mask="url(#m)"/></svg>"##,
        r##"<svg width="9" height="9"><mask id="m" maskContentUnits="objectBoundingBox"><rect width="1" height="1"/></mask><g transform="scale(1e-300)"><rect width="1e38" height="5" mask="url(#m)"/></g><g transform="scale(0)" mask="url(#m)"><rect width="1" height="1"/></g></svg>"##,
        r##"<svg width="9" height="9"><mask id="m"><text>a</text></mask><clipPath id="c"><text>b</text></clipPath><g mask="url(#m)" clip-path="url(#c)"><text mask="url(#m)">c</text></g></svg>"##,
        r##"<svg width="9" height="9"><linearGradient id="g" spreadMethod="repeat"><stop/><stop offset="1" stop-color="red"/></linearGradient><path d="M0 0L1e38 1" stroke="url(#g)" stroke-width="1e38" stroke-miterlimit="1e9"/><text x="1e38" font-size="1e30" fill="url(#g)">a</text></svg>"##,
    ] {
        try_to_draw(svg, &font);
    }
}

/// Go's seed of its fuzz test: masks, of luminosity and of alpha, one in
/// another, their units and their regions, and gradients on a stroke and on a
/// text
const SEED: &str = r##"<svg width="100" height="100" viewBox="0 0 50 50"><linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue" stop-opacity="0.2"/></linearGradient><mask id="m" maskUnits="userSpaceOnUse" x="1" y="10%" width="40" height="40"><g mask="url(#n)"><rect width="50" height="50" fill="url(#g)"/></g></mask><mask id="n" mask-type="alpha" maskContentUnits="objectBoundingBox"><circle cx=".5" cy=".5" r=".4"/></mask><g mask="url(#m)" stroke="url(#g)" stroke-dasharray="3 1"><path d="M5 5 L40 9 L9 40 Z" mask="url(#n)"/><text x="5" y="30" fill="url(#g)">Text</text></g></svg>"##;

#[test]
fn cut_and_broken_masks_do_not_panic() {
    let font = font();
    try_to_draw(SEED, &font);
    for at in 0..SEED.len() {
        let dropped = format!("{}{}", &SEED[..at], &SEED[(at + 3).min(SEED.len())..]);
        try_to_draw(&dropped, &font);
    }
}

#[test]
fn the_texts_of_an_image_share_the_budget_of_its_gradients() {
    // About 430 copies a text, 60 texts: 26,000 with no budget
    let mut svg = String::from(
        r##"<svg width="500" height="100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="1" spreadMethod="reflect"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient>"##,
    );
    for i in 0..60 {
        svg += &format!(r##"<text x="{}" y="50" fill="url(#g)">a</text>"##, 400 + i);
    }
    let image = SvgImage::new_with_text(&(svg + "</svg>")).unwrap();
    let (_, pdf) = drawn(&image, Compliance::PdfUa1);
    let pieces = pdf.matches("/FunctionType 2 ").count();
    assert!((5000..=12000).contains(&pieces), "{pieces} pieces");
}
