//! A donut chart stays inside the width it is in and a page's room: its
//! circle made smaller for the names beside it, or for a short page; a
//! diameter given too tall for a page refused; and its slices' names and
//! percentages are its description.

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

/// The document of one chart, on a page of the size with margins of 54
fn pdf(size: Value, chart: Value) -> Result<Vec<u8>, String> {
    let doc = json!({
        "title": "A chart",
        "language": "en",
        "page": { "size": size, "margins": [54, 54, 54, 54] },
        "content": [chart],
    });
    let json = serde_json::to_vec(&doc).unwrap();
    write_json(&json, &HashMap::new(), &HashMap::new(), &face, &HashMap::new(), PdfOptions::default())
        .map(|pieces| pieces.concat())
}

fn chart(more: Value) -> Value {
    let mut chart = json!({ "donutChart": "Fruit sold", "subtitle": "this week", "slices": [
        { "name": "Apples and pears from the north", "value": 45 },
        { "name": "Oranges and lemons from the south", "value": 55 },
    ] });
    for (key, value) in more.as_object().unwrap() {
        chart[key] = value.clone();
    }
    chart
}

#[test]
fn the_circle_is_made_smaller_for_the_names_and_for_the_page() {
    for size in [json!("Letter"), json!([612, 260]), json!([300, 500])] {
        for more in [json!({}), json!({ "legend": true }), json!({ "hole": 0, "align": "right" })] {
            if let Err(e) = pdf(size.clone(), chart(more.clone())) {
                panic!("{size} {more}: {e}");
            }
        }
    }
    // As wide as the page: the names take their room from the circle
    assert!(pdf(json!("Letter"), chart(json!({ "diameter": 504 }))).is_ok());
}

#[test]
fn a_chart_without_room_is_refused() {
    let e = pdf(json!([612, 260]), chart(json!({ "diameter": 200 }))).unwrap_err();
    assert!(e.contains("diameter: the chart is") && e.contains("taller than a page's room"), "{e}");
    let e = pdf(json!([200, 500]), chart(json!({}))).unwrap_err();
    assert!(e.contains("has no room") && e.contains("\"legend\": true"), "{e}");
    assert!(pdf(json!([200, 500]), chart(json!({ "legend": true }))).is_ok());
}

#[test]
fn what_is_not_a_donut_chart_is_refused() {
    for (more, why) in [
        (json!({ "slices": [] }), "slices: the slices, a list of"),
        (json!({ "slices": [{ "name": "a", "value": 0 }] }), "no value above 0"),
        (json!({ "slices": [{ "name": "a", "value": -1 }] }), "slices[0].value: a number from 0"),
        (json!({ "slices": [{ "value": 1 }] }), "slices[0].name: a string"),
        (json!({ "slices": [{ "name": "a", "value": 1, "color": "red" }] }), "slices[0].color: a color"),
        (json!({ "hole": 1 }), "hole: its share of the circle"),
        (json!({ "legend": 1 }), "legend: true or false"),
        (json!({ "diameter": -5 }), "diameter: points"),
    ] {
        let e = pdf(json!("Letter"), chart(more)).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}
