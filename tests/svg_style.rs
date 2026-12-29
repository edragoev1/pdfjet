// The rules of the style sheets of SVGs, and the opacity of groups, as Go's
// svgstyle_test.go checks them, with the same expected strings. The engine has
// no PDF/A-1: Go's test of it checks both of its compliances here. And what the
// rules and the groups cost, as the limits count it.
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_cost::svg_cost;
use pdfjet::svg_image::SvgImage;
use std::time::{Duration, Instant};

const OVERLAP: &str = r#"<rect width="50" height="50"/><rect x="25" width="50" height="50" fill="red"/>"#;

/// The image drawn at 0, 0 on a Letter page: the page's content inside its
/// Figure, less the miter limit around it, and the PDF, uncompressed
fn drawn_image(image: &SvgImage, compliance: Compliance) -> Result<(String, String), String> {
    let mut pdf = Pdf::new(PdfOptions { compression: false, compliance, ..PdfOptions::default() });
    pdf.set_title("Styles");
    let page = pdf.new_page(612.0, 792.0)?;
    let path = format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR"));
    let font = pdf.add_font(std::fs::read(path).unwrap().into())?;
    let mut p = pdf.page(page);
    draw_svg_on(&mut p, image, "Styles", "en", Some(font), None)?;
    let buf = String::from_utf8_lossy(&p.page.buf).into_owned();
    let start = buf.find("BDC\n").map_or(0, |i| i + 4);
    let content = &buf[start..buf.rfind("EMC\n").unwrap_or(buf.len())];
    let content = content.strip_prefix("q\n4 M\n").and_then(|c| c.strip_suffix("Q\n")).unwrap_or(content).to_string();
    let bytes = joined(pdf.complete()?);
    Ok((content, String::from_utf8_lossy(&bytes).into_owned()))
}

fn drawn(svg: &str) -> Result<(String, String), String> {
    drawn_image(&SvgImage::new_with_text(svg)?, Compliance::PdfUa1)
}

/// drawn for an image of 100 by 100 with the content
fn group_pdf(svg: &str) -> (String, String) {
    drawn(&format!(r#"<svg width="100" height="100">{svg}</svg>"#)).unwrap()
}

/// The streams of the forms of an uncompressed PDF, in turn
fn forms_of(pdf: &str) -> Vec<&str> {
    pdf.split("/Subtype /Form")
        .skip(1)
        .map(|part| part.split_once("stream\n").unwrap().1.split_once("\nendstream").unwrap().0)
        .collect()
}

/// The fill of the rect of class b and id i, in a g of class a, in an svg,
/// after the style
fn styled_fill(style: &str) -> String {
    let svg = format!(
        r#"<svg width="10" height="10"><style>{style}</style><g class="a"><g><rect id="i" class="b c" width="5" height="5" fill="blue"/></g></g></svg>"#
    );
    drawn(&svg).unwrap().0.split(" rg\n").next().unwrap().to_string()
}

#[test]
#[rustfmt::skip]
fn selectors_of_names_ids_and_classes() {
    for selector in [
        "rect", "*", "#i", ".b", "rect.b", "rect#i.c.b", "*.c", "g rect", ".a .b", ".a>g>.b", ".a > g > rect",
        "svg g>rect", "svg > .a rect", "g > g rect", "g g .b", "\n svg\t#i ", "circle, .b", ":is(.x, .y), rect",
        "/* a */rect", ".a > * > .b", ":root rect", "svg:root g > .b", "[id]", "rect[id=i][width='5'].b",
        r#"[class~="c"]"#, "[class^=b]", "[class$=c]", "[class*=c]", "[id|=i]",
    ] {
        assert_eq!(styled_fill(&format!("{selector}{{fill:red}}")), "1 0 0", "{selector:?}");
    }
    for selector in [
        "circle", ".a", "#b", ".a > .b", "svg > rect", "g > g > g > rect", "rect g", ".b.a", "rect#x", "Rect", "",
        ">", "g >", "> rect", "g > > rect", "rect:hover", "rect::before", "[x]", "rect:root", ":root", "[id=j]", "[id",
        "[]", "[=i]", "[class=b]", "[class~='']", "[id='i]", "[id^='']", "g + rect", "g ~ rect", ".", "#",
        ":is(.a, .b, .c)", "rect.", "..b", "rect*", "svg > svg g rect",
    ] {
        assert_eq!(styled_fill(&format!("{selector}{{fill:red}}")), "0 0 1", "{selector:?}");
    }
}

#[test]
fn the_variables_of_css_are_read() {
    for (style, want) in [
        (":root{--a:red}.b{fill:var(--a)}", "1 0 0"),
        // The class wins, and is inherited
        ("svg{--a:lime}.a{--a:red}g{--a:blue}g>g{--b:0}.a>g{--a:red}.b{fill:var( --a )}", "1 0 0"),
        (".b{fill:var(--A, red);--a:lime}", "1 0 0"), // In the case they are written
        (".b{fill:rgb(var(--a),0,0);--a:var(--b);--b:255}", "1 0 0"),
        (".b{fill:var(--x, rgb(255, 0, 0))}", "1 0 0"),
        (".b{fill:red}.c{fill:var(--x)}", "0 0 0"), // Of none: as if not given
        (".b{fill:var(--a)}.a{--a:var(--b);--b:red}.b{--b:lime}", "1 0 0"), // Where it is declared
        (".b{fill:red}#i{fill:var(--a);--a:var(--b);--b:var(--a)}", "0 0 0"), // Of each other
        (".b{fill:red!important}#i{fill:lime}", "1 0 0"),
        (".b{FILL:Red ! IMPORTANT}", "1 0 0"),
    ] {
        assert_eq!(styled_fill(style), want, "{style}");
    }
    // Variables that name each other many times do not take long
    let mut style = ".b{--a0:x".to_string();
    for i in 1..12 {
        style += &format!(";--a{i}:{}", format!("var(--a{},)", i - 1).repeat(300));
    }
    let start = Instant::now();
    let svg = format!(r#"<svg><style>{style};fill:var(--a11)}}</style><rect class="b"/></svg>"#);
    assert!(SvgImage::new(&svg).is_err(), "the variables were read");
    assert_eq!(svg_cost(svg.as_bytes(), 10_000), 10_001);
    assert!(start.elapsed() < Duration::from_secs(20), "it took {:?}", start.elapsed());
}

#[test]
fn colors_of_stops_may_be_the_current_color_or_a_variable() {
    for stop in [
        r#"stop-color="currentColor""#,
        r#"style="stop-color:var(--a)""#,
        r#"style="color:red;stop-color:currentcolor""#,
    ] {
        let svg = format!(
            r#"<svg width="10" height="10" color="red" style="--a:red"><g><linearGradient id="g"><stop {stop}/></linearGradient></g><rect width="5" height="5" fill="url(#g)"/></svg>"#
        );
        let (content, _) = drawn(&svg).unwrap();
        assert!(content.starts_with("1 0 0 rg\n"), "{stop} draws {content}");
    }
}

#[test]
fn lengths_have_units_and_percentages() {
    let rect = r#"<rect width="9" height="9""#;
    for (shape, same) in [
        (r#"<rect x="10%" y="10%" width="50%" height="1in"/>"#, r#"<rect x="20" y="10" width="100" height="96"/>"#),
        (
            r#"<g font-size="10"><rect x="1em" width="2ex" height="1rem"/></g>"#,
            r#"<rect x="10" width="10" height="16"/>"#,
        ),
        (r#"<circle cx="3pc" cy="9pt" r="25.4mm"/>"#, r#"<circle cx="48" cy="12" r="96"/>"#),
        (r#"<ellipse cx="9" cy="9" rx="5"/>"#, r#"<circle cx="9" cy="9" r="5"/>"#),
        (r#"<ellipse cx="9" cy="9" rx="-1" ry="5"/>"#, r#"<circle cx="9" cy="9" r="5"/>"#),
        (
            r#"<path d="M0 0H9" stroke="red" style="stroke-width:3pt"/>"#,
            r#"<path d="M0 0H9" stroke="red" stroke-width="4"/>"#,
        ),
        (&format!(r#"{rect} style="transform:translate(5px,10%)"/>"#), r#"<rect x="5" y="10" width="9" height="9"/>"#),
        (
            &format!(r#"{rect} transform="rotate(90)" transform-origin="4.5 4.5"/>"#),
            &format!(r#"{rect} transform="rotate(90 4.5 4.5)"/>"#),
        ),
        (
            &format!(r#"{rect} style="transform:rotate(.25turn);transform-origin:right 50%"/>"#),
            &format!(r#"{rect} transform="rotate(90 200 50)"/>"#),
        ),
        (&format!(r#"{rect}><rect width="99" height="9"/></rect>"#), &format!("{rect}/>")),
    ] {
        let of = |shape: &str| drawn(&format!(r#"<svg width="200" height="100">{shape}</svg>"#)).unwrap().0;
        assert!(of(shape) == of(same) && !of(same).is_empty(), "{shape} draws {}", of(shape));
    }
}

#[test]
fn names_of_characters_over_127() {
    let content = |class: &str| {
        let svg = format!(
            r#"<svg width="10" height="10"><style>.größe#é > .{class}{{fill:red}}</style><g id="é" class="größe"><rect class="日本" width="5" height="5"/></g></svg>"#
        );
        drawn(&svg).unwrap().0
    };
    assert!(content("日本").starts_with("1 0 0 rg\n"));
    assert!(!content("日").contains("1 0 0 rg\n"));
}

#[test]
fn the_most_specific_rule_wins() {
    let (red, lime) = ("{fill:red}", "{fill:lime}");
    for (winner, other) in [
        ("#i", ".b.c"),
        (".b", "svg g g rect"),
        (".b", "rect"),
        ("rect.b", ".b"),
        (".a .b", ".b"),
        ("g rect", "rect"),
        ("rect", "*"),
        ("#i.b", "#i"),
    ] {
        for style in [format!("{winner}{red}{other}{lime}"), format!("{other}{lime}{winner}{red}")] {
            assert_eq!(styled_fill(&style), "1 0 0", "{style:?}");
        }
    }
    // The last of two as specific as each other
    assert_eq!(styled_fill(&format!(".c{lime}.b{red}")), "1 0 0");
}

#[test]
fn at_rules_are_left_out() {
    for style in [
        "@media (prefers-color-scheme: dark) { .b{fill:lime} rect{fill:lime} #i{fill:lime} } rect{fill:red}",
        "@import url(a.css); rect{fill:red}",
        "@charset 'utf-8';@namespace svg url(x);rect{fill:red}",
        "@font-face { font-family: a; src: url(b) } rect{fill:red}",
        "rect{fill:red} @media print { rect{fill:lime}",
        "rect{fill:red",
    ] {
        assert_eq!(styled_fill(style), "1 0 0", "{style:?}");
    }
}

#[test]
fn a_rule_is_for_the_elements_before_it_and_for_stops() {
    let svg = r#"<svg width="10" height="10"><rect width="5" height="5"/><style>rect{fill:red}</style></svg>"#;
    let (content, _) = drawn(svg).unwrap();
    assert!(content.starts_with("1 0 0 rg\n"), "content {content:?}");
    let svg = r##"<svg width="10" height="10"><style>.x{stop-color:red} #g > .y{stop-color:lime}</style><linearGradient id="g"><stop class="x"/><stop offset="1" class="y" stop-color="blue"/></linearGradient><rect width="5" height="5" fill="url(#g)"/></svg>"##;
    let (_, pdf) = drawn(svg).unwrap();
    assert!(pdf.contains("/C0 [ 1 0 0 ] /C1 [ 0 1 0 ]"), "the rules are not for the stops");
    // An element drawn again is in no element of the file: neither in those
    // around it nor in those around the use, as in a browser
    let svg = r##"<svg width="10" height="10"><style>.u rect{fill:red} .d rect{stroke:blue}</style><g class="d"><rect id="r" width="5" height="5"/></g><g class="u"><use href="#r"/></g></svg>"##;
    let (content, _) = drawn(svg).unwrap();
    assert!(!content.contains("1 0 0 rg") && content.matches("h\nB\n").count() == 1, "content {content:?}");
}

/// Selectors of many parts, for elements deep in others
fn compared(selectors: usize, elements: usize) -> String {
    format!(
        "<svg><style>{}x{{fill:red}}</style>{}{}{}</svg>",
        "g g g g g g g g g g rect,".repeat(selectors),
        "<g>".repeat(40),
        "<rect/>".repeat(elements),
        "</g>".repeat(40)
    )
}

#[test]
fn a_value_of_more_than_4096_bytes_is_left_out() {
    for (id, in_rule, in_attribute) in [
        ("x".repeat(4086), "1 0 0", "1 0 0"),
        ("x".repeat(4087), "0 0 1", "0 0 0"),
        ("é".repeat(2043), "1 0 0", "1 0 0"),
        ("é".repeat(2043) + "x", "0 0 1", "0 0 0"),
    ] {
        let value = format!("url(#{id}) red");
        assert_eq!(styled_fill(&format!("rect{{fill:{value}}}")), in_rule);
        for attribute in [format!(r#"fill="{value}""#), format!(r#"style="fill:{value}""#)] {
            let svg = format!(r#"<svg width="10" height="10"><rect width="5" height="5" {attribute}/></svg>"#);
            assert_eq!(drawn(&svg).unwrap().0.split(" rg\n").next().unwrap(), in_attribute);
        }
    }
}

#[test]
fn long_values_are_read_in_little_time() {
    let start = Instant::now();
    let rects = "<rect/>".repeat(20_000);
    for declaration in [
        format!("fill:{}", "a() ".repeat(250_000)),
        format!("stroke-dasharray:{}", "1 ".repeat(500_000)),
        format!("font:{}", "1 ".repeat(500_000)),
    ] {
        let svg = format!("<svg><style>rect{{{declaration}}}</style>{rects}</svg>");
        SvgImage::new_with_text(&svg).unwrap();
        svg_cost(svg.as_bytes(), 1_000_000);
    }
    // Many that are not too long count as more declarations
    let rules = format!("rect{{fill:{}}}", "a() ".repeat(1000)).repeat(40);
    let error = SvgImage::new_with_text(&format!("<svg><style>{rules}</style>{rects}</svg>")).err().unwrap();
    assert!(error.contains("applies more than 5000000 declarations"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(10), "it took {:?}", start.elapsed());
}

#[test]
fn the_comparisons_are_limited() {
    let start = Instant::now();
    let error = SvgImage::new_with_text(&compared(3000, 3000)).err().unwrap();
    assert!(error.contains("compared with its elements more than 50000000 times"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(10), "it took {:?}", start.elapsed());
}

#[test]
fn the_declarations_applied_are_limited() {
    let start = Instant::now();
    let rules = ".a{fill:red}".repeat(2300);
    let svg = format!("<svg><style>{rules}</style>{}</svg>", r#"<rect class="a"/>"#.repeat(2300));
    let error = SvgImage::new_with_text(&svg).err().unwrap();
    assert!(error.contains("applies more than 5000000 declarations"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(30), "it took {:?}", start.elapsed()); // Unoptimized
}

#[test]
fn a_selector_of_more_parts_than_an_element_is_deep_is_left_early() {
    // 4,000,000,000 parts for the elements, had all of them been gone through
    let start = Instant::now();
    let svg = format!("<svg><style>{}{{fill:red}}</style>{}</svg>", "* ".repeat(200_000), "<rect/>".repeat(20_000));
    SvgImage::new_with_text(&svg).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10), "it took {:?}", start.elapsed());
}

#[test]
fn the_opacity_of_a_group_fades_it_as_one() {
    let (content, pdf) = group_pdf(&format!(r#"<g opacity="0.5">{OVERLAP}</g>"#));
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 1);
    assert!(!forms[0].contains(" gs\n") && forms[0].contains("1 0 0 rg\n"), "forms {forms:?}");
    assert_eq!((content.matches(" gs\n").count(), content.matches(" Do\n").count()), (1, 1), "content {content:?}");
    assert!(!content.contains(" rg\n") && !pdf.contains("/SMask") && pdf.contains("/ca 0.5"), "content {content:?}");
}

#[test]
fn the_opacity_of_a_group_for_a_language_has_no_mask() {
    let (_, pdf) = group_pdf(&format!(r#"<g systemLanguage="en" opacity="0.5">{OVERLAP}</g>"#));
    let switch = format!(r#"<switch><g systemLanguage="en" opacity="0.5">{OVERLAP}</g><g/></switch>"#);
    for pdf in [pdf, group_pdf(&switch).1] {
        let forms = forms_of(&pdf);
        assert!(forms.len() == 1 && forms[0].contains("1 0 0 rg\n") && !pdf.contains("/SMask"), "forms {forms:?}");
    }
}

#[test]
fn the_opacity_of_one_shape_is_its_own() {
    let (content, pdf) = group_pdf(
        r#"<g opacity="0.5"><g opacity="0.5"><rect width="50" height="50" stroke="red"/><path d="M0 0" fill="none"/></g></g>"#,
    );
    assert!(forms_of(&pdf).is_empty() && pdf.contains("/ca 0.25"), "content {content:?}");
    assert_eq!(content.matches(" gs\n").count(), 1, "content {content:?}");
}

#[test]
fn an_opacity_and_a_mask_are_one_group() {
    let (content, pdf) = group_pdf(&format!(
        r#"<mask id="m"><rect width="60" height="60" fill="white"/></mask><g opacity="0.5"><g mask="url(#m)" opacity="0.5">{OVERLAP}</g></g>"#
    ));
    assert_eq!((forms_of(&pdf).len(), content.matches(" gs\n").count()), (2, 2), "content {content:?}");
    assert!(pdf.contains("/ca 0.25"));
}

#[test]
fn the_opacity_of_groups_in_groups_and_of_none() {
    let (_, pdf) = group_pdf(&format!(r#"<g opacity="0.5"><g opacity="0.8">{OVERLAP}</g><circle r="9"/></g>"#));
    let forms = forms_of(&pdf);
    assert_eq!(forms.len(), 2);
    assert_eq!((forms[1].matches(" Do\n").count(), forms[1].matches(" gs\n").count()), (1, 1), "forms {forms:?}");
    for opacity in ["0", "0%"] {
        assert_eq!(group_pdf(&format!(r#"<g opacity="{opacity}">{OVERLAP}</g>"#)).0, "");
    }
}

#[test]
fn an_opacity_fades_the_markers_of_a_path_with_it() {
    let (_, pdf) = group_pdf(
        r##"<marker id="k"><rect width="3" height="3" fill="red"/></marker><path d="M10 10L50 50" stroke="blue" marker-end="url(#k)" opacity="0.5"/>"##,
    );
    let forms = forms_of(&pdf);
    assert!(forms.len() == 1 && forms[0].contains("1 0 0 rg\n") && pdf.contains("/ca 0.5"), "forms {forms:?}");
}

#[test]
fn the_opacity_of_a_group_is_the_same_in_each_compliance() {
    let image = SvgImage::new(&format!(r#"<svg width="100" height="100"><g opacity="0.5">{OVERLAP}</g></svg>"#));
    let image = image.unwrap();
    let (content, pdf) = drawn_image(&image, Compliance::PdfUa1).unwrap();
    let (same, archived) = drawn_image(&image, Compliance::PdfA3aUa1).unwrap();
    assert_eq!(content, same);
    assert_eq!(forms_of(&pdf), forms_of(&archived));
}

#[test]
fn the_opacity_of_a_text_and_of_its_spans() {
    let (_, pdf) = group_pdf(r#"<text y="20" opacity="0.5">a<tspan opacity="0.5">b</tspan></text>"#);
    assert!(pdf.contains("/ca 0.5") && pdf.contains("/ca 0.25") && forms_of(&pdf).is_empty());
    // The runs of a text kept for each language are faded once too
    let (_, pdf) = group_pdf(
        r#"<text y="20" opacity="0.5">a<switch><tspan systemLanguage="fr">b</tspan><tspan>c</tspan></switch></text>"#,
    );
    assert!(pdf.contains("/ca 0.5") && !pdf.contains("/ca 0.25") && !pdf.contains("/ca 1"));
}

#[test]
fn a_copy_of_an_image_scaled_leaves_its_groups_as_they_are() {
    let image = SvgImage::new(&format!(r#"<svg width="100" height="100"><g opacity="0.5">{OVERLAP}</g></svg>"#));
    let image = image.unwrap();
    let mut copy = image.deep_clone();
    copy.scale_by(2.0);
    let (_, pdf) = drawn_image(&image, Compliance::PdfUa1).unwrap();
    let (_, scaled) = drawn_image(&copy, Compliance::PdfUa1).unwrap();
    assert!(forms_of(&pdf)[0].contains("\n50 792 l\n") && !forms_of(&pdf)[0].contains("\n100 792 l\n"));
    assert!(forms_of(&scaled)[0].contains("\n100 792 l\n"));
}

#[test]
fn rules_and_groups_cost_what_they_take() {
    let cost = |svg: &str| svg_cost(svg.as_bytes(), 1_000_000);
    // The rules are found by element, wherever the style sheet is
    let points = format!("M0 0{}", " L5 5".repeat(100));
    let marked = |style: &str| {
        cost(&format!(
            r##"<svg><marker id="k"><rect/></marker><g><path d="{points}"/></g><style>{style}</style></svg>"##
        ))
    };
    let plain = marked("");
    for selector in ["path", "g > path", "* path"] {
        assert!(marked(&format!("{selector}{{marker-mid:url(#k)}}")) > plain + 200 * 40, "{selector}");
    }
    for style in ["svg > path{marker-mid:url(#k)}", "path{marker-mid:url(#k)}g path{marker-mid:none}"] {
        assert!((plain..plain + 2).contains(&marked(style)), "{style}"); // With what finding the rules takes
    }
    // A form for a group with an opacity, but not for one shape
    let group =
        |attribute: &str| cost(&format!("<svg><style>.o{{opacity:.5}}</style><g {attribute}><rect/></g></svg>"));
    for attribute in [r#"opacity="0.5""#, r#"class="o""#, r#"style="opacity:50%""#] {
        assert_eq!(group(attribute), group("") + 20, "{attribute}");
    }
    assert_eq!(group(r#"opacity="1""#), group(""));
    assert_eq!(cost(r#"<svg><rect opacity="0.5"/></svg>"#), cost("<svg><rect/></svg>"));
}

#[test]
fn a_style_sheet_that_takes_long_costs_more_than_the_room() {
    let start = Instant::now();
    assert_eq!(svg_cost(compared(3000, 3000).as_bytes(), 10_000), 10_001);
    // Few elements, whose rules are most of the cost
    let few = svg_cost(compared(1, 50).as_bytes(), 10_000);
    assert!(few < 5_000, "{few}");
    assert_eq!(svg_cost(compared(3000, 50).as_bytes(), 10_000), 10_001);
    // Past the limit of the style sheet itself, with room for its cost
    assert_eq!(svg_cost(compared(3000, 3000).as_bytes(), 1 << 40), (1 << 40) + 1);
    assert!(start.elapsed() < Duration::from_secs(10), "it took {:?}", start.elapsed());
}

/// Go's seed of its fuzz test: rules of names, ids, classes and *, in others
/// and in an @media, and groups with an opacity
const SEED: &str = r##"<svg width="50" height="50"><style>@media print{g{fill:red}} g > .a, #b rect.a, *{fill:red;opacity:.5}stop{stop-color:red}</style><g class="a b" id="b" opacity="0.5"><rect class="a" width="9" height="9"/><g><circle r="9" stroke="blue"/><text y="9">a</text></g></g></svg>"##;

#[test]
fn cut_and_broken_styles_do_not_panic() {
    drawn(SEED).unwrap();
    for at in 0..SEED.len() {
        let dropped = format!("{}{}", &SEED[..at], &SEED[(at + 3).min(SEED.len())..]);
        svg_cost(dropped.as_bytes(), 10_000);
        let _ = drawn(&dropped);
    }
    for style in ["@", "@{", "@}", "}", "{", "}{", "é{", "日>é{fill:red}", "/*", "*/", "a,", ",{}", "(", "[a{", ")a{}"]
    {
        styled_fill(style);
    }
}
