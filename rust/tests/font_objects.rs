//! Fonts of one face share one font object: one Type0 font, named once in
//! the resources, whichever Font draws (14 December 2026: each Font of the
//! same face wrote a Type0 font of its own, about 190 bytes more for each).

use std::sync::Arc;

use pdfjet::pdf::{Pdf, PdfOptions, joined};
use pdfjet::text_line::TextLine;

fn face(name: &str) -> Arc<[u8]> {
    std::fs::read(format!("{}/fonts/IBMPlexSans/{name}.otf", env!("CARGO_MANIFEST_DIR"))).unwrap().into()
}

// The PDF of a line drawn with each face named, each a Font of its own
fn pdf_of(faces: &[&str]) -> String {
    let mut pdf = Pdf::new(PdfOptions::default());
    pdf.set_title("Fonts");
    pdf.set_language("en-US");
    let page = pdf.new_page(612.0, 792.0).unwrap();
    for (i, name) in faces.iter().enumerate() {
        let font = pdf.add_font(face(name)).unwrap();
        let mut line = TextLine::new(font, 10.0 + i as f64, &format!("Line {i}"));
        line.set_location(50.0, 50.0 + 30.0 * i as f64);
        line.draw_on(&mut pdf.page(page));
    }
    String::from_utf8_lossy(&joined(pdf.complete().unwrap())).into_owned()
}

fn count(pdf: &str, what: &str) -> usize {
    pdf.matches(what).count()
}

// The entries of the /Font resources
fn resources(pdf: &str) -> usize {
    let fonts = pdf.split("/Font\n<<\n").nth(1).unwrap();
    fonts[..fonts.find(">>").unwrap()].lines().count()
}

#[test]
fn fonts_of_one_face_share_one_object() {
    let pdf = pdf_of(&["IBMPlexSans-Regular", "IBMPlexSans-Regular", "IBMPlexSans-Regular"]);
    assert_eq!(count(&pdf, "/Subtype /Type0"), 1);
    assert_eq!(count(&pdf, "/Type /FontDescriptor"), 1);
    assert_eq!(resources(&pdf), 1, "named once in the resources");
}

#[test]
fn fonts_of_two_faces_have_two_objects() {
    let pdf = pdf_of(&["IBMPlexSans-Regular", "IBMPlexSans-Bold", "IBMPlexSans-Regular"]);
    assert_eq!(count(&pdf, "/Subtype /Type0"), 2);
    assert_eq!(count(&pdf, "/Type /FontDescriptor"), 2);
    assert_eq!(resources(&pdf), 2);
}
