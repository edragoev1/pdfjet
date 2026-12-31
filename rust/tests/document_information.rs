//! The title, author, subject, keywords and creator of a PDF: in its
//! information dictionary and its XMP metadata, which say the same.
use pdfjet::draw_api::Session;
use pdfjet::pdf::{Pdf, PdfOptions, joined};
use serde_json::json;

fn drawn(set: impl FnOnce(&mut Pdf)) -> String {
    let mut pdf = Pdf::new(PdfOptions { compression: false, ..PdfOptions::default() });
    pdf.set_title("Terms");
    set(&mut pdf);
    pdf.new_page(612.0, 792.0).unwrap();
    String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned()
}

#[test]
fn the_metadata_and_the_information_dictionary_say_the_same() {
    let pdf = drawn(|pdf| {
        pdf.set_author("A & B");
        pdf.set_subject("Terms <2027>");
        pdf.set_keywords("terms, service");
        pdf.set_creator("Office");
    });
    for xml in [
        "<dc:creator><rdf:Seq><rdf:li>A &amp; B</rdf:li></rdf:Seq></dc:creator>",
        "<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">Terms &lt;2027&gt;</rdf:li></rdf:Alt></dc:description>",
        "<pdf:Keywords>terms, service</pdf:Keywords>",
        "<xmp:CreatorTool>Office</xmp:CreatorTool>",
    ] {
        assert!(pdf.contains(xml), "{xml}");
    }
    for (key, value) in
        [("Author", "A & B"), ("Subject", "Terms <2027>"), ("Keywords", "terms, service"), ("Creator", "Office")]
    {
        let at = pdf.rfind(&format!("/{key} ")).expect(key);
        assert!(
            pdf[at..].starts_with(&format!("/{key} {}", pdfjet::pdf::text_string_of(value))),
            "{}",
            &pdf[at..at + 90]
        );
    }
}

#[test]
fn what_is_not_set_or_empty_is_left_out() {
    let pdf = drawn(|pdf| pdf.set_author(""));
    for absent in ["/Author", "/Subject", "/Keywords", "/Creator", "dc:creator", "dc:description", "xmp:CreatorTool"] {
        assert!(!pdf.contains(absent), "{absent}");
    }
}

#[test]
fn the_drawing_api_takes_them_when_made_and_after() {
    let mut s = Session::new(&json!({"title": "T", "author": "First"}), |_| None, None, None).unwrap();
    s.call(&json!({"op": "info", "author": "Second", "creator": "Office"})).unwrap();
    s.call(&json!({"op": "page", "width": 612, "height": 792})).unwrap();
    let pdf = String::from_utf8_lossy(&joined(s.complete().unwrap())).into_owned();
    assert!(pdf.contains(&format!("/Author {}", pdfjet::pdf::text_string_of("Second"))));
    assert!(!pdf.contains("First") && pdf.contains("<xmp:CreatorTool>Office</xmp:CreatorTool>"));
}
