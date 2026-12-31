//! The JSON's "weight" and "width" of the built-in families, their faces
//! instances of the variable fonts as the WebAssembly module makes them
//! (wasm.rs's bundled_face): BuiltinFonts of fonts/IBMPlexSansVar and
//! fonts/CascadiaMonoVar, of the faces' names builtin_faces makes.

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::flow::write_json;
use pdfjet::pdf::PdfOptions;
use pdfjet::pdf_reader::read_pdf;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The faces of the variable fonts of fonts/, as the module's
fn variable_face(name: &str) -> Result<Arc<[u8]>, String> {
    static FONTS: OnceLock<BuiltinFonts> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        BuiltinFonts::from_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts")).unwrap()
    });
    fonts.face(name).ok_or_else(|| format!("the font {name} is not here"))
}

/// The base fonts of the PDF's Type 0 fonts, their subset tags taken off
fn base_fonts(json: &str) -> Vec<String> {
    let pieces = write_json(
        json.as_bytes(),
        &HashMap::new(),
        &HashMap::new(),
        &variable_face,
        &HashMap::new(),
        PdfOptions::default(),
    )
    .unwrap();
    let objects = read_pdf(&pieces.concat()).unwrap();
    let mut names: Vec<String> = objects
        .iter()
        .filter(|o| o.get_value("/Subtype") == b"/Type0")
        .map(|o| {
            let name = String::from_utf8_lossy(&o.get_value("/BaseFont")).into_owned();
            name.split_once('+').map_or(name.clone(), |(_, n)| n.to_string())
        })
        .collect();
    names.sort();
    names
}

#[test]
fn a_weight_and_a_width_are_faces_of_the_variable_fonts() {
    let names = base_fonts(
        r##"{"title": "Weights", "language": "en-US", "content": [
            {"paragraph": "Regular"},
            {"paragraph": "Light", "weight": 350},
            {"paragraph": "Condensed", "width": 87.5},
            {"paragraph": [{"text": "Bold "}, {"text": "italic", "italic": true}], "bold": true},
            {"paragraph": "Code", "font": "Cascadia Mono", "weight": 250}
        ]}"##,
    );
    assert_eq!(
        names,
        [
            "CascadiaMonoRoman_250wght", "IBMPlexSansVar-Bold", "IBMPlexSansVar-BoldIta", "IBMPlexSansVar-Regular",
            "IBMPlexSansVarRoman_350wght", "IBMPlexSansVarRoman_87.5wdth",
        ]
    );
}

#[test]
fn bold_and_a_weight_are_one_or_the_other() {
    // Bold in a body of 350 is 700; 900, past Plex Sans's 700, is the face
    // of 700 added once; a heading of weight 600 is 600
    let names = base_fonts(
        r##"{"title": "Bold", "language": "en-US", "styles": {"body": {"weight": 350}}, "content": [
            {"paragraph": [{"text": "Light "}, {"text": "bold", "bold": true}]},
            {"paragraph": "Black", "weight": 900},
            {"heading": "Semibold", "level": 2, "weight": 600}
        ]}"##,
    );
    assert_eq!(names, ["IBMPlexSansVar-Bold", "IBMPlexSansVar-SmBld", "IBMPlexSansVarRoman_350wght"]);
}

#[test]
fn a_weight_or_a_width_out_of_range_is_refused() {
    for (look, words) in
        [(r#""weight": 50"#, "a weight is from 100 to 900"), (r#""width": 300"#, "a width is from 50 to 200 percent")]
    {
        let json = format!(r#"{{"title": "Out", "language": "en-US", "content": [{{"paragraph": "x", {look}}}]}}"#);
        let e = write_json(
            json.as_bytes(),
            &HashMap::new(),
            &HashMap::new(),
            &variable_face,
            &HashMap::new(),
            PdfOptions::default(),
        )
        .err()
        .unwrap();
        assert!(e.contains(words), "{e}");
    }
}

/// An extension's faces, as Pro's: a static SemiBold of Plex Sans and Plex
/// Serif's regular
fn extension_face(name: &str) -> Option<Arc<[u8]>> {
    let file = match name {
        "IBMPlexSans-SemiBold" => "IBMPlexSans/IBMPlexSans-SemiBold.otf",
        "IBMPlexSerif-Regular" => "IBMPlexSerif/IBMPlexSerif-Regular.otf",
        _ => return None,
    };
    Some(std::fs::read(format!("{}/fonts/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap().into())
}

fn no_apply(
    _: &serde_json::Value,
    _: &mut pdfjet::pdf::Pdf,
    _: &HashMap<String, Vec<u8>>,
    _: Option<&pdfjet::flow::Foot>,
) -> Result<(), String> {
    Ok(())
}

#[test]
fn a_document_of_content_has_the_cores_faces_before_an_extensions() {
    // Pro's static SemiBold is for designs of Forms: a heading of weight
    // 600 is the core's variable font; Plex Serif, which the core has not,
    // is the extension's
    let extension = pdfjet::flow::Extension {
        keys: &[],
        apply: no_apply,
        prepare: None,
        foot: None,
        template: None,
        fonts: Some(extension_face),
    };
    let json = r##"{"title": "Order", "language": "en-US", "content": [
        {"heading": "Semibold", "level": 2, "weight": 600},
        {"paragraph": "Serif", "font": "Plex Serif"}
    ]}"##;
    let pieces = pdfjet::flow::write_json_with(
        json.as_bytes(),
        &HashMap::new(),
        &HashMap::new(),
        &variable_face,
        &HashMap::new(),
        PdfOptions::default(),
        Some(&extension),
    )
    .unwrap();
    let objects = read_pdf(&pieces.concat()).unwrap();
    let mut names: Vec<String> = objects
        .iter()
        .filter(|o| o.get_value("/Subtype") == b"/Type0")
        .map(|o| String::from_utf8_lossy(&o.get_value("/BaseFont")).split_once('+').unwrap().1.to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["IBMPlexSansVar-SmBld", "IBMPlexSerif-Regular"]);
}
