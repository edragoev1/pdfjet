//! The drawing API's session (draw_api), as @pdfjet/core/draw calls it:
//! its calls make the same PDF as the engine's objects drawn directly, and
//! what is not right is refused in its words.

use std::sync::{Arc, OnceLock};

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::draw_api::Session;
use pdfjet::paragraph::Paragraph;
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::rect::draw_rect_on;
use pdfjet::text_block::TextBlock;
use pdfjet::text_frame::TextFrame;
use pdfjet::text_line::TextLine;
use serde_json::json;

fn face(name: &str) -> Option<Arc<[u8]>> {
    static FONTS: OnceLock<BuiltinFonts> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            BuiltinFonts::from_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts")).unwrap()
        })
        .face(name)
}

const DATE: &str = "2026-12-13T12:00:00Z";
const UUID: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn the_sessions_calls_draw_as_the_engines_objects() {
    let mut s =
        Session::new(&json!({"title": "Drawn", "language": "en-US"}), face, Some(DATE.into()), Some(UUID.into()))
            .unwrap();
    let font = s.call(&json!({"op": "font", "family": "Plex Sans", "weight": 600})).unwrap()["font"].clone();
    let page = s.call(&json!({"op": "page", "width": 612, "height": 792})).unwrap()["page"].clone();
    s.call(&json!({"op": "textLine", "page": page, "font": font, "size": 18, "text": "Heading", "x": 50, "y": 40,
        "structureType": "H1"}))
        .unwrap();
    let end = s
        .call(&json!({"op": "textBlock", "page": page, "font": font, "size": 12, "text": "A block, underlined.",
            "x": 50, "y": 60, "width": 300, "padding": 5, "borderColor": "blue", "underline": true}))
        .unwrap();
    s.call(&json!({"op": "rect", "page": page, "x": end["x"], "y": end["y"], "width": 20, "height": 20,
        "fillColor": 0xff0000}))
        .unwrap();
    let drawn = joined(s.complete().unwrap());

    let options = PdfOptions {
        compliance: Compliance::PdfA3aUa1,
        create_date: Some(DATE.into()),
        uuid: Some(UUID.into()),
        ..PdfOptions::default()
    };
    let mut pdf = Pdf::new(options);
    pdf.set_title("Drawn");
    pdf.set_language("en-US");
    let font = pdf.add_font(face("IBMPlexSans-SemiBold").unwrap()).unwrap();
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let mut line = TextLine::new(font, 18.0, "Heading");
    line.structure_type = "H1".into();
    line.set_location(50.0, 40.0);
    line.draw_on(&mut pdf.page(page));
    let mut block = TextBlock::new(font, 12.0, "A block, underlined.");
    block.set_location(50.0, 60.0);
    block.set_size(300.0, 0.0);
    block.set_padding(5.0);
    block.set_border_color(0x0000ff);
    block.underline = true;
    let (x, y) = block.draw_on(&mut pdf.page(page));
    draw_rect_on(&mut pdf.page(page), x, y, 20.0, 20.0, 0.0, Some([1.0, 0.0, 0.0]), None, 0.5);
    assert!(drawn == joined(pdf.complete().unwrap()), "the session's PDF is not the engine's objects'");
}

#[test]
fn what_is_not_right_is_refused_in_its_words() {
    let mut s = Session::new(&json!({"title": "t"}), face, None, None).unwrap();
    let refused = |s: &mut Session, op: serde_json::Value| s.call(&op).unwrap_err();
    assert_eq!(
        refused(&mut s, json!({"op": "font", "family": "Plex Sans", "weight": 50})),
        "a weight is from 100 to 900"
    );
    assert!(refused(&mut s, json!({"op": "font", "family": "Plex Serif"})).contains("is not built in"));
    assert_eq!(refused(&mut s, json!({"op": "page", "width": "wide"})), "width: a number");
    assert_eq!(refused(&mut s, json!({"op": "textLine", "page": 0, "font": 0})), "page: not a page of this PDF");
    assert_eq!(refused(&mut s, json!({"op": "flyTo"})), "op: not one, \"flyTo\"");
    let page = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
    assert!(
        refused(&mut s, json!({"op": "rect", "page": page, "borderColor": "#12"})).starts_with("borderColor: a color")
    );
    assert!(Session::new(&json!({"compliance": "PDF_A_1B"}), face, None, None).is_err());
}

/// The kerning of each pair, before each "] TJ", of the PDF's page
fn kernings(pdf: &[u8]) -> Vec<String> {
    let objects = pdfjet::pdf_reader::read_pdf(pdf).unwrap();
    let mut out = Vec::new();
    for o in &objects {
        if let Some(data) = o.get_data() {
            let text = String::from_utf8_lossy(data);
            for piece in text.split("] TJ").filter(|p| p.contains("> Tj\n[")) {
                out.push(piece.rsplit('[').next().unwrap().to_string());
            }
        }
    }
    out
}

#[test]
fn words_in_their_colors_are_kerned_as_one_string() {
    // "To." with "To" in red: the pair o. kerned across the change of color,
    // as Go's drawColoredString (each word kerned alone, a line was drawn
    // wider than it measured)
    let draw = |colors: Option<serde_json::Value>| {
        let mut s = Session::new(&json!({"title": "t"}), face, Some(DATE.into()), Some(UUID.into())).unwrap();
        let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
        s.call(&json!({"op": "kerning", "font": font, "on": true})).unwrap();
        let page = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
        let end = s
            .call(&json!({"op": "textLine", "page": page, "font": font, "size": 24, "text": "To. AVATAR, Ty.",
                "x": 40, "y": 60, "highlightColors": colors}))
            .unwrap();
        (joined(s.complete().unwrap()), end)
    };
    let (plain, plain_end) = draw(None);
    let (colored, colored_end) = draw(Some(json!({"To": "red", "AVATAR": 0x0000ff, "ty": "green"})));
    let k = kernings(&plain);
    assert!(k.len() >= 4, "too few kerned pairs to test: {k:?}");
    assert_eq!(k, kernings(&colored), "the colored line is not kerned as the plain one");
    assert_eq!(plain_end, colored_end);
    let page = String::from_utf8_lossy(&colored).into_owned();
    assert!(page.len() > plain.len(), "the colors are not drawn");
}

#[test]
fn a_footer_counts_the_pages_of_wrapped_rows() {
    // Each row two lines or more in its narrow columns: the pages counted
    // as they are drawn (each row was counted one line, and complete failed
    // with "counted 6 pages and drew 17")
    let mut s = Session::new(&json!({"title": "t"}), face, None, None).unwrap();
    let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
    let rows: Vec<_> =
        (0..300).map(|i| json!([format!("Row {i}"), "a field long enough to wrap in its column"])).collect();
    let drawn = s
        .call(&json!({"op": "bigTable", "headerFont": font, "rowsFont": font, "headerSize": 10, "rowsSize": 10,
            "header": ["Name", "Text"], "rows": rows, "columnWidths": [100, 80], "x": 30, "y": 30,
            "footer": {"text": "Page {page} of {pages}", "font": font, "size": 10}}))
        .unwrap();
    assert!(drawn["pages"].as_array().unwrap().len() > 5);
    // The columns as wide as their widest fields, with no widths given
    let wide = s
        .call(&json!({"op": "bigTable", "headerFont": font, "rowsFont": font, "headerSize": 10, "rowsSize": 10,
            "header": ["Name", "Text"], "rows": [["x", "y"]], "x": 30, "y": 30}))
        .unwrap();
    assert_eq!(wide["pages"].as_array().unwrap().len(), 1);
    let pdf = joined(s.complete().unwrap());
    assert!(pdfjet::pdf_reader::read_pdf(&pdf).is_ok());
}

/// A session of one page and one font, and their numbers
fn one_page() -> (Session, serde_json::Value, serde_json::Value) {
    let mut s = Session::new(&json!({"title": "t"}), face, None, None).unwrap();
    let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
    let page = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
    (s, font, page)
}

#[test]
fn what_would_panic_is_refused_and_the_pdf_goes_on() {
    // Each of these panicked, and a panic in WebAssembly traps the module
    // with every PDF in it (the review of 13 December 2026)
    let (mut s, font, page) = one_page();
    let path = s.call(&json!({"op": "path", "page": page, "points": []})).unwrap();
    assert_eq!(path, json!({"x": 0.0, "y": 0.0}));
    let cell = json!({"text": "a", "font": font});
    let ragged = s.call(&json!({"op": "table", "page": page, "rows": [[cell, cell], []]}));
    assert!(ragged.unwrap_err().contains("each row as many cells as the header"));
    let rows = json!([["1", "2"]]);
    let big = |extra: serde_json::Value| {
        let mut op = json!({"op": "bigTable", "headerFont": font, "rowsFont": font, "headerSize": 9,
            "rowsSize": 9, "header": ["A", "B"], "rows": rows});
        op.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        op
    };
    let widths = s.call(&big(json!({"columnWidths": [100, 100, 100]}))).unwrap_err();
    assert!(widths.contains("2 columns and 3 widths"), "{widths}");
    let percents = s.call(&big(json!({"columnWidthsInPercent": [50]}))).unwrap_err();
    assert!(percents.contains("2 columns and 1 widths"), "{percents}");
    let far = s.call(&big(json!({"alignments": {"4294967295": "right"}}))).unwrap_err();
    assert!(far.contains("no column 4294967295"), "{far}");
    // A line refused for its color writes nothing: the page's marked
    // content stays balanced, and its text tagged
    let line = s.call(&json!({"op": "line", "page": page, "x2": 100, "color": "#12345"}));
    assert!(line.unwrap_err().contains("color"));
    s.call(&json!({"op": "textLine", "page": page, "font": font, "text": "Tagged", "x": 50, "y": 50})).unwrap();
    let pdf = joined(s.complete().unwrap());
    assert!(pdfjet::pdf_reader::read_pdf(&pdf).is_ok());
}

#[test]
fn each_font_is_its_own() {
    // Two Fonts of one face: the kerning of one is not the other's, and a
    // BigTable takes them at two sizes (they were one font)
    let (mut s, a, page) = one_page();
    let b = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
    assert_ne!(a, b);
    s.call(&json!({"op": "kerning", "font": a, "on": true})).unwrap();
    let width = |s: &mut Session, f: &serde_json::Value| {
        s.call(&json!({"op": "metrics", "font": f, "size": 40, "text": "AVATAR"})).unwrap()["width"].as_f64()
    };
    assert!(width(&mut s, &a) < width(&mut s, &b), "kerned narrower");
    s.call(&json!({"op": "bigTable", "headerFont": a, "rowsFont": b, "headerSize": 14, "rowsSize": 10,
        "header": ["A"], "rows": [["1"]], "firstPage": page}))
        .unwrap();
}

#[test]
fn a_text_frame_goes_on_over_pages_as_the_engines_does() {
    // A TextFrame drawn a page at a time, its paragraphs sent once and its
    // number after, makes the PDF of the engine's TextFrame
    let text = "A sentence of a paragraph long enough to wrap over the lines of a narrow frame. ".repeat(8);
    let mut s = Session::new(&json!({"title": "Frame"}), face, Some(DATE.into()), Some(UUID.into())).unwrap();
    let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
    let line = json!({"font": font, "size": 10, "text": text});
    let paragraphs: Vec<_> = (0..12).map(|_| json!({"lines": [line]})).collect();
    let mut op = json!({"op": "textFrame", "paragraphs": paragraphs, "paragraphGap": 6,
        "x": 50, "y": 50, "width": 300, "height": 400});
    let mut drawn_pages = 0;
    loop {
        op["page"] = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
        let r = s.call(&op).unwrap();
        drawn_pages += 1;
        if !r["more"].as_bool().unwrap() {
            break;
        }
        op = json!({"op": "textFrame", "frame": r["frame"], "x": 50, "y": 50, "width": 300, "height": 400});
    }
    assert!(drawn_pages > 1, "the frame took one page");
    let drawn = joined(s.complete().unwrap());

    let options = PdfOptions {
        compliance: Compliance::PdfA3aUa1,
        create_date: Some(DATE.into()),
        uuid: Some(UUID.into()),
        ..PdfOptions::default()
    };
    let mut pdf = Pdf::new(options);
    pdf.set_title("Frame");
    pdf.set_language("en-US");
    let font = pdf.add_font(face("IBMPlexSans-Regular").unwrap()).unwrap();
    let paragraphs = (0..12)
        .map(|_| {
            let mut p = Paragraph::new();
            p.add(TextLine::new(font, 10.0, &text));
            p
        })
        .collect();
    let mut frame = TextFrame::new(paragraphs);
    frame.set_paragraph_gap(6.0);
    frame.set_width(300.0);
    let mut pages = 0;
    while frame.has_more_text() {
        let page = pdf.new_page(612.0, 792.0).unwrap();
        frame.set_location(50.0, 50.0);
        frame.set_height(400.0);
        let mut p = pdf.page(page);
        let fonts = p.fonts;
        frame.draw_on(fonts, Some(&mut p));
        pages += 1;
    }
    assert_eq!(pages, drawn_pages);
    assert!(drawn == joined(pdf.complete().unwrap()), "the session's frame is not the engine's");
}

#[test]
fn a_tables_footer_is_on_each_of_its_pages() {
    // Drawn before its pages are added, which writes them: a footer drawn
    // after drawOn found its pages written
    let (mut s, font, page) = one_page();
    let cell = json!({"font": font, "size": 10, "text": "A row", "borders": [["bottom", true]],
        "borderWidth": 0.5, "borderColor": 0x000000});
    let rows: Vec<_> = (0..120).map(|_| json!([cell, cell])).collect();
    let drawn = s
        .call(&json!({"op": "table", "page": page, "rows": rows, "x": 50, "y": 50, "bottomMargin": 50,
            "steps": [["setColumnWidth", 0, 200], ["setColumnWidth", 1, 200]],
            "footer": {"text": "Page {page} of {pages}", "font": font, "size": 8, "offset": 30}}))
        .unwrap();
    let count = drawn["pages"].as_array().unwrap().len();
    assert!(count > 1, "the table took one page");
    let pdf = joined(s.complete().unwrap());
    assert!(pdfjet::pdf_reader::read_pdf(&pdf).is_ok());
    // A footer in each page's content, which is compressed
    let mut footers = 0;
    let mut rest = &pdf[..];
    while let Some(at) = rest.windows(7).position(|w| w == b"stream\n") {
        let data = &rest[at + 7..];
        let end = data.windows(9).position(|w| w == b"endstream").unwrap();
        if let Ok(content) = pdfjet::inflate::zlib_inflate(&data[..end], 1 << 24, &|| "too long".into()) {
            footers += String::from_utf8_lossy(&content).matches("/Subtype /Footer").count();
        }
        rest = &data[end + 9..];
    }
    assert_eq!(footers, count, "a footer on each of the table's pages");
}

#[test]
fn cells_of_a_style_sent_once_draw_as_cells_sent_whole() {
    // A cell [style, text] is its style's cell with its text: the table's
    // PDF the same, byte for byte, as with each cell sent whole
    let draw = |shared: bool| {
        let mut s = Session::new(&json!({"title": "Cells"}), face, Some(DATE.into()), Some(UUID.into())).unwrap();
        let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
        let page = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
        let header = json!({"font": font, "size": 9, "backgroundColor": 0xe6e6e6, "borders": [["all", false],
            ["bottom", true]], "borderWidth": 0.5, "padding": {"top": 3, "bottom": 3, "left": 3, "right": 3}});
        let right = json!({"font": font, "size": 9, "alignment": "right", "borders": [["all", false],
            ["bottom", true]], "borderWidth": 0.5});
        let texts: Vec<[String; 2]> = (0..200)
            .map(|i| [format!("Row {i}"), format!("{}.00", i * 7)])
            .chain([["Name".into(), "Amount".into()]])
            .collect();
        let (header_texts, row_texts) = texts.split_last().unwrap();
        let whole = |style: &serde_json::Value, text: &str| {
            let mut c = style.clone();
            c["text"] = json!(text);
            c
        };
        let rows: Vec<_> = if shared {
            std::iter::once(json!([[0, header_texts[0]], [0, header_texts[1]]]))
                .chain(row_texts.iter().map(|[a, b]| json!([[1, a], [2, b]])))
                .collect()
        } else {
            std::iter::once(json!([whole(&header, &header_texts[0]), whole(&header, &header_texts[1])]))
                .chain(row_texts.iter().map(|[a, b]| {
                    json!([
                        whole(
                            &json!({"font": font, "size": 9, "borders": [["all", false], ["bottom", true]],
                        "borderWidth": 0.5}),
                            a
                        ),
                        whole(&right, b)
                    ])
                }))
                .collect()
        };
        let styles = json!([header, {"font": font, "size": 9, "borders": [["all", false], ["bottom", true]],
            "borderWidth": 0.5}, right]);
        let mut op = json!({"op": "table", "page": page, "rows": rows, "x": 50, "y": 50, "bottomMargin": 50,
            "steps": [["setColumnWidth", 0, 200], ["setColumnWidth", 1, 100]]});
        if shared {
            op["styles"] = styles;
        }
        s.call(&op).unwrap();
        joined(s.complete().unwrap())
    };
    assert!(draw(true) == draw(false), "the cells of styles sent once drew another PDF");
    // A style that is not one is refused in its words
    let (mut s, font, page) = one_page();
    let e =
        s.call(&json!({"op": "table", "page": page, "styles": [{"font": font}], "rows": [[[1, "A"]]]})).unwrap_err();
    assert!(e.contains("[style, text]"), "{e}");
}

#[test]
fn a_text_frames_paragraph_is_not_an_artifact() {
    // A paragraph is an element of the structure, which an artifact is not:
    // refused, as a line of it, with what to draw instead
    let (mut s, font, page) = one_page();
    let line = json!({"font": font, "size": 10, "text": "Page 1"});
    for paragraph in [
        json!({"lines": [line], "structureType": "Artifact"}),
        json!({"lines": [{"font": font, "size": 10, "text": "Page 1", "structureType": "Artifact"}]}),
    ] {
        let e = s.call(&json!({"op": "textFrame", "page": page, "paragraphs": [paragraph]})).unwrap_err();
        assert!(e.contains("not an Artifact"), "{e}");
    }
    s.call(&json!({"op": "textFrame", "page": page, "paragraphs": [{"lines": [line]}]})).unwrap();
    assert!(pdfjet::pdf_reader::read_pdf(&joined(s.complete().unwrap())).is_ok());
}

/// The word processor's layout, a list's label and a joined line, sent to the
/// session, make the PDF of the engine's TextFrame, and its first row's ascent
#[test]
fn a_frame_in_the_word_processors_layout_is_the_engines() {
    let mut s = Session::new(&json!({"title": "Frame"}), face, Some(DATE.into()), Some(UUID.into())).unwrap();
    let font = s.call(&json!({"op": "font", "family": "Plex Sans"})).unwrap()["font"].clone();
    let line = |size: u32, text: &str| json!({"font": font, "size": size, "text": text});
    let mut joined_line = line(12, "joined");
    joined_line["joined"] = json!(true);
    let page = s.call(&json!({"op": "page"})).unwrap()["page"].clone();
    let r = s
        .call(&json!({"op": "textFrame", "page": page, "x": 50, "y": 50, "width": 200,
            "wordProcessorLayout": true, "firstRowAscent": 40, "paragraphs": [
                {"structureType": "H1", "lines": [line(20, "A heading")]},
                {"lines": [line(12, "Its text, "), joined_line]},
                {"lines": [line(12, "an item of a list")], "listLabel": line(12, "1."), "listIndent": 20}]}))
        .unwrap();
    let drawn = joined(s.complete().unwrap());

    let options = PdfOptions {
        compliance: Compliance::PdfA3aUa1,
        create_date: Some(DATE.into()),
        uuid: Some(UUID.into()),
        ..PdfOptions::default()
    };
    let mut pdf = Pdf::new(options);
    pdf.set_title("Frame");
    pdf.set_language("en-US");
    let font = pdf.add_font(face("IBMPlexSans-Regular").unwrap()).unwrap();
    let paragraph = |size: f64, text: &str| {
        let mut p = Paragraph::new();
        p.add(TextLine::new(font, size, text));
        p
    };
    let mut heading = paragraph(20.0, "A heading");
    heading.set_structure_type("H1");
    let mut body = paragraph(12.0, "Its text, ");
    body.add_joined(TextLine::new(font, 12.0, "joined"));
    let mut item = paragraph(12.0, "an item of a list");
    item.set_list_label(TextLine::new(font, 12.0, "1."), 20.0);
    let mut frame = TextFrame::new(vec![heading, body, item]);
    frame.set_word_processor_layout(true);
    frame.set_first_row_ascent(40.0);
    frame.set_location(50.0, 50.0);
    frame.set_width(200.0);
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let mut p = pdf.page(page);
    let fonts = p.fonts;
    frame.draw_on(fonts, Some(&mut p));
    let needs = frame.get_first_row_ascent();
    assert!(needs > 0.0 && needs < 40.0, "{needs}");
    assert_eq!(r["firstRowAscent"].as_f64(), Some(needs));
    assert!(drawn == joined(pdf.complete().unwrap()), "the session's frame is not the engine's");
}

#[test]
fn a_text_in_a_masked_group_is_drawn_without_a_font_given() {
    let mut s = Session::new(&json!({"title": "Drawn"}), face, Some(DATE.into()), Some(UUID.into())).unwrap();
    let page = s.call(&json!({"op": "page", "width": 612, "height": 792})).unwrap()["page"].clone();
    let svg = br#"<svg width="100" height="50"><mask id="m"><rect width="50" height="50" fill="white"/></mask><g mask="url(#m)"><text y="20">Text</text></g></svg>"#;
    let svg = s.add_svg(svg).unwrap()["svg"].clone();
    s.call(&json!({"op": "svg", "page": page, "svg": svg, "altDescription": "A text"})).unwrap();
    s.complete().unwrap();
}
