//! A line chart is no taller than a page's room: its default height, three
//! quarters of its width, made smaller on a landscape page, and a height
//! given taller than the room refused (23 December 2026: drawn over the
//! bottom margin, into the footer)

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::flow::write_json;
use pdfjet::pdf::PdfOptions;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

fn face(name: &str) -> Result<Arc<[u8]>, String> {
    static FONTS: OnceLock<BuiltinFonts> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        BuiltinFonts::from_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts")).unwrap()
    });
    fonts.face(name).ok_or_else(|| format!("the font {name} is not here"))
}

fn pdf(chart: Value) -> Result<Vec<u8>, String> {
    let doc = json!({
        "title": "A chart",
        "language": "en",
        "page": { "size": "Letter", "orientation": "landscape", "margins": [54, 54, 54, 54] },
        "content": [chart, { "paragraph": "After the chart." }],
    });
    let json = serde_json::to_vec(&doc).unwrap();
    write_json(&json, &HashMap::new(), &HashMap::new(), &face, &HashMap::new(), PdfOptions::default())
        .map(|pieces| pieces.concat())
}

fn chart() -> Value {
    json!({ "lineChart": "Sales", "categories": ["Jan", "Feb", "Mar"],
        "lines": [{ "name": "Online", "values": [1, 2, 3] }] })
}

#[test]
fn a_line_chart_is_no_taller_than_a_pages_room() {
    // 684 points wide: three quarters, 513, more than the room of 504
    if let Err(e) = pdf(chart()) {
        panic!("{e}");
    }
    let mut tall = chart();
    tall["height"] = json!(600);
    let e = pdf(tall).unwrap_err();
    assert!(e.contains("taller than a page's room"), "{e}");
    let mut fits = chart();
    fits["height"] = json!(504);
    assert!(pdf(fits).is_ok());
}
