//! The structure elements of a compressed PDF packed in object streams, and
//! its cross-reference table a stream: read back, the same objects as the
//! same document uncompressed, where each is an object of the file's own;
//! more than one object stream for a long table; and in an encrypted PDF,
//! the strings of the packed elements readable once the PDF is opened, the
//! object stream encrypted, not each string in it (ISO 32000-1, 7.6.1).
use std::collections::HashMap;
use std::sync::Arc;

use pdfjet::flow::write_json;
use pdfjet::pdf::{PdfOptions, joined};
use pdfjet::pdf_obj::PdfObj;
use pdfjet::pdf_reader::read_pdf;

fn fonts(name: &str) -> Result<Arc<[u8]>, String> {
    let family = name.split('-').next().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
}

fn options(compression: bool) -> PdfOptions {
    PdfOptions {
        compression,
        create_date: Some("2026-01-01T00:00:00Z".into()),
        uuid: Some("00000000-0000-0000-0000-000000000000".into()),
        ..PdfOptions::default()
    }
}

/// A heading, a paragraph in French and a table of 150 rows: more than 400
/// structure elements
fn document(compression: bool) -> Vec<u8> {
    let rows: Vec<String> = (0..150).map(|i| format!(r#"["Row {i}", "{}"]"#, i * 7)).collect();
    let doc = format!(
        r#"{{"title": "Packed", "language": "en-US", "content": [
            {{"heading": "A long table", "level": 1}},
            {{"paragraph": "Un paragraphe en français.", "language": "fr-CA"}},
            {{"table": {{"columns": [{{"width": 1}}, {{"width": 1}}], "header": ["Name", "Value"],
                "rows": [{}]}}}}]}}"#,
        rows.join(",")
    );
    let none = HashMap::new();
    joined(write_json(doc.as_bytes(), &none, &none, &fonts, &HashMap::new(), options(compression)).unwrap())
}

/// The structure elements, each its tokens after "N 0 obj", with each
/// reference written as what it is to: the element's structure type, or the
/// page's place among the pages; sorted. The numbers of the objects are
/// not the same packed and plain: an object stream takes a number
fn elements(objects: &[PdfObj]) -> Vec<Vec<String>> {
    let tokens = |o: &PdfObj| -> Vec<String> {
        o.dict()[3..].iter().map(|t| String::from_utf8_lossy(t).into_owned()).filter(|t| t != "endobj").collect()
    };
    let dicts: HashMap<i64, Vec<String>> = objects
        .iter()
        .filter(|o| o.dict().len() > 3 && o.stream().is_none())
        .map(|o| (o.number(), tokens(o)))
        .collect();
    let mut pages: Vec<i64> = dicts
        .iter()
        .filter(|(_, d)| d.windows(2).any(|w| w[0] == "/Type" && w[1] == "/Page"))
        .map(|(&n, _)| n)
        .collect();
    pages.sort();
    let what = |n: i64| -> String {
        if let Some(i) = pages.iter().position(|&p| p == n) {
            return format!("page {i}");
        }
        match dicts.get(&n) {
            Some(d) if d.len() > 2 && d[1] == "/S" => d[2].clone(),
            _ => "object".into(),
        }
    };
    let mut all: Vec<Vec<String>> = dicts
        .values()
        .filter(|d| d.len() > 2 && d[1] == "/S")
        .map(|d| {
            let mut out = Vec::new();
            let mut i = 0;
            while i < d.len() {
                if i + 2 < d.len()
                    && d[i + 2] == "R"
                    && d[i + 1] == "0"
                    && let Ok(n) = d[i].parse::<i64>()
                {
                    out.push(what(n));
                    i += 3;
                } else {
                    out.push(d[i].clone());
                    i += 1;
                }
            }
            out
        })
        .collect();
    all.sort();
    all
}

fn count(pdf: &[u8], text: &str) -> usize {
    pdf.windows(text.len()).filter(|w| *w == text.as_bytes()).count()
}

#[test]
fn packed_objects_read_back_as_the_objects_written_plain() {
    let (packed, plain) = (document(true), document(false));
    assert!(count(&packed, "/Type /ObjStm") >= 2, "more than 200 elements, more than one object stream");
    assert_eq!(count(&packed, "/Type /XRef"), 1, "a cross-reference stream");
    assert_eq!(count(&packed, "\nxref\n"), 0, "and no table");
    assert_eq!(count(&plain, "/Type /ObjStm") + count(&plain, "/Type /XRef"), 0, "plain, as before");
    assert!(packed.len() * 2 < plain.len(), "{} bytes packed, {} plain", packed.len(), plain.len());

    let (a, b) = (elements(&read_pdf(&packed).unwrap()), elements(&read_pdf(&plain).unwrap()));
    assert!(b.len() > 400, "{} structure elements", b.len());
    assert_eq!(a.len(), b.len(), "as many elements");
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x, y);
    }
}

#[cfg(feature = "encryption")]
#[test]
fn an_encrypted_pdf_encrypts_the_object_stream_not_its_strings() {
    use pdfjet::encryption::user_access::PRINT;
    use pdfjet::pdf::{Compliance, Pdf};
    use pdfjet::pdf_reader::read_pdf_with_password;
    use pdfjet::svg::draw_svg_on;
    use pdfjet::svg_image::SvgImage;

    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..options(true) });
    pdf.set_encryption("user", "owner", PRINT).unwrap();
    pdf.set_title("Encrypted and packed");
    let page = pdf.new_page(612.0, 792.0).unwrap();
    let mut image = SvgImage::new(r#"<svg width="10" height="10"><rect width="10" height="10"/></svg>"#).unwrap();
    image.set_location(72.0, 72.0);
    draw_svg_on(&mut pdf.page(page), &image, "A black square", "fr-CA", None, None).unwrap();
    let bytes = joined(pdf.complete().unwrap());
    assert_eq!(count(&bytes, "/Type /ObjStm"), 1);
    assert_eq!(count(&bytes, "A black square"), 0, "the alternate text is not in the file as it is");

    let objects = read_pdf_with_password(&bytes, "user").unwrap();
    let figure = objects.iter().find(|o| o.get_value("/S") == b"/Figure").expect("the Figure");
    let alt: String = "A black square".encode_utf16().map(|u| format!("{u:04x}")).collect();
    let got = String::from_utf8(figure.get_value("/Alt")).unwrap().to_lowercase();
    assert!(got == format!("<feff{alt}>") || got == "(a black square)", "the Alt read back: {got}");
    // The document's language, a string of the element too
    assert_eq!(String::from_utf8(figure.get_value("/Lang")).unwrap().to_lowercase(), "<656e2d5553>", "en-US");
}
