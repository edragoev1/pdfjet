//! The extension point of PDFjet's JSON (flow.rs), as PDFjet Pro will use
//! it: a key of its own, an attached file and a description of its own in
//! the metadata, its extension schemas one list with the core's PDF/UA one.
//! With the extension the document is written; without it, its key is
//! refused, and so is a key of neither.

use pdfjet::flow::{Extension, write_json, write_json_with};
use pdfjet::pdf::{Pdf, PdfOptions, joined};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

const DESCRIPTION: &str = "<rdf:Description rdf:about=\"\"\n    xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\"\n    xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\"\n    xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n  <pdfaExtension:schemas>\n    <rdf:Bag>\n      <rdf:li rdf:parseType=\"Resource\">\n        <pdfaSchema:namespaceURI>urn:example:test#</pdfaSchema:namespaceURI>\n        <pdfaSchema:prefix>test</pdfaSchema:prefix>\n        <pdfaSchema:schema>A test schema</pdfaSchema:schema>\n        <pdfaSchema:property>\n          <rdf:Seq>\n            <rdf:li rdf:parseType=\"Resource\">\n              <pdfaProperty:category>external</pdfaProperty:category>\n              <pdfaProperty:description>The name of the file</pdfaProperty:description>\n              <pdfaProperty:name>DocumentFileName</pdfaProperty:name>\n              <pdfaProperty:valueType>Text</pdfaProperty:valueType>\n            </rdf:li>\n          </rdf:Seq>\n        </pdfaSchema:property>\n      </rdf:li>\n    </rdf:Bag>\n  </pdfaExtension:schemas>\n</rdf:Description>\n<rdf:Description rdf:about=\"\" xmlns:test=\"urn:example:test#\">\n  <test:DocumentFileName>invoice.xml</test:DocumentFileName>\n</rdf:Description>";

fn apply(
    doc: &Value,
    pdf: &mut Pdf,
    _files: &HashMap<String, Vec<u8>>,
    _foot: Option<&pdfjet::flow::Foot>,
) -> Result<(), String> {
    let number = doc["invoice"]["number"].as_str().ok_or("invoice.number: the invoice's number")?;
    let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<invoice number=\"{number}\"/>\n");
    pdf.add_associated_file("invoice.xml", xml.as_bytes(), "text/xml", "/Alternative", "The invoice, as XML");
    pdf.add_metadata(DESCRIPTION);
    Ok(())
}

static EXTENSION: Extension =
    Extension { keys: &["invoice"], apply, prepare: None, foot: None, template: None, fonts: None };

fn fonts(name: &str) -> Result<Arc<[u8]>, String> {
    let family = name.split('-').next().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join(format!("fonts/{family}/{name}.otf"))).map(Into::into).map_err(|e| e.to_string())
}

const DOC: &str = r#"{ "title": "Invoice 7", "language": "en", "invoice": { "number": "7" }, "content": [{ "paragraph": "Invoice 7" }] }"#;

#[test]
fn extension_writes_its_part() {
    let none = HashMap::new();
    let pdf = joined(
        write_json_with(DOC.as_bytes(), &none, &none, &fonts, &HashMap::new(), PdfOptions::default(), Some(&EXTENSION))
            .unwrap(),
    );
    if let Ok(out) = std::env::var("EXTENSION_PDF") {
        std::fs::write(out, &pdf).unwrap();
    }
    let text = String::from_utf8_lossy(&pdf);
    // The XMP: one list of extension schemas, the PDF/UA one put in it
    // The document's metadata, not a font's: the packet of its PDF/UA part
    let xmp = text.split("<x:xmpmeta").find(|p| p.contains("<pdfuaid:part>")).unwrap();
    let xmp = &xmp[..xmp.find("</x:xmpmeta>").unwrap()];
    assert_eq!(xmp.matches("<pdfaExtension:schemas>").count(), 1);
    assert!(xmp.contains("<pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix>"));
    assert!(xmp.contains("<pdfaSchema:prefix>test</pdfaSchema:prefix>"));
    assert!(xmp.contains("<test:DocumentFileName>invoice.xml</test:DocumentFileName>"));
    assert!(text.contains("/AFRelationship /Alternative"));
}

#[test]
fn without_it_its_key_is_refused() {
    let none = HashMap::new();
    let err = write_json(DOC.as_bytes(), &none, &none, &fonts, &HashMap::new(), PdfOptions::default()).unwrap_err();
    assert!(err.starts_with("invoice: e-invoices"), "{err}");
    let typo = r#"{ "title": "t", "language": "en", "contnet": [] , "content": [{ "paragraph": "x" }] }"#;
    let err = write_json(typo.as_bytes(), &none, &none, &fonts, &HashMap::new(), PdfOptions::default()).unwrap_err();
    assert!(err.starts_with("contnet: not a key of the document"), "{err}");
}

// ---- The template hook and Measure ----

use pdfjet::draw::Measure;
use pdfjet::flow::Placed;
use std::sync::atomic::{AtomicUsize, Ordering};

static APPLIED: AtomicUsize = AtomicUsize::new(0);

fn counting_apply(
    doc: &Value,
    pdf: &mut Pdf,
    files: &HashMap<String, Vec<u8>>,
    foot: Option<&pdfjet::flow::Foot>,
) -> Result<(), String> {
    APPLIED.fetch_add(1, Ordering::SeqCst);
    apply(doc, pdf, files, foot)
}

fn placed(
    doc: &Value,
    _files: &HashMap<String, Vec<u8>>,
    _fonts: pdfjet::draw::FontLoader,
) -> Result<Option<Placed>, String> {
    let Some(title) = doc.get("template").and_then(Value::as_str) else { return Ok(None) };
    let page = serde_json::json!({ "size": "letter.portrait", "elements": [{ "id": "t", "type": "text", "x": 72, "y": 72, "font": "IBMPlexSans-Regular", "size": 12, "text": "Placed" }] });
    Ok(Some(Placed {
        document: serde_json::json!({ "pages": [page], "images": {} }),
        title: title.to_string(),
        language: "en".into(),
    }))
}

static TEMPLATES: Extension = Extension {
    keys: &["invoice"],
    apply: counting_apply,
    prepare: None,
    foot: None,
    template: Some(placed),
    fonts: None,
};

/// A placed document is written as one of content is: refused without a
/// title, its attachments checked first, and the extension's apply only
/// for a document of its keys
#[test]
fn a_placed_document_is_written_as_one_of_content() {
    let none = HashMap::new();
    let write = |doc: &str| {
        write_json_with(doc.as_bytes(), &none, &none, &fonts, &HashMap::new(), PdfOptions::default(), Some(&TEMPLATES))
            .map(joined)
    };
    APPLIED.store(0, Ordering::SeqCst);
    let pdf = write(r#"{ "template": "Placed" }"#).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/GTS_PDFA1"), "PDF/A");
    assert_eq!(APPLIED.load(Ordering::SeqCst), 0, "apply without its keys");
    write(r#"{ "template": "Placed", "invoice": { "number": "7" } }"#).unwrap();
    assert_eq!(APPLIED.load(Ordering::SeqCst), 1, "apply with its keys");
    assert_eq!(
        write(r#"{ "template": " " }"#).unwrap_err(),
        "the document needs its title, for screen readers (PDF/UA)"
    );
    let err = write(r#"{ "template": "Placed", "attachments": [{ "file": "nope", "name": "a.txt" }] }"#).unwrap_err();
    assert!(err.starts_with("attachments"), "{err}");
}

/// Measure asks the loader only for names of fonts, never paths, and a
/// font refused leaves what it has loaded
#[test]
fn measure_asks_the_loader_only_for_font_names() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let counting = |name: &str| {
        ASKED.fetch_add(1, Ordering::SeqCst);
        fonts(name)
    };
    let mut measure = Measure::new(&counting);
    for bad in ["../../etc/passwd", "IBMPlexSans/../../x", "Plain", ""] {
        assert!(
            measure.text_height(bad, 12.0, 0.0, "x", 100.0, 0.0).unwrap_err().starts_with("there is no font"),
            "{bad}"
        );
    }
    assert_eq!(ASKED.load(Ordering::SeqCst), 0);
    let table = |font: &str| {
        serde_json::json!({
            "id": "t", "type": "table", "font": "IBMPlexSans-Regular", "headerFont": font, "size": 10, "headerSize": 10,
            "columns": [{ "header": "A", "width": 100 }], "rows": [["x"]]
        })
    };
    let height = measure.table_height(&table("IBMPlexSans-Bold")).unwrap();
    let asked = ASKED.load(Ordering::SeqCst);
    assert!(measure.table_height(&table("../x")).is_err());
    assert_eq!(measure.table_height(&table("IBMPlexSans-Bold")).unwrap(), height);
    assert_eq!(ASKED.load(Ordering::SeqCst), asked, "the fonts loaded are kept");
}
