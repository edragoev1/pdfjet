// The text of SVGs (SvgImage::new_with_text, draw_svg_with_fonts): read and
// drawn without a panic however the file is cut or broken, refused without
// a font, and left out when read without text.
use pdfjet::pdf::{Compliance, Pdf, PdfOptions};
use pdfjet::svg::{draw_svg_on, draw_svg_with_fonts};
use pdfjet::svg_image::SvgImage;
use std::sync::Arc;

fn cases() -> Vec<(String, String)> {
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../testdata/svg_text.json")).unwrap();
    map.into_iter().map(|(k, v)| (k, v.as_str().unwrap().to_string())).collect()
}

fn font(name: &str) -> Arc<[u8]> {
    std::fs::read(format!("{}/fonts/IBMPlexSans/{name}.otf", env!("CARGO_MANIFEST_DIR"))).unwrap().into()
}

fn draw(svg: &str, regular: &Arc<[u8]>, bold: &Arc<[u8]>) {
    let Ok(mut image) = SvgImage::new_with_text(svg) else { return };
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_title("SVG");
    let r = pdf.add_font(regular.clone()).unwrap();
    let b = pdf.add_font(bold.clone()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();
    if image.width() > 0.0 && image.height() > 0.0 {
        let s = (468.0 / image.width()).min(1.0);
        image.scale_by(s);
    }
    image.set_location(72.0, 72.0);
    let _ = draw_svg_with_fonts(&mut pdf, page, &image, "alt", r, b);
    let _ = pdf.complete();
}

#[test]
fn cut_and_broken_svgs_do_not_panic() {
    let (regular, bold) = (font("IBMPlexSans-Regular"), font("IBMPlexSans-Bold"));
    for (_, svg) in cases() {
        let chars: Vec<char> = svg.chars().collect();
        // Cut at every 7th character, and a run of characters dropped
        for at in (0..chars.len()).step_by(7) {
            draw(&chars[..at].iter().collect::<String>(), &regular, &bold);
            let dropped: String = chars[..at].iter().chain(chars[(at + 3).min(chars.len())..].iter()).collect();
            draw(&dropped, &regular, &bold);
        }
    }
    for odd in [
        "<svg><text>",
        "<svg><text/></svg>",
        "<svg><text><tspan/><tspan></tspan></text></svg>",
        "<svg><clipPath id='c'><text/></clipPath><rect width='1' height='1' clip-path='url(#c)'/></svg>",
        "<svg><clipPath id='c'><text>a</text></clipPath><text clip-path='url(#c)'>b</text></svg>",
        "<svg width='0' height='0'><text x='-1e308' y='1e308' dx='1e308'>a</text></svg>",
        "<svg viewBox='0 0 1e-30 1e-30'><text font-size='1e30'>a</text></svg>",
        "<svg><text font-size='1e38' transform='scale(1e38)'>a<tspan dy='-1e38'>b</tspan></text></svg>",
        "<svg><switch><text systemLanguage=''>a</text></switch><text><tspan systemLanguage=''>x</tspan></text></svg>",
    ] {
        draw(odd, &regular, &bold);
    }
}

#[test]
fn text_needs_a_font() {
    let image = SvgImage::new_with_text("<svg width='10' height='10'><text>a</text></svg>").unwrap();
    let mut pdf = Pdf::new(PdfOptions::default());
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let r = draw_svg_on(&mut pdf.page(page), &image, "alt", "en", None, None);
    assert_eq!(r.unwrap_err(), "The text of an SVG needs a font.");
}

#[test]
fn text_is_left_out_without_the_option() {
    let svg = "<svg width='10' height='10'><text>a</text><rect width='5' height='5'/></svg>";
    let without = SvgImage::new(svg).unwrap();
    assert_eq!(without.paths.len(), 1);
    assert!(without.paths.iter().all(|p| p.text.is_none()));
    let with = SvgImage::new_with_text(svg).unwrap();
    assert_eq!(with.paths.len(), 2);
    assert!(with.paths[0].text.is_some());
    // Without a font, an image with no text draws as before
    let mut pdf = Pdf::new(PdfOptions::default());
    let page = pdf.new_page(612.0, 792.0).unwrap();
    assert!(draw_svg_on(&mut pdf.page(page), &without, "alt", "en", None, None).is_ok());
}
