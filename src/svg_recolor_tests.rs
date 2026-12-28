//! The color effects of the filters of the SVG images, as Go's
//! svgrecolor_test.go checks them, with the same expected numbers. The engine
//! draws on pages it makes and has no PDF/A-1.

use crate::bytes::crc32;
use crate::image::{ImageData, read_image};
use crate::pdf::{Compliance, Pdf, PdfOptions, joined};
use crate::svg::draw_svg_on;
use crate::svg_cost::svg_cost;
use crate::svg_filter_tests::{drawn, filter_parts};
use crate::svg_gradient::Stop;
use crate::svg_image::{Clip, SvgImage, new_path, shared};
use crate::svg_picture::{Colors, Picture, PictureData, picture_of};
use crate::svg_raster::{MAX_FILTER_WORK, deflated};
use crate::svg_recolor::{ColorStep, RECOLOR_PICTURE_COST, Recolorings, color_function, saturation};
use std::rc::Rc;
use std::time::Instant;

/// A JPEG of one pixel, in RGB
const PHOTO: &[u8] = include_bytes!("../tests/testdata/images/onepx.jpg");

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let bits = (0..3).fold(0, |bits, i| bits << 8 | u32::from(*three.get(i).unwrap_or(&0)));
        text.extend((0..=three.len()).map(|i| char::from(DIGITS[(bits >> (18 - 6 * i) & 63) as usize])));
    }
    text
}

fn photo(attributes: &str) -> String {
    let data = base64(PHOTO);
    format!(r#"<image x="10" y="10" width="50" height="50" {attributes} href="data:image/jpeg;base64,{data}"/>"#)
}

fn step(function: &str, value: &str) -> Option<Rc<ColorStep>> {
    ColorStep::new(&color_function(function, value)?, None, false)
}

#[test]
fn the_functions_of_the_filter_property() {
    const C: i64 = 0x336699;
    for (function, value, want) in [
        ("grayscale", "", 0x5f5f5f),
        ("grayscale", "100%", 0x5f5f5f),
        ("grayscale", "7", 0x5f5f5f),
        ("grayscale", "50%", 0x49627c),
        ("sepia", "1", 0x7f7158),
        ("saturate", "0", 0x5f5f5f),
        ("saturate", "2", 0x076dd3),
        ("invert", "1", 0xcc9966),
        ("invert", "50%", 0x808080),
        ("brightness", "2", 0x66ccff),
        ("brightness", "0", 0x000000),
        ("contrast", "0", 0x808080),
        ("contrast", "200%", 0x004db3),
        ("hue-rotate", "360deg", C),
        ("hue-rotate", "180deg", 0x8b5825),
        ("hue-rotate", "0.5turn", 0x8b5825),
        ("hue-rotate", "200grad", 0x8b5825),
        ("hue-rotate", "", C),
    ] {
        let got = step(function, value).map_or(C, |step| step.of(C));
        assert_eq!(got, want, "{function}({value}): {got:06x}, not {want:06x}");
    }
    for (function, value) in [
        ("grayscale", "-1"),
        ("grayscale", "x"),
        ("hue-rotate", "90"),
        ("hue-rotate", "1px"),
        ("brightness", "NaN"),
        ("contrast", "1e9"),
        ("glow", "1"),
        ("grayscale", "1 1"),
    ] {
        assert!(color_function(function, value).is_none(), "{function}({value}) is read");
    }
    for (function, value) in [
        ("grayscale", "0"),
        ("saturate", "1"),
        ("brightness", "100%"),
        ("contrast", "1"),
        ("invert", "0"),
        ("sepia", "0"),
        ("hue-rotate", "0"),
    ] {
        assert!(step(function, value).is_none(), "{function}({value}) changes a color");
    }
}

/// The color of the rectangle of the fill once the step is done, a shape still
fn recolored(step: &str, fill: &str) -> String {
    let content = drawn(&format!(
        r#"<filter id="f">{step}</filter><rect x="50" y="50" width="60" height="40" fill="{fill}" filter="url(#f)"/>"#
    ))
    .0;
    assert!(!content.contains(" Do\n"), "{step}: {content}");
    let before = content.split(" rg\n50 742 m\n").next().unwrap();
    before.rsplit('\n').next().unwrap().to_string()
}

#[test]
fn the_steps_of_a_filter_keep_a_shape_a_shape() {
    let transfer = |functions: &str| {
        format!(r#"<feComponentTransfer color-interpolation-filters="sRGB">{functions}</feComponentTransfer>"#)
    };
    for (step, fill, want) in [
        (r#"<feColorMatrix type="saturate" values="0" color-interpolation-filters="sRGB"/>"#, "red", "0.21 0.21 0.21"),
        (r#"<feColorMatrix type="saturate" values="0"/>"#, "red", "0.5 0.5 0.5"), // In linear RGB
        (r#"<feColorMatrix type="saturate"/>"#, "red", "1 0 0"),
        (r#"<feColorMatrix type="hueRotate" values="0"/>"#, "red", "1 0 0"),
        (r#"<feColorMatrix type="luminanceToAlpha"/>"#, "red", "1 0 0"), // Not drawn
        (r#"<feColorMatrix values="0 0 1 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1 0"/>"#, "red", "0 1 0"),
        (&transfer(r#"<feFuncR type="gamma" exponent="2"/>"#), "#800000", "0.25 0 0"),
        (&transfer(r#"<feFuncG type="table" tableValues="1 0 1"/>"#), "red", "1 1 0"),
        (
            &transfer(r#"<feFuncB type="discrete" tableValues=".2 1"/><feFuncR type="linear" slope=".4"/>"#),
            "red",
            "0.4 0 0.2",
        ),
        (r#"<feComponentTransfer><feFuncB type="discrete" tableValues=""/></feComponentTransfer>"#, "red", "1 0 0"),
    ] {
        assert_eq!(recolored(step, fill), want, "{step}");
    }
}

#[test]
fn what_an_inner_filter_draws_is_recolored_too() {
    let content = drawn(concat!(
        r#"<g style="filter:grayscale(1)"><rect x="50" y="50" width="60" height="40" fill="red" "#,
        r#"style="filter:drop-shadow(3px 3px 0 blue)"/></g>"#
    ))
    .0;
    assert!(content.contains("0.07 0.07 0.07 rg\n") && !content.contains("0 0 1 rg"), "{content}");
}

#[test]
fn the_stops_of_a_gradient() {
    const RED_TO_BLUE: &str = concat!(
        r#"<linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue" stop-opacity=".5"/>"#,
        r#"</linearGradient><rect width="50" height="50" fill="url(#g)"/><rect width="9" height="9" fill="url(#g)"/>"#
    );
    let image = SvgImage::new(&format!("<svg>{RED_TO_BLUE}</svg>")).unwrap();
    let paths = shared(image.paths.clone());
    let mut recolorings = Recolorings::default();
    let mut stops_of = |step: &Rc<ColorStep>, i: usize| -> Rc<[Stop]> {
        let made = recolorings.paths(std::slice::from_ref(step), &paths, &mut 0);
        made[i].borrow().gradient.as_ref().unwrap().ramp.as_ref().unwrap().stops.clone()
    };
    let gray = step("grayscale", "1").unwrap();
    let line = stops_of(&gray, 0);
    let stops: Vec<_> = line.iter().map(|stop| (stop.offset, stop.color, stop.opacity)).collect();
    assert_eq!(stops, [(0.0, 0x363636, 1.0), (1.0, 0x121212, 0.5)]);
    // In linear RGB what is between them is not on a line
    let linear = ColorStep::new(&saturation(0.0, 0.213, 0.072), None, true).unwrap();
    let bent = stops_of(&linear, 0);
    assert_eq!((bent.len(), bent[4].offset, bent[4].opacity), (9, 0.5, 0.75));
    // Made once for the shapes of the gradient, and for the same steps
    assert!(Rc::ptr_eq(&bent, &stops_of(&linear, 1)) && Rc::ptr_eq(&line, &stops_of(&gray, 0)));
    assert_eq!(paths[0].borrow().gradient.as_ref().unwrap().ramp.as_ref().unwrap().stops[0].color, 0xff0000);
}

/// A PNG of 7 by 40 pixels, of the depth and the color type, the filter types
/// of its rows one after the other
fn png(depth: u8, kind: u8, pixel: impl Fn(usize, usize) -> Vec<u8>) -> Rc<PictureData> {
    let mut rows = Vec::new();
    let mut prior: Vec<u8> = Vec::new();
    for y in 0..40 {
        let row: Vec<u8> = (0..7).flat_map(|x| pixel(x, y)).collect();
        let size = row.len() / 7;
        prior.resize(row.len(), 0);
        rows.push((y % 5) as u8);
        for (i, &v) in row.iter().enumerate() {
            let (left, up) = (if i < size { 0 } else { row[i - size] }, prior[i]);
            let corner = if i < size { 0 } else { prior[i - size] };
            rows.push(v.wrapping_sub(match y % 5 {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u32::from(left) + u32::from(up)) / 2) as u8,
                _ => crate::bytes::paeth(left.into(), up.into(), corner.into()) as u8,
            }));
        }
        prior = row;
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let header = [0, 0, 0, 7, 0, 0, 0, 40, depth, kind, 0, 0, 0];
    for (name, data) in [(b"IHDR", &header[..]), (b"IDAT", &deflated(&rows, 6)), (b"IEND", &[])] {
        let chunk = [&name[..], data].concat();
        png.extend((data.len() as u32).to_be_bytes());
        png.extend(&chunk);
        png.extend(crc32(&chunk).to_be_bytes());
    }
    picture_of(&png).unwrap()
}

fn inflated(data: &[u8]) -> Vec<u8> {
    crate::inflate::zlib_inflate(data, 1 << 20, &String::new).unwrap()
}

#[test]
fn the_pictures() {
    let steps = [step("invert", "1").unwrap()];
    let mut recolorings = Recolorings::default();
    let mut recolor = |data: &Rc<PictureData>| {
        let mut path = new_path(Vec::new());
        path.picture = Some(Picture { data: data.clone(), matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] });
        let paths = shared(vec![path]);
        let made = recolorings.paths(&steps, &paths, &mut 0)[0].borrow().picture.as_ref().unwrap().data.clone();
        // Kept, as what is made is found by where the paths are
        std::mem::forget(paths);
        made
    };
    let color = |x: usize, y: usize| [(x * 30) as u8, (y * 6) as u8, (x * y + 1) as u8];
    let rgb = png(8, 2, |x, y| color(x, y).to_vec());
    let deep = png(16, 2, |x, y| color(x, y).iter().flat_map(|&v| [v, v]).collect());
    for (name, data) in [("8 bits", &rgb), ("16 bits", &deep)] {
        let made = recolor(data);
        assert!(!Rc::ptr_eq(&made, data) && Rc::ptr_eq(&recolor(data), &made), "{name}: made again");
        assert_eq!((made.image.bits_per_component, made.image.decode_colors), (8, 0), "{name}");
        let want: Vec<u8> = (0..280).flat_map(|i| color(i % 7, i / 7).map(|v| 255 - v)).collect();
        assert!(inflated(&made.image.stream) == want, "{name}");
    }
    let gray = png(8, 0, |x, y| vec![(x * y) as u8]);
    let made = recolor(&gray);
    let Colors::Palette(palette) = &made.colors else { panic!("gray: no palette") };
    assert_eq!((palette.len(), palette[0], palette[767]), (768, 255, 0));
    assert!(Rc::ptr_eq(&made.image, &gray.image));
    // The transparent color of a PNG is that of its pixels before
    let png_of = |data: &PictureData| {
        let mut image = read_image(PHOTO).unwrap();
        image.kind = "png";
        (image.pixel_width, image.pixel_height) = (7, 40);
        (image.decode_colors, image.stream) = (data.image.decode_colors, data.image.stream.clone());
        image
    };
    let mut keyed = png_of(&rgb);
    keyed.color_key_mask = Some(vec![30, 30, 6, 6, 2, 2]);
    let made = recolor(&PictureData::new(keyed));
    let alpha = inflated(made.image.alpha.as_ref().unwrap());
    assert!(made.image.color_key_mask.is_none());
    assert_eq!((alpha.len(), alpha[8], alpha.iter().filter(|&&a| a == 0).count()), (280, 0, 1));
    let photo = picture_of(PHOTO).unwrap();
    let made = recolor(&photo);
    let Colors::Function(samples) = &made.colors else { panic!("JPEG: no function") };
    let samples = inflated(samples);
    assert_eq!((samples.len(), samples[0], samples[3 * 16], samples[3 * 16 + 1]), (3 * 17 * 17 * 17, 255, 0, 255));
    assert!(matches!(photo.colors, Colors::Own) && Rc::ptr_eq(&made.image, &photo.image));
    // Data that cannot be read stays as it is, and so does a CMYK JPEG
    let mut inks = read_image(PHOTO).unwrap();
    inks.color_space = "DeviceCMYK";
    let mut broken = png_of(&rgb);
    broken.stream.truncate(broken.stream.len() / 2);
    for data in [PictureData::new(inks), PictureData::new(broken)] {
        assert!(Rc::ptr_eq(&recolor(&data), &data));
    }
}

#[test]
fn the_pictures_in_many_colors_are_limited() {
    let steps = [step("invert", "1").unwrap()];
    let paths_of = |data: &Rc<PictureData>| {
        let mut path = new_path(Vec::new());
        path.picture = Some(Picture { data: data.clone(), matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] });
        shared(vec![path])
    };
    let mut recolorings = Recolorings::default();
    let mut recolor = |paths: &[Clip], work: &mut i64| {
        let made = recolorings.paths(&steps, paths, work);
        made[0].borrow().picture.as_ref().unwrap().data.clone()
    };
    const PATH: i64 = 500 + 8;
    let photo = PictureData::new(read_image(PHOTO).unwrap());
    let (one, other) = (paths_of(&photo), paths_of(&photo));
    let mut work = 0;
    recolor(&one, &mut work);
    recolor(&other, &mut work); // Made once
    assert_eq!(work, 2 * PATH + RECOLOR_PICTURE_COST * PHOTO.len() as i64 + 8 * 17 * 17 * 17);
    let before = work;
    let gray = ImageData {
        kind: "png",
        pixel_width: 7,
        pixel_height: 40,
        color_space: "DeviceGray",
        ..read_image(PHOTO).unwrap()
    };
    recolor(&paths_of(&PictureData::new(gray)), &mut work);
    assert_eq!(work - before, PATH + RECOLOR_PICTURE_COST * 7 * 40);
    let mut large = read_image(PHOTO).unwrap();
    large.stream = vec![0; (MAX_FILTER_WORK / RECOLOR_PICTURE_COST) as usize];
    let large = PictureData::new(large);
    assert!(Rc::ptr_eq(&recolor(&paths_of(&large), &mut work), &large) && work > MAX_FILTER_WORK);
}

/// The PDF of the SVG drawn as many times
fn pdf_of(svg: &str, times: usize, compliance: Compliance) -> Result<Vec<u8>, String> {
    let image = SvgImage::new_with_text(&format!(r#"<svg width="300" height="300">{svg}</svg>"#)).unwrap();
    pdf_of_image(&image, times, compliance)
}

fn pdf_of_image(image: &SvgImage, times: usize, compliance: Compliance) -> Result<Vec<u8>, String> {
    let mut pdf = Pdf::new(PdfOptions { compression: false, compliance, ..PdfOptions::default() });
    pdf.set_title("Colors");
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let font = pdf.add_font(std::fs::read(path).unwrap().into()).unwrap();
    for _ in 0..times {
        let page = pdf.new_page(300.0, 300.0).unwrap();
        draw_svg_on(&mut pdf.page(page), image, "Colors", "en", Some(font), None)?;
    }
    pdf.complete().map(joined)
}

fn count(pdf: &[u8], part: &[u8]) -> usize {
    pdf.windows(part.len()).filter(|window| *window == part).count()
}

#[test]
fn a_jpeg_is_in_the_file_as_it_was() {
    let svg = photo(r#"style="filter:sepia(1)""#);
    for compliance in [Compliance::PdfUa1, Compliance::PdfA3aUa1] {
        let pdf = pdf_of(&svg, 2, compliance).unwrap();
        for part in [PHOTO, b"/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB ", b"/FunctionType 0"] {
            assert_eq!(count(&pdf, part), 1);
        }
    }
}

#[test]
fn a_copy_of_an_image_has_the_same_pictures() {
    // Each scale is a copy of its own, and its blurs are too, but not its
    // pictures in new colors
    let shadow = r#"<rect width="50" height="50" style="filter:drop-shadow(0 0 3px red)"/>"#;
    let gray = photo("");
    let svg = format!(r#"<svg width="100" height="100"><g style="filter:grayscale(1)">{gray}{shadow}</g></svg>"#);
    let image = SvgImage::new(&svg).unwrap();
    let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
    pdf.set_title("Colors");
    for scale in [1.0, 2.0, 1.0, 2.0] {
        let page = pdf.new_page(300.0, 300.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image.scaled_copy(scale), "Colors", "en", None, None).unwrap();
    }
    let pdf = joined(pdf.complete().unwrap());
    assert_eq!((count(&pdf, b"/DCTDecode"), count(&pdf, b"/FunctionType 0")), (1, 1));
    assert_eq!(count(&pdf, b"/SMask "), 2);
}

#[test]
fn one_image_in_two_pdfs_has_the_fonts_of_each() {
    let svg = r#"<svg><g style="filter:grayscale(1)"><text x="10" y="50" fill="red">Text</text></g></svg>"#;
    let image = SvgImage::new_with_text(svg).unwrap();
    let first = pdf_of_image(&image, 2, Compliance::PdfA3aUa1).unwrap();
    let second = pdf_of_image(&image, 2, Compliance::PdfA3aUa1).unwrap();
    assert!(count(&first, b"/FontFile3") > 0 && count(&first, b"0.21 0.21 0.21 rg") == 2);
    assert_eq!(first.len(), second.len());
}

/// A filter that draws what is in it in 16 colors
fn sixteen_colors() -> String {
    let step = |i: usize| {
        format!(
            r#"<feColorMatrix in="SourceGraphic" type="hueRotate" values="{}{}" result="s{i}"/>"#,
            1 + i % 9,
            "0".repeat(i / 9)
        )
    };
    let steps: String = (0..16).map(step).collect();
    let merge: String = (0..16).map(|i| format!(r#"<feMergeNode in="s{i}"/>"#)).collect();
    format!(r#"<filter id="f">{steps}<feMerge>{merge}</feMerge></filter>"#)
}

#[test]
fn filters_in_filters_are_not_drawn_without_end() {
    let (open, close) = (r#"<g filter="url(#f)">"#.repeat(8), "</g>".repeat(8));
    let svg = format!(r#"{}{open}<rect width="50" height="50" fill="red"/>{close}"#, sixteen_colors());
    let start = Instant::now();
    let error = pdf_of(&svg, 1, Compliance::PdfA3aUa1).unwrap_err();
    assert!(error.contains("too many to draw"), "{error}");
    assert!(start.elapsed().as_secs() < 60, "took {:?}", start.elapsed()); // Unoptimized
    // The limit on the images of a request refuses it before it is drawn
    assert_eq!(svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 10_000), 10_001);
}

#[test]
fn a_gradient_padded_for_its_many_copies_is_blurred_as_it_is_drawn() {
    let blurred = |x2: &str| {
        filter_parts(&format!(
            r##"<filter id="f"><feGaussianBlur stdDeviation="2"/></filter><linearGradient id="g" x2="{x2}" spreadMethod="repeat"><stop stop-color="#fff"/><stop offset="1" stop-color="red"/></linearGradient><rect width="50" height="50" fill="url(#g)" filter="url(#f)"/>"##
        ))
    };
    let parts = blurred("0.0001");
    let image = &parts[0].picture.as_ref().unwrap().data.image;
    let pixels = inflated(&image.stream);
    let at = 3 * (image.pixel_width as usize * (image.pixel_height as usize / 2) + image.pixel_width as usize / 2);
    assert_eq!(pixels[at..at + 3], [255, 0, 0]); // Past its end
}

#[test]
fn what_changes_of_color_cost() {
    let cost = |svg: &str| svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 1_000_000);
    let path = |attributes: &str| format!(r#"<path {attributes} d="M0 0 9 9 0 9z"/>"#);
    let base = cost("");
    let plain = cost(&path("")) - base;
    // A form, a step, its numbers again as pixels, and again in the new colors
    let gray = plain + 20 + 1 + 8 + 8;
    assert_eq!(cost(&path(r#"style="filter:grayscale(1)""#)) - base, gray);
    // One in the other
    let group = |inner: &str| cost(&format!(r#"<g style="filter:sepia(1)">{inner}</g>"#)) - base;
    assert_eq!(group(&path("")), 20 + 21 + plain + 8 + 8);
    assert_eq!(group(&path(r#"style="filter:invert(1)""#)), 20 + 21 + plain + 21 + 8 + 8 + 8);
    // All of it in each of the colors it is drawn in
    let filter = sixteen_colors();
    let many = |svg: &str| cost(&format!("{filter}{svg}"));
    let element = many(&path(r#"filter="url(#f)""#)) - many("");
    assert_eq!(element, 16 * (plain + 20 + 17 + 8 + 8));
    // One that makes a shape of one color, as of a shadow, is not one of these
    let shadow = |values: &str| {
        cost(&format!(r#"<filter id="f"><feColorMatrix values="{values}"/></filter>{}"#, path(r#"filter="url(#f)""#)))
    };
    let black = shadow("0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0");
    assert_eq!(shadow("0 1 0 0 0 1 0 0 0 0 0 0 1 0 0 0 0 0 1 0") - black, 8);
    // A JPEG has a function in each of the new colors, one for all that are the
    // same
    let once = cost(&photo(r#"style="filter:sepia(1)""#)) - cost(&photo(""));
    let twice = cost(&photo(r#"style="filter:sepia(1)""#).repeat(2)) - cost(&photo("").repeat(2));
    assert_eq!((once, twice), (20 + 1 + 98, 2 * 21 + 98));
}

/// Changes of color of all kinds, in each other, and of all that is drawn
fn seed() -> String {
    let picture = base64(PHOTO);
    format!(
        concat!(
            r##"<svg width="50" height="50"><filter id="f"><feColorMatrix type="hueRotate" values="40"/>"##,
            r##"<feComponentTransfer result="a"><feFuncR type="gamma" exponent=".5"/><feFuncG type="table" "##,
            r##"tableValues="0 1 .2"/><feFuncB type="discrete" tableValues="1 0"/></feComponentTransfer><feMerge>"##,
            r##"<feMergeNode in="a"/><feMergeNode in="SourceGraphic"/></feMerge></filter><linearGradient id="g">"##,
            r##"<stop stop-color="red"/><stop offset="1" stop-opacity=".5"/></linearGradient><pattern id="p" "##,
            r##"width=".5" height=".5"><circle r="9" fill="url(#g)"/></pattern><g filter="url(#f)" "##,
            r##"style="filter:sepia(.5) hue-rotate(1rad)"><g filter="url(#f)"><circle r="20" fill="url(#p)" "##,
            r##"stroke="url(#g)" style="filter:invert(20%) blur(1px)"/><text y="20" fill="url(#p)">a</text>"##,
            r##"<image width="9" height="9" href="data:;base64,{}"/></g></g></svg>"##
        ),
        picture
    )
}

#[test]
fn cut_and_broken_changes_of_color_do_not_panic() {
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let program: std::sync::Arc<[u8]> = std::fs::read(path).unwrap().into();
    let draw = |svg: &str| {
        svg_cost(svg.as_bytes(), 1_000_000);
        let image = SvgImage::new_with_text(svg).ok()?;
        let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
        pdf.set_title("Colors");
        pdf.core.svg_filter_work = Some(0);
        let font = pdf.add_font(program.clone()).unwrap();
        let page = pdf.new_page(612.0, 792.0).unwrap();
        draw_svg_on(&mut pdf.page(page), &image, "Colors", "en", Some(font), None).ok()?;
        assert!(pdf.core.svg_filter_work.unwrap() < MAX_FILTER_WORK);
        pdf.complete().ok().map(joined)
    };
    let seed = seed();
    assert!(count(&draw(&seed).unwrap(), b"/NChannel") > 1);
    let picture = seed.find("base64,").unwrap() + 20;
    for at in (0..picture).chain(seed.len() - 40..seed.len()).step_by(7) {
        draw(&format!("{}{}", &seed[..at], &seed[(at + 3).min(seed.len())..]));
    }
}
