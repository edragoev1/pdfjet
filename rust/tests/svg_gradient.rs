// The gradients of SVGs drawn as PDF shadings, as Go's svggradient_test.go
// checks them, with the same expected strings: a linearGradient an axial
// shading and a radialGradient a radial one, their stops, units,
// transforms and spreads, a gradient of one color a fill of it, one shading
// for the shapes it fills alike, a fade through a soft mask, and the budget
// of shading pieces of an image. The engine draws on pages it makes and has
// no PDF/A-1: Go's tests of PDF/A-1 check both of its compliances here, and
// Go's tests of a page that was read, a shading and a fade on two pages.
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_gradient::bounds;
use pdfjet::svg_image::SvgImage;
use pdfjet::svg_path_data::{PathOp, new_path_op};

fn new_pdf(compliance: Compliance) -> Pdf {
    let options = PdfOptions {
        compression: false,
        compliance,
        create_date: Some("2026-01-01T00:00:00Z".into()),
        uuid: Some("00000000-0000-0000-0000-000000000000".into()),
        ..PdfOptions::default()
    };
    let mut pdf = Pdf::new(options);
    pdf.set_title("Gradients");
    pdf
}

/// The SVG drawn at 0, 0 on a Letter page: the page's content inside its
/// Figure, and the PDF, uncompressed
fn gradient_pdf(svg: &str, compliance: Compliance) -> (String, String) {
    let mut pdf = new_pdf(compliance);
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let mut image = SvgImage::new(svg).unwrap();
    image.set_location(0.0, 0.0);
    let mut p = pdf.page(page);
    draw_svg_on(&mut p, &image, "A gradient", "en", None, None).unwrap();
    let buf = String::from_utf8_lossy(&p.page.buf).into_owned();
    let start = buf.find("BDC\n").map_or(0, |i| i + 4);
    let end = buf.rfind("EMC\n").unwrap_or(buf.len());
    let content = buf[start..end].to_string();
    let bytes = joined(pdf.complete().unwrap());
    (content, String::from_utf8_lossy(&bytes).into_owned())
}

const STOPS: &str = r##"<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/>"##;

#[test]
fn a_linear_gradient_is_an_axial_shading_in_the_bounding_box() {
    let (content, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="200" height="100"><linearGradient id="g">{STOPS}</linearGradient><rect x="20" y="10" width="100" height="50" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert!(content.contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n"), "content {content:?}");
    let want = "/Shading <<\n/Sh1 << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [ 0 0 1 0 ] /Domain [ 0 1 ] \
        /Function << /FunctionType 3 /Domain [ 0 1 ] /Functions [ << /FunctionType 2 /Domain [ 0 1 ] \
        /C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >>\n>>";
    assert!(pdf.contains(want), "no shading {want:?}");
}

#[test]
fn a_radial_gradient_is_a_radial_shading_from_its_focal_point() {
    let (_, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="200" height="200"><radialGradient id="g" fx="0.25">{STOPS}</radialGradient><circle cx="100" cy="100" r="80" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert!(pdf.contains("/ShadingType 3 /ColorSpace /DeviceRGB /Coords [ 0.25 0.5 0 0.5 0.5 0.5 ]"));
}

#[test]
fn stops_of_one_offset_make_a_hard_edge_and_offsets_do_not_go_back() {
    let (_, pdf) = gradient_pdf(
        r##"<svg width="100" height="100"><linearGradient id="g"><stop offset="20%" stop-color="#ff0000"/><stop offset="0.5" stop-color="#00ff00"/><stop offset="0.3" stop-color="#0000ff"/><stop offset="1" stop-color="#000000"/></linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>"##,
        Compliance::PdfUa1,
    );
    // Red to 0.2, red to green, then blue from 0.5 (its 0.3 is the 0.5
    // before it) to black: four stops, a fifth at 0, and the empty piece
    // left out
    let want = "/Bounds [ 0.2 0.5 ] /Encode [ 0 1 0 1 0 1 ]";
    assert!(pdf.contains(want) && pdf.contains("/C0 [ 0 0 1 ] /C1 [ 0 0 0 ]"), "no {want:?}");
}

#[test]
fn user_space_units_and_the_gradient_transform_are_placed() {
    let (content, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="200" height="200"><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="50" x2="150" gradientTransform="translate(0 10)">{STOPS}</linearGradient><g transform="scale(2)"><rect width="50" height="50" fill="url(#g)"/></g></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert!(content.contains("2 0 0 -2 0 772 cm\n") && pdf.contains("/Coords [ 50 0 150 0 ]"), "content {content:?}");
}

#[test]
fn a_reflected_gradient_runs_back_and_forth_over_the_shape() {
    let (_, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="100" height="100"><linearGradient id="g" x1="0" x2="0.5" spreadMethod="reflect">{STOPS}</linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    // Two copies over the shape, the second backwards: blue to red
    assert!(pdf.contains("/Coords [ 0 0 1 0 ] /Domain [ 0 2 ]"));
    assert!(pdf.contains(
        "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1 >> << /FunctionType 2 /Domain [ 0 1 ] /C0 [ 0 0 1 ] /C1 [ 1 0 0 ]"
    ));
    assert!(pdf.contains("/Bounds [ 1 ]"));
}

#[test]
fn a_gradient_that_would_repeat_too_often_is_padded() {
    let (_, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="100" height="100"><linearGradient id="g" x2="0.0001" spreadMethod="repeat">{STOPS}</linearGradient><rect width="100" height="100" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert!(pdf.contains("/Domain [ 0 1 ] /Function"), "not padded");
}

#[test]
fn a_gradient_of_one_color_is_a_fill_of_that_color() {
    let (content, _) = gradient_pdf(
        r##"<svg width="100" height="100"><linearGradient id="g"><stop offset="0" stop-color="#00ff00"/><stop offset="1" stop-color="lime"/></linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"##,
        Compliance::PdfUa1,
    );
    assert!(!content.contains(" sh\n") && content.starts_with("0 1 0 rg\n"), "content {content:?}");
}

#[test]
fn stops_of_one_opacity_draw_the_fill_at_it() {
    let (content, pdf) = gradient_pdf(
        r#"<svg width="100" height="100"><linearGradient id="g"><stop offset="0" stop-color="red" stop-opacity="0.5"/><stop offset="1" stop-color="rgba(0,0,255,0.5)"/></linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#,
        Compliance::PdfUa1,
    );
    assert!(content.contains(" gs\n") && pdf.contains("/ca 0.5"), "content {content:?}");
}

#[test]
fn one_shading_is_written_for_the_shapes_it_fills_alike() {
    let (content, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="100" height="100"><linearGradient id="g">{STOPS}</linearGradient><rect width="10" height="10" fill="url(#g)"/><rect x="50" width="30" height="20" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert_eq!(content.matches("/Sh1 sh\n").count(), 2, "content {content:?}");
    assert_eq!(pdf.matches("/ShadingType").count(), 1);
}

#[test]
fn the_shading_is_the_same_in_each_compliance() {
    let svg = format!(
        r#"<svg width="100" height="100"><linearGradient id="g">{STOPS}</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#
    );
    let (_, ua) = gradient_pdf(&svg, Compliance::PdfUa1);
    let (_, a) = gradient_pdf(&svg, Compliance::PdfA3aUa1);
    let shading =
        |pdf: &str| pdf[pdf.find("/Shading <<").expect("no shading")..].split(">>\n>>").next().map(String::from);
    assert!(a.contains("/ShadingType 2") && shading(&a) == shading(&ua));
}

#[test]
fn two_pages_share_the_shading_in_the_resources() {
    let svg = format!(
        r#"<svg width="100" height="100"><linearGradient id="g">{STOPS}</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#
    );
    let mut pdf = new_pdf(Compliance::PdfUa1);
    let mut image = SvgImage::new(&svg).unwrap();
    for _ in 0..2 {
        let page = pdf.new_page(612.0, 792.0).unwrap();
        image.set_location(0.0, 0.0);
        draw_svg_on(&mut pdf.page(page), &image, "A gradient", "en", None, None).unwrap();
        image.scale_by(2.0);
    }
    let pdf = String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned();
    assert!(pdf.contains("/Shading <<\n/Sh1 << /ShadingType 2"), "pdf {pdf}");
    assert_eq!(pdf.matches("/Sh1 sh\n").count(), 2);
    assert!(pdf.contains("10 0 0 -10 0 792 cm\n") && pdf.contains("20 0 0 -20 0 792 cm\n"));
}

#[test]
fn the_bounding_box_of_a_curve_is_its_reach_not_its_control_points() {
    let curve = PathOp { cmd: 'C', x1: 0.0, y1: 100.0, x2: 100.0, y2: 100.0, x: 100.0, y: 0.0, inner: false };
    let b = bounds(&[new_path_op('M', 0.0, 0.0), curve]);
    assert_eq!(b, Some((0.0, 0.0, 100.0, 75.0)));
}

#[test]
fn odd_gradients_do_not_panic() {
    for svg in [
        r##"<svg><linearGradient id="g"/><rect width="1" height="1" fill="url(#g)"/></svg>"##,
        r##"<svg><linearGradient id="a" href="#b"/><radialGradient id="b" href="#a"/><rect width="1" height="1" fill="url(#a)"/></svg>"##,
        r##"<svg><radialGradient id="g" r="-1" fr="1e308" fx="nan"><stop stop-color="red"/><stop offset="1"/></radialGradient><circle r="5" fill="url(#g)"/></svg>"##,
        r##"<svg><linearGradient id="g" gradientTransform="scale(1e-300)" spreadMethod="reflect"><stop stop-color="red"/><stop offset="1"/></linearGradient><rect width="5" height="5" fill="url(#g)"/></svg>"##,
        r##"<svg><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="1e38" spreadMethod="repeat"><stop stop-color="red"/><stop offset="1"/></linearGradient><rect width="1e38" height="5" transform="scale(1e300)" fill="url(#g)"/></svg>"##,
        r##"<svg><radialGradient id="g" fx="10" fy="-3" r="0.1" spreadMethod="repeat"><stop stop-color="red"/><stop offset="1"/></radialGradient><path d="M0 0 C 1e30 0 0 1e30 5 5" fill="url(#g)"/></svg>"##,
    ] {
        let Ok(image) = SvgImage::new(svg) else { continue };
        let mut pdf = new_pdf(Compliance::PdfUa1);
        let page = pdf.new_page(612.0, 792.0).unwrap();
        let _ = draw_svg_on(&mut pdf.page(page), &image, "alt", "en", None, None);
        let _ = pdf.complete();
    }
}

const FADE: &str =
    r##"<stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff" stop-opacity="0"/>"##;

#[test]
fn stops_of_different_opacities_fade_the_fill_through_a_soft_mask() {
    let (content, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="200" height="100"><linearGradient id="g">{FADE}</linearGradient><rect x="20" y="10" width="100" height="50" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert!(content.starts_with("q\n/SM"), "content {content:?}");
    assert!(content.contains(" gs\n20 782 m\n"), "content {content:?}");
    assert!(content.contains("W\nn\n100 0 0 -50 20 782 cm\n/Sh1 sh\nQ\n"), "content {content:?}");
    assert!(!pdf.contains("/ca"));
    for want in [
        "/BBox [20 732 120 782]\n/Group << /S /Transparency /CS /DeviceGray >>\n\
         /Resources << /Shading << /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [ 0 0 1 0 ] ",
        "/C0 [ 1 ] /C1 [ 0 ] /N 1 >> ] /Bounds [ ] /Encode [ 0 1 ] >> /Extend [ true true ] >> >> >>\n\
         /Length 30\n>>\nstream\n100 0 0 -50 20 782 cm\n/Sh1 sh\n\nendstream\n",
        "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G ",
        "/C0 [ 1 0 0 ] /C1 [ 0 0 1 ] /N 1",
    ] {
        assert!(pdf.contains(want), "no {want:?}");
    }
}

#[test]
fn one_color_of_different_opacities_is_a_fade() {
    let (content, pdf) = gradient_pdf(
        r##"<svg width="100" height="100"><linearGradient id="g"><stop offset="0" stop-color="#fff" stop-opacity="0.8"/><stop offset="0.6" stop-color="#fff" stop-opacity="0"/></linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"##,
        Compliance::PdfUa1,
    );
    assert!(content.contains("/Sh1 sh\n") && pdf.contains("/C0 [ 0.8 ] /C1 [ 0 ]"), "content {content:?}");
}

#[test]
fn one_soft_mask_is_written_for_the_shapes_it_fades_alike() {
    let (content, pdf) = gradient_pdf(
        &format!(
            r#"<svg width="100" height="100"><linearGradient id="g">{FADE}</linearGradient><rect width="10" height="10" fill="url(#g)"/><rect width="10" height="10" fill="url(#g)"/><rect x="50" width="30" height="20" fill="url(#g)"/></svg>"#
        ),
        Compliance::PdfUa1,
    );
    assert_eq!(content.matches("/SM").count(), 3, "content {content:?}");
    assert_eq!(pdf.matches("/Subtype /Form").count(), 2);
    assert_eq!(pdf.matches("/SMask").count(), 2);
}

// Go's PDF/A-1 test: the engine has no PDF/A-1, and both of its
// compliances allow transparency, so a fade is the same in each
#[test]
fn a_fade_is_the_same_in_each_compliance() {
    let svg = format!(
        r#"<svg width="100" height="100"><linearGradient id="g">{FADE}</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#
    );
    let (ua_content, ua) = gradient_pdf(&svg, Compliance::PdfUa1);
    let (a_content, a) = gradient_pdf(&svg, Compliance::PdfA3aUa1);
    assert!(a_content == ua_content && a_content.contains(" gs\n"));
    assert!(a.contains("/SMask") && ua.contains("/SMask"));
}

// Go's test of a page that was read: the engine draws on its own pages
// only, whose resources are one dictionary; a fade drawn on two pages is
// one soft mask there
#[test]
fn two_pages_share_the_soft_mask_in_the_resources() {
    let svg = format!(
        r#"<svg width="100" height="100"><linearGradient id="g">{FADE}</linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#
    );
    let mut pdf = new_pdf(Compliance::PdfUa1);
    let image = SvgImage::new(&svg).unwrap();
    for _ in 0..2 {
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "A gradient", "en", None, None).unwrap();
    }
    let pdf = String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned();
    assert_eq!(pdf.matches("/SMask").count(), 1);
    assert!(pdf.contains("/ExtGState <<\n/SM") && pdf.contains("/Shading <<\n/Sh1 << /ShadingType 2"));
}

#[test]
fn an_image_of_many_copies_draws_the_gradients_past_its_budget_padded() {
    // 7 stops reflected 511 times, 4088 pieces a rect: 8 rects spend 32704
    let mut svg = String::from(
        r#"<svg width="200" height="100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="0.2" spreadMethod="reflect">"#,
    );
    for i in 0..7 {
        svg += &format!(r##"<stop offset="{i}e-1" stop-color="#{}"/>"##, 100000 + i * 11111);
    }
    svg += "</linearGradient>";
    for i in 0..10 {
        svg += &format!(r#"<rect y="{i}" width="102.2" height="1" fill="url(#g)"/>"#);
    }
    svg += "</svg>";
    let (_, pdf) = gradient_pdf(&svg, Compliance::PdfUa1);
    assert_eq!(pdf.matches("/Domain [ 0 511 ]").count(), 2);
    assert_eq!(pdf.matches("/ShadingType 2").count(), 2);
}

#[test]
fn a_fill_past_the_budget_of_the_image_is_the_mean_color_of_its_stops() {
    // 256 stops, 257 pieces a fill: 255 fills spend 65535, and the rest are a color
    let mut svg = String::from(r#"<svg width="100" height="100"><linearGradient id="g">"#);
    for i in 0..256 {
        let color = if i % 2 == 0 { "#ffffff" } else { "#000000" };
        svg += &format!(r#"<stop offset="{i}e-3" stop-color="{color}"/>"#);
    }
    svg += "</linearGradient>";
    for _ in 0..260 {
        svg += r#"<rect width="10" height="10" fill="url(#g)"/>"#;
    }
    svg += "</svg>";
    let (content, _) = gradient_pdf(&svg, Compliance::PdfUa1);
    assert_eq!(content.matches("/Sh1 sh\n").count(), 255);
    assert!(content.matches(" re\n").count() + content.matches("f\n").count() > 0);
}

#[test]
fn a_gradient_of_pieces_that_are_not_a_number_is_padded() {
    // The inverse of the transform overflows: the reach of the reflection is
    // infinity times 0, not a number
    let (content, pdf) = gradient_pdf(
        r#"<svg width="100" height="100"><linearGradient id="g" gradientUnits="userSpaceOnUse" x2="0" y2="1" gradientTransform="matrix(1e-300 0 0 1 1e9 0)" spreadMethod="reflect"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient><rect width="10" height="10" fill="url(#g)"/></svg>"#,
        Compliance::PdfUa1,
    );
    assert!(content.contains("0 0 0 -1 1000000000 792 cm\n/Sh1 sh\n"), "content {content:?}");
    assert!(pdf.contains("/Coords [ 0 0 0 1 ] /Domain [ 0 1 ]") && pdf.contains("/C0 [ 1 0 0 ] /C1 [ 0 0 1 ]"));
}
