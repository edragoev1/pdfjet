// The patterns of SVGs, and the pictures in them, as Go's svgpattern_test.go
// checks them, with the same expected strings. The engine has no PDF/A-1 and
// does not draw on pages read from a PDF: Go's tests of those are left out. And
// what patterns and pictures cost, as the limits count it.
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_cost::svg_cost;
use pdfjet::svg_image::SvgImage;
use std::time::{Duration, Instant};

const DOTS: &str = r#"<pattern id="p" width="10" height="5" patternUnits="userSpaceOnUse"><rect width="4" height="4" fill="red"/></pattern>"#;
/// A PNG of 2 by 1 pixels
const PICTURE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DAwPAfAAcAAf9+CLHQAAAAAElFTkSuQmCC";

/// The image drawn on a Letter page: the page's content inside its Figure,
/// less the miter limit around it, and the PDF, uncompressed
fn drawn(image: &SvgImage, compliance: Compliance) -> Result<(String, String), String> {
    let mut pdf = Pdf::new(PdfOptions { compression: false, compliance, ..PdfOptions::default() });
    pdf.set_title("Patterns");
    let page = pdf.new_page(612.0, 792.0)?;
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let font = pdf.add_font(std::fs::read(path).unwrap().into())?;
    let mut p = pdf.page(page);
    draw_svg_on(&mut p, image, "Patterns", "en", Some(font), None)?;
    let buf = String::from_utf8_lossy(&p.page.buf).into_owned();
    let start = buf.find("BDC\n").map_or(0, |i| i + 4);
    let content = &buf[start..buf.rfind("EMC\n").unwrap_or(buf.len())];
    let content = content.strip_prefix("q\n4 M\n").and_then(|c| c.strip_suffix("Q\n")).unwrap_or(content).to_string();
    let bytes = joined(pdf.complete()?);
    Ok((content, String::from_utf8_lossy(&bytes).into_owned()))
}

/// drawn for an image of 100 by 100 with the content
fn svg_pdf(svg: &str) -> (String, String) {
    let image = SvgImage::new_with_text(&format!(r#"<svg width="100" height="100">{svg}</svg>"#)).unwrap();
    drawn(&image, Compliance::PdfUa1).unwrap()
}

/// The streams of the forms of an uncompressed PDF, in turn
fn forms_of(pdf: &str) -> Vec<&str> {
    pdf.split("/Subtype /Form")
        .skip(1)
        .map(|part| part.split_once("stream\n").unwrap().1.split_once("\nendstream").unwrap().0)
        .collect()
}

/// The dictionaries of the tiling patterns of the PDF
fn tilings_of(pdf: &str) -> Vec<&str> {
    pdf.split("/PatternType 1 ").skip(1).map(|part| part.split(" /Resources").next().unwrap()).collect()
}

fn picture(attributes: &str) -> String {
    format!(r#"<image {attributes} href="data:image/png;base64,{PICTURE}"/>"#)
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for group in bytes.chunks(3) {
        let bits = (0..3).fold(0, |bits, i| bits << 8 | u32::from(*group.get(i).unwrap_or(&0)));
        for i in 0..4 {
            text.push(if i <= group.len() { DIGITS[(bits >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    text
}

#[test]
fn a_fill_is_a_tiling_pattern_in_a_form() {
    let (content, pdf) = svg_pdf(&format!(r##"{DOTS}<rect x="20" y="10" width="50" height="50" fill="url(#p)"/>"##));
    assert_eq!(
        tilings_of(&pdf),
        ["/PaintType 1 /TilingType 1 /XStep 10 /YStep 5 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 0 787 10 792 ]"]
    );
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert!(forms[0].contains("1 0 0 rg\n0 792 m\n4 792 l\n4 788 l\n0 788 l\nf\n"), "forms {forms:?}");
    assert!(forms[1].contains("/Pattern cs\n/T") && forms[1].contains(" scn\n20 782 m\n"), "forms {forms:?}");
    assert!(content.matches(" Do\n").count() == 1 && !content.contains(" rg\n"), "content {content:?}");
}

#[test]
fn what_a_tile_draws_is_written_once() {
    // The tiles of a bounding box are as many as the shapes, and what is in
    // them one
    let (_, pdf) = svg_pdf(
        r##"<pattern id="p" width="0.5" height="0.5"><circle r="3"/></pattern><rect width="40" height="20" fill="url(#p)"/><rect y="50" width="20" height="30" fill="url(#p)"/>"##,
    );
    let tilings = tilings_of(&pdf);
    assert_eq!(tilings.len(), 2);
    assert!(tilings[0].contains("/XStep 20 /YStep 10 "), "tilings {tilings:?}");
    assert!(tilings[1].contains("/XStep 10 /YStep 15 /Matrix [ 1 0 0 1 0 -50 ]"), "tilings {tilings:?}");
    assert_eq!(forms_of(&pdf).len(), 3);
}

#[test]
fn the_units_the_view_box_and_the_transform() {
    for (attributes, expected) in [
        (
            r#"width=".5" height=".5" patternContentUnits="objectBoundingBox""#,
            "/XStep 32 /YStep 32 /Matrix [ 0.625 0 0 0.625 ",
        ),
        (
            r#"width="20" height="10" patternUnits="userSpaceOnUse" viewBox="0 0 10 10""#,
            "/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 ",
        ),
        (
            r#"width="20" height="10" patternUnits="userSpaceOnUse" viewBox="0 0 10 10" preserveAspectRatio="none""#,
            "/XStep 20 /YStep 20 /Matrix [ 1 0 0 0.5 ",
        ),
        (
            r#"width="20%" height="10%" patternUnits="userSpaceOnUse" patternTransform="rotate(90)""#,
            "/XStep 20 /YStep 10 /Matrix [ 0 -1 1 0 ",
        ),
    ] {
        let (_, pdf) = svg_pdf(&format!(
            r##"<pattern id="p" {attributes}><rect width="4" height="4"/></pattern><rect width="40" height="40" fill="url(#p)"/>"##
        ));
        let tilings = tilings_of(&pdf);
        assert!(tilings.len() == 1 && tilings[0].contains(expected), "{attributes}: {tilings:?}");
    }
}

#[test]
fn a_pattern_takes_what_it_has_not_from_that_of_its_href() {
    let (_, pdf) = svg_pdf(&format!(
        r##"{DOTS}<pattern id="q" href="#p" width="25"/><pattern id="r" xlink:href="#q" x="3"/><rect width="40" height="40" fill="url(#r)"/>"##
    ));
    let tilings = tilings_of(&pdf);
    assert!(
        tilings.len() == 1 && tilings[0].contains("/XStep 25 /YStep 5 /Matrix [ 1 0 0 1 3 0 ]"),
        "tilings {tilings:?}"
    );
}

#[test]
fn a_pattern_that_cannot_be_drawn_is_the_color_after_it() {
    for pattern in [
        r##"<pattern id="p" width="0" height="5"><rect width="5" height="5"/></pattern>"##,
        r##"<pattern id="p" width="5" height="5"/>"##,
        r##"<pattern id="p" href="#p"/>"##,
        r##"<pattern id="p" height="5"><rect width="5" height="5"/></pattern>"##,
        r##"<pattern id="p" width="1" height="1" viewBox="0 0 0 1"><rect width="5" height="5"/></pattern>"##,
    ] {
        let (content, pdf) = svg_pdf(&format!(
            r##"{pattern}<rect width="40" height="40" fill="url(#p) red"/><rect width="40" height="40" fill="url(#p)"/>"##
        ));
        assert!(tilings_of(&pdf).is_empty(), "{pattern}");
        assert!(content.matches("f\n").count() == 1 && content.contains("1 0 0 rg\n"), "{pattern}: {content:?}");
    }
    // In itself, and a tile of less than a tenth of a point
    let (_, pdf) = svg_pdf(
        r##"<pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="5" height="5" fill="url(#p) red"/></pattern><rect width="40" height="40" fill="url(#p)"/>"##,
    );
    assert!(tilings_of(&pdf).len() == 1 && pdf.contains("1 0 0 rg\n"));
    let (content, _) = svg_pdf(
        r##"<pattern id="p" width="0.05" height="9" patternUnits="userSpaceOnUse"><rect width="5" height="5"/></pattern><rect width="40" height="40" fill="url(#p)"/>"##,
    );
    assert_eq!(content, "");
}

#[test]
fn the_pattern_of_a_stroke_and_its_opacity() {
    let svg = format!(
        r##"<svg width="100" height="100">{DOTS}<rect x="9" y="9" width="40" height="40" fill="none" stroke="url(#p)" stroke-width="4" stroke-opacity="0.5"/></svg>"##
    );
    let (content, pdf) = drawn(&SvgImage::new(&svg).unwrap(), Compliance::PdfA3aUa1).unwrap();
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert!(forms[1].contains("/Pattern CS\n/T") && forms[1].contains(" SCN\n") && forms[1].contains("S\n"));
    assert!(content.contains(" gs\n") && pdf.contains("/CA 0.5"), "content {content:?}");
}

#[test]
fn the_pattern_of_a_text_is_in_its_bounding_box() {
    let (_, pdf) = svg_pdf(&format!(
        r##"{DOTS}<pattern id="q" width="1" height="1"><rect width="9" height="9"/></pattern><text y="20" fill="url(#p)">a</text><text y="50" fill="url(#q)">b</text>"##
    ));
    let tilings = tilings_of(&pdf);
    assert_eq!(tilings.len(), 2);
    assert!(tilings[0].contains("/XStep 10 /YStep 5 ") && !tilings[1].contains("/XStep 16 "), "tilings {tilings:?}");
}

#[test]
fn a_pattern_is_scaled_with_the_image_and_a_copy_leaves_it_as_it_is() {
    let svg = format!(
        r##"<svg width="100" height="100" viewBox="0 0 200 200">{DOTS}<rect width="40" height="40" fill="url(#p)"/>{}</svg>"##,
        picture(r#"y="100" width="40""#)
    );
    let image = SvgImage::new(&svg).unwrap();
    let mut copy = image.deep_clone();
    copy.scale_by(4.0);
    copy.set_location(50.0, 60.0);
    let (content, pdf) = drawn(&copy, Compliance::PdfUa1).unwrap();
    let tilings = tilings_of(&pdf);
    assert!(
        tilings.len() == 1
            && tilings[0].contains("/XStep 20 /YStep 10 /Matrix [ 1 0 0 1 0 0 ] /BBox [ 50 722 70 732 ]"),
        "tilings {tilings:?}"
    );
    assert!(content.contains("q\n80 0 0 40 50 492 cm\n/Im"), "content {content:?}");
    let (content, pdf) = drawn(&image, Compliance::PdfUa1).unwrap();
    assert!(tilings_of(&pdf)[0].contains("/XStep 5 /YStep 2.5 "));
    assert!(content.contains("q\n20 0 0 10 0 732 cm\n/Im"), "content {content:?}");
}

/// Ten patterns, each of ten shapes in the next
fn patterns_in_patterns() -> String {
    let pattern = |i: usize| {
        let shape = format!(r##"<rect width="9" height="9" fill="url(#p{}) red"/>"##, i + 1);
        let shapes = shape.repeat(10);
        format!(r#"<pattern id="p{i}" width="9" height="9" patternUnits="userSpaceOnUse">{shapes}</pattern>"#)
    };
    (0..10).map(pattern).collect::<String>() + r##"<rect width="50" height="50" fill="url(#p0)"/>"##
}

#[test]
fn patterns_in_patterns_are_drawn_once() {
    let start = Instant::now();
    let (_, pdf) = svg_pdf(&patterns_in_patterns());
    assert_eq!(tilings_of(&pdf).len(), 10);
    assert!(start.elapsed() < Duration::from_secs(5), "it took {:?}", start.elapsed());
}

#[test]
fn a_picture_is_fitted_to_its_width_and_height() {
    for (attributes, expected) in [
        (r#"x="10" y="20" width="40" height="40""#, "q\n40 0 0 20 10 742 cm\n/Im"),
        (r#"x="10" y="20" width="40" height="40" preserveAspectRatio="xMinYMin""#, "q\n40 0 0 20 10 752 cm\n/Im"),
        (r#"x="10" y="20" width="40" height="40" preserveAspectRatio="none""#, "q\n40 0 0 40 10 732 cm\n/Im"),
        (
            r#"width="40" height="40" preserveAspectRatio="xMidYMid slice""#,
            "q\n0 792 m\n40 792 l\n40 752 l\n0 752 l\nh\nW\nn\n80 0 0 40 -20 752 cm\n/Im",
        ),
        (r#"width="40""#, "q\n40 0 0 20 0 772 cm\n/Im"),
        (r#"height="40" width="auto""#, "q\n80 0 0 40 0 752 cm\n/Im"),
        ("", "q\n2 0 0 1 0 791 cm\n/Im"),
        (r#"width="50%" height="10%""#, "q\n20 0 0 10 15 782 cm\n/Im"),
        (r#"width="40" transform="rotate(90 0 0) translate(0 -20)""#, "q\n0 -40 20 0 0 792 cm\n/Im"),
    ] {
        let (content, _) = svg_pdf(&picture(attributes));
        assert!(content.contains(expected), "{attributes}: {content:?}");
    }
    for attributes in [r#"width="0""#, r#"width="40" height="-1""#, r#"width="9" visibility="hidden""#] {
        assert_eq!(svg_pdf(&picture(attributes)).0, "", "{attributes}");
    }
}

#[test]
fn a_png_of_a_depth_too_large_is_left_out() {
    // 80 bits a sample, with a tRNS chunk
    const DEEP: &str = concat!(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABQAAAAABS/YjdAAAAAnRSTlMAAHaTzTgAAAAKSURBVHicY2AAAAACAAFIr6RxAAAA",
        "AElFTkSuQmCC"
    );
    let (content, _) = svg_pdf(&format!(r#"<image width="9" height="9" href="data:image/png;base64,{DEEP}"/>"#));
    assert!(!content.contains(" Do\n"), "{content}");
}

#[test]
fn a_picture_is_read_from_the_file_itself_alone() {
    let object = |pdf: &str| pdf.split("/Subtype /Image").nth(1).map(|o| o.split("endobj").next().unwrap().to_string());
    let read = object(&svg_pdf(&picture("")).1);
    assert!(read.is_some());
    for href in [
        format!("data:image/png;base64,{}\n \t{}", &PICTURE[..20], &PICTURE[20..]),
        format!("DATA:;Base64,{}", PICTURE.trim_end_matches('=')),
        format!(" data:image/jpeg;x=y; base64 ,{}", PICTURE.replace('/', "%2f").replace('+', "%2B")),
    ] {
        let (content, pdf) = svg_pdf(&format!(r#"<image href="{href}"/>"#));
        assert!(content.contains("/Im") && object(&pdf) == read, "{href}");
    }
    for href in [
        String::new(),
        "#a".into(),
        "../images/logo.png".into(),
        "file:///etc/passwd".into(),
        "https://example.com/a.png".into(),
        format!("data:image/png,{PICTURE}"),
        "data:image/png;base64".into(),
        "data:;base64,".into(),
        "data:;base64,AAAA".into(),
        format!("data:;base64,!{PICTURE}"),
        format!("data:;base64,%zz{PICTURE}"),
        format!("data:;base64,é{PICTURE}"),
        "daté:;base64,".into(),
        format!("data:;base64,{}", &PICTURE[..60]),
        format!("data:image/svg+xml;base64,{}", base64(b"<svg width='9' height='9'></svg>")),
    ] {
        let (content, _) = svg_pdf(&format!(r#"<image width="9" height="9" href="{href}"/>"#));
        assert_eq!(content, "", "{href}");
    }
}

/// A BMP of 24 bits a pixel
fn bmp(header: u32, w: u16, h: u16) -> String {
    let mut data = b"BM\0\0\0\0\0\0\0\0".to_vec();
    data.extend((14 + header).to_le_bytes());
    data.extend(header.to_le_bytes());
    if header == 12 {
        data.extend([w, h, 1, 24].map(u16::to_le_bytes).concat());
    } else {
        data.extend([w.into(), h.into(), 1 | 24 << 16, 0, 0, 0, 0, 0, 0].map(u32::to_le_bytes).concat());
    }
    data.resize(data.len() + (usize::from(w) * 3).next_multiple_of(4) * usize::from(h), 200);
    format!(r#"<image width="9" href="data:image/bmp;base64,{}"/>"#, base64(&data))
}

#[test]
fn a_bmp_is_a_picture_but_not_one_of_the_older_header() {
    assert!(svg_pdf(&bmp(40, 3, 2)).0.contains("9 0 0 6 0 786 cm\n/Im"));
    // Its size, read where that of the others is, was billions of pixels
    assert_eq!(svg_pdf(&bmp(12, 100, 100)).0, "");
}

#[test]
fn a_webp_is_a_picture() {
    let webp = std::fs::read("tests/testdata/webp/lossless-ten.webp").unwrap();
    let href = format!("data:image/webp;base64,{}", base64(&webp));
    let (content, pdf) = svg_pdf(&format!(r#"<image width="37" href="{href}"/>"#));
    assert!(content.contains("37 0 0 21 0 771 cm\n/Im"), "{content}");
    assert!(pdf.contains("/Width 37\n/Height 21\n"));
}

#[test]
fn a_picture_is_added_to_the_pdf_once() {
    let svg = format!(
        r##"<svg width="100" height="100"><defs>{}</defs><use href="#i"/><use href="#i" x="20" opacity="0.5"/>{}</svg>"##,
        picture(r#"id="i" width="9""#),
        picture(r#"width="20""#)
    );
    let (content, pdf) = drawn(&SvgImage::new(&svg).unwrap(), Compliance::PdfA3aUa1).unwrap();
    assert_eq!((content.matches(" Do\n").count(), pdf.matches("/Subtype /Image").count()), (3, 1));
    assert!(content.matches(" gs\n").count() == 1 && pdf.contains("/ca 0.5"), "content {content:?}");
}

#[test]
fn a_picture_in_a_pattern_and_under_a_mask() {
    let (_, pdf) = svg_pdf(&format!(
        r##"<pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse">{}</pattern><mask id="m">{}</mask><rect width="50" height="50" fill="url(#p)" mask="url(#m)"/>"##,
        picture(r#"width="4""#),
        picture(r#"width="50""#)
    ));
    assert_eq!((pdf.matches("/XObject << /Im").count(), pdf.matches("/Subtype /Image").count()), (2, 1));
}

/// The picture with another size in its header
fn sized(width: u32, height: u32) -> String {
    let mut data = pdfjet::base64::base64_bytes(PICTURE);
    data[16..20].copy_from_slice(&width.to_be_bytes());
    data[20..24].copy_from_slice(&height.to_be_bytes());
    format!(r#"<image href="data:;base64,{}"/>"#, base64(&data))
}

#[test]
fn pictures_have_a_limited_number_of_pixels() {
    for pictures in [sized(10000, 5001), sized(4000000000, 4000000000), sized(10000, 3000) + &sized(10000, 2001)] {
        let error = SvgImage::new(&format!("<svg>{pictures}</svg>")).err().unwrap();
        assert!(error.contains("have more than 50000000 pixels"), "{error}");
    }
    // The same one twice is read once, and one that is not displayed is not read
    let twice = sized(10000, 3000).repeat(2);
    SvgImage::new(&format!("<svg>{twice}<defs>{}</defs></svg>", sized(10000, 5001))).unwrap();
}

#[test]
fn a_large_picture_drawn_again_is_not_looked_for_again() {
    // 100,000 times 4 MB, had its href been gone through each time
    let start = Instant::now();
    let data = "A".repeat(4_000_000);
    let uses = r##"<use href="#g"/>"##.repeat(1000);
    let svg = format!(
        r##"<svg><defs><image id="i" href="data:;base64,{data}"/><g id="g">{}</g></defs>{uses}</svg>"##,
        r##"<use href="#i"/>"##.repeat(100)
    );
    SvgImage::new(&svg).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10), "it took {:?}", start.elapsed());
}

#[test]
fn a_sliced_picture_is_cut_off_whatever_its_overflow() {
    let (content, _) =
        svg_pdf(&picture(r#"width="40" height="40" preserveAspectRatio="xMidYMid slice" overflow="visible""#));
    assert!(content.contains("h\nW\nn\n80 0 0 40 -20 752 cm\n/Im"), "content {content:?}");
}

#[test]
fn what_patterns_gradients_and_uses_share_is_read_once() {
    let long = "translate(0 0) ".repeat(14_000);
    let many = |element: &str| (0..4000).map(|i| format!(r##"<{element} id="q{i}" href="#p"/>"##)).collect::<String>();
    let data = "A".repeat(1_000_000);
    for svg in [
        format!(
            r#"<pattern id="p" patternTransform="{long}" viewBox="{}0 0 9 9"><g/></pattern>{}"#,
            " ".repeat(200_000),
            many("pattern")
        ),
        format!(
            r#"<linearGradient id="p" gradientTransform="{long}"><stop/></linearGradient>{}"#,
            many("linearGradient")
        ),
        format!(
            r##"<image id="p" href="data:;base64,{data}"/><image href="data:;base64,{data}A"/>{}"##,
            r##"<use href="#p"/>"##.repeat(50_000)
        ),
    ] {
        let start = Instant::now();
        let svg = format!("<svg>{svg}</svg>");
        SvgImage::new(&svg).unwrap();
        svg_cost(svg.as_bytes(), 1_000_000);
        assert!(start.elapsed() < Duration::from_secs(10), "{} took {:?}", &svg[..20], start.elapsed());
    }
}

#[test]
fn a_length_of_a_pattern_too_long_to_be_one_is_dropped() {
    let pattern = |width: &str| {
        let shape = r##"<rect width="40" height="40" fill="url(#p) red"/>"##;
        let svg =
            format!(r#"<pattern id="p" width="{width}" height="1"><rect width="5" height="5"/></pattern>{shape}"#);
        tilings_of(&svg_pdf(&svg).1).len()
    };
    assert_eq!((pattern(&format!("{}1", " ".repeat(99))), pattern(&format!("{}1", " ".repeat(100)))), (1, 0));
}

#[test]
fn a_pattern_in_a_tspan_is_as_deep_as_the_tspan() {
    let nested = |patterns: usize| {
        let pattern = |i: usize| {
            let (open, close) = ("<tspan>".repeat(8), "</tspan>".repeat(8));
            let text = format!(r##"<text>{open}<tspan fill="url(#p{})">a</tspan>{close}</text>"##, i + 1);
            format!(r#"<pattern id="p{i}" width="9" height="9" patternUnits="userSpaceOnUse">{text}</pattern>"#)
        };
        let patterns: String = (0..patterns).map(pattern).collect();
        SvgImage::new_with_text(&format!(r##"<svg>{patterns}<rect width="9" height="9" fill="url(#p0)"/></svg>"##))
    };
    nested(3).unwrap();
    let error = nested(6).err().unwrap();
    assert!(error.contains("48 deep"), "{error}");
}

#[test]
fn patterns_and_pictures_cost_what_they_take() {
    let cost = |svg: &str| svg_cost(format!("<svg>{svg}</svg>").as_bytes(), 1_000_000);
    let points = format!("M0 0{}", " L5 5".repeat(500));
    let filled = |units: &str, shapes: &str| {
        cost(&format!(r#"<pattern id="p" width="1" height="1" {units}><path d="{points}"/></pattern>{shapes}"#))
    };
    let (plain, shape) = ("<rect/>", r##"<rect fill="url(#p)"/>"##);
    let forms = 40;
    // The tile once for the shapes of the same scale, whatever moves them
    let user = r#"patternUnits="userSpaceOnUse""#;
    let once = filled(user, shape);
    assert!(once > filled(user, plain) + 1000 + forms);
    assert_eq!(filled(user, &shape.repeat(5)), once + 4 * (20 + forms));
    let moved = r##"<g transform="translate(3 4) rotate(90)"><rect fill="url(#p)"/></g>"##;
    assert_eq!(filled(user, &format!("{shape}{moved}")), once + 40 + forms);
    // And again for another scale, viewport or shape it is as large as
    let scaled = r##"<g transform="scale(3)"><rect fill="url(#p)"/></g>"##;
    assert!(filled(user, &format!("{shape}{scaled}")) > once + 1000);
    assert!(filled(user, &format!("{shape}<svg>{shape}</svg>")) > once + 1000);
    assert!(filled(r#"patternContentUnits="objectBoundingBox""#, &shape.repeat(5)) > 5 * 1000);
    // A stroke, a text, and what a pattern takes by href
    assert!(filled(user, r##"<rect stroke="url(#p)"/>"##) > once - 20);
    assert!(filled(user, r##"<text fill="url(#p)">a</text>"##) >= once);
    assert!(filled(user, r##"<pattern id="q" href="#p"/><rect fill="url(#q)"/>"##) > once);
    // Two forms more for the stroke of a text: its shape, and the group
    let text = |paint: &str| filled(user, &format!(r##"<text {paint}>a</text>"##));
    assert_eq!(text(r##"stroke="url(#p)""##), text(r##"fill="url(#p)""##) + 40);
    // The tile once for both
    assert_eq!(text(r##"fill="url(#p)" stroke="url(#p)""##), text(r##"stroke="url(#p)""##) + forms);
    // Patterns in patterns, which end
    let nested = cost(&patterns_in_patterns());
    assert!((10 * 10 * forms..20_000).contains(&nested), "{nested}");
    // A picture, once: its pixels, its bytes and its place
    let one = cost(&sized(1000, 400));
    assert!((8000..8100).contains(&one), "{one}");
    assert!(cost(&sized(1000, 400).repeat(2)) < one + 100);
    assert_eq!(svg_cost(format!("<svg>{}</svg>", sized(60000, 60000)).as_bytes(), 10_000), 10_001);
    let jpeg = [&[0xFF, 0xD8][..], &[0; 50_000]].concat();
    assert!(cost(&format!(r#"<image href="data:;base64,{}"/>"#, base64(&jpeg))) > 500);
}

const TEXT_STROKE: &str = r##"<text x="10" y="50" font-size="20" stroke="url(#p) red" stroke-width="2" "##;

#[test]
fn a_pattern_on_the_stroke_of_a_text_is_drawn_in_its_shape() {
    for (attributes, invisible) in [
        (r#"fill="none""#, true), // Invisible, so that it is found and read
        (r#"fill="blue""#, false),
        (r#"fill="blue" paint-order="stroke""#, false),
        (r#"fill="none" stroke-opacity="0.5""#, true),
    ] {
        let svg = format!(r#"<svg width="100" height="100">{DOTS}{TEXT_STROKE}{attributes}>Text</text></svg>"#);
        let (content, pdf) = drawn(&SvgImage::new_with_text(&svg).unwrap(), Compliance::PdfA3aUa1).unwrap();
        let all = forms_of(&pdf).join("\0");
        assert!(all.contains("0 0 0 RG\n2 w\nBT\n") && all.contains("\n1 Tr\n"), "{attributes}: forms {all:?}");
        assert!(all.contains(" scn\n0 692 100 100 re\nf\n"), "{attributes}: forms {all:?}");
        assert!(!all.contains("/Pattern CS"), "{attributes}: forms {all:?}");
        assert_eq!((tilings_of(&pdf).len(), pdf.matches("/S /Alpha").count()), (1, 1), "{attributes}");
        assert!(!content.contains(" RG\n"), "{attributes}: content {content:?}");
        assert_eq!(content.matches("BT\n").count(), 1, "{attributes}: content {content:?}");
        assert_eq!(content.contains("3 Tr\n"), invisible, "{attributes}: content {content:?}");
        assert_eq!(content.contains("/GS1 gs\n"), attributes.contains("opacity"), "{attributes}: content {content:?}");
        let first = content.find("/SM").unwrap() < content.find("BT\n").unwrap();
        assert_eq!(first, attributes.contains("paint-order"), "{attributes}: order {content:?}");
    }
    // One tiling for both
    let svg = format!(r##"<svg width="100" height="100">{DOTS}{TEXT_STROKE}fill="url(#p)">Text</text></svg>"##);
    let image = SvgImage::new_with_text(&svg).unwrap();
    let (before, pdf) = drawn(&image, Compliance::PdfUa1).unwrap();
    assert!(tilings_of(&pdf).len() == 1 && tilings_of(&pdf)[0].contains("/XStep 10 /YStep 5 "));
    // A copy that is scaled leaves its tiles as they are
    let mut copy = image.deep_clone();
    copy.scale_by(2.0);
    assert!(tilings_of(&drawn(&copy, Compliance::PdfUa1).unwrap().1)[0].contains("/XStep 20 /YStep 10 "));
    let (after, again) = drawn(&image, Compliance::PdfUa1).unwrap();
    assert_eq!((after, tilings_of(&again)), (before, tilings_of(&pdf)));
}

#[test]
fn a_pattern_on_the_stroke_of_a_text_that_is_not_drawn_is_the_color_after_it() {
    let (content, _) = svg_pdf(&format!(
        r#"<pattern id="p" width="0" height="4"><rect width="9" height="9"/></pattern>{TEXT_STROKE}fill="none">Text</text>"#
    ));
    assert!(content.contains("1 0 0 RG\n2 w\n"), "content {content:?}");
}

/// Go's seed of its fuzz test: patterns, in each other and of a text, and a
/// picture
fn seed() -> String {
    format!(
        r##"<svg width="50" height="50"><pattern id="p" width=".2" height="9" viewBox="0 0 9 9" patternTransform="rotate(9)"><circle r="4" fill="url(#q) red"/></pattern><pattern id="q" href="#p" x="1" patternUnits="userSpaceOnUse" patternContentUnits="objectBoundingBox"/><rect width="40" height="40" fill="url(#p)" stroke="url(#q)"/><text y="20" fill="url(#p)">a</text><image width="9" height="50%" preserveAspectRatio="xMidYMax slice" href="data:;base64,{PICTURE}"/></svg>"##
    )
}

#[test]
fn cut_and_broken_patterns_do_not_panic() {
    let seed = seed();
    drawn(&SvgImage::new_with_text(&seed).unwrap(), Compliance::PdfUa1).unwrap();
    for at in 0..seed.len() {
        let dropped = format!("{}{}", &seed[..at], &seed[(at + 3).min(seed.len())..]);
        svg_cost(dropped.as_bytes(), 10_000);
        if let Ok(image) = SvgImage::new_with_text(&dropped) {
            let _ = drawn(&image, Compliance::PdfUa1);
        }
    }
}
