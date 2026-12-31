//! What the targets share: a document drawn by write_json as the module of
//! @pdfjet/core draws it (src/wasm.rs, write_document), its bundled faces
//! the six of npm/build.sh's module, and the caches of fonts let go after.

#![allow(dead_code)]

use pdfjet::flow::write_json;
use pdfjet::font::release_unused_fonts;
use pdfjet::pdf::PdfOptions;
use std::collections::HashMap;
use std::sync::Arc;

macro_rules! bundled {
    ($($family:literal / $name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../fonts/", $family, "/", $name, ".otf")) as &[u8])),*]
    };
}

/// The faces the module carries (src/wasm.rs, BUNDLED)
const BUNDLED: &[(&str, &[u8])] = bundled![
    "IBMPlexSans" / "IBMPlexSans-Regular",
    "IBMPlexSans" / "IBMPlexSans-Bold",
    "IBMPlexSans" / "IBMPlexSans-Italic",
    "IBMPlexSans" / "IBMPlexSans-BoldItalic",
    "CascadiaMono" / "CascadiaMono-Regular",
    "CascadiaMono" / "CascadiaMono-Bold",
];

thread_local! {
    static FACES: HashMap<&'static str, Arc<[u8]>> =
        BUNDLED.iter().map(|(name, bytes)| (*name, Arc::from(*bytes))).collect();
}

/// The bundled face of the name, as the module's loader gives it
pub fn bundled_face(name: &str) -> Result<Arc<[u8]>, String> {
    FACES.with(|f| f.get(name).cloned()).ok_or_else(|| format!("the font {name} is not in the module"))
}

/// The options of the module's documents, with a fixed moment and ID
pub fn options() -> PdfOptions {
    PdfOptions {
        create_date: Some("2026-12-07T00:00:00Z".into()),
        uuid: Some("00000000-0000-4000-8000-000000000000".into()),
        ..PdfOptions::default()
    }
}

/// The document written with its images, files and user's fonts; the
/// result, PDF or refusal, is dropped: only a panic, a hang or memory
/// past the limit is a finding
pub fn write(
    json: &[u8],
    images: &HashMap<String, Vec<u8>>,
    files: &HashMap<String, Vec<u8>>,
    user_fonts: &HashMap<String, Arc<[u8]>>,
) {
    let result = write_json(json, images, files, &bundled_face, user_fonts, options());
    if std::env::var_os("FUZZ_DEBUG").is_some() {
        eprintln!("{:?}", result.as_ref().err());
    }
    drop(result);
    release_unused_fonts();
}

/// A document of one image, "i", drawn from the bytes
pub fn write_image(bytes: &[u8]) {
    let json = br#"{"title":"Image","language":"en-US","content":[{"image":"i","alt":"x"}]}"#;
    let images = HashMap::from([("i".to_string(), bytes.to_vec())]);
    write(json, &images, &HashMap::new(), &HashMap::new());
}

/// Every face of fonts/, by its file's name, IBMPlexSans-SemiBold: those a
/// request (request::write_request) may name
const ALL: &[(&str, &[u8])] = bundled![
    "IBMPlexSans" / "IBMPlexSans-Regular",
    "IBMPlexSans" / "IBMPlexSans-Bold",
    "IBMPlexSans" / "IBMPlexSans-Italic",
    "IBMPlexSans" / "IBMPlexSans-BoldItalic",
    "IBMPlexSans" / "IBMPlexSans-SemiBold",
    "IBMPlexSans" / "IBMPlexSans-SemiBoldItalic",
    "IBMPlexSerif" / "IBMPlexSerif-Regular",
    "IBMPlexSerif" / "IBMPlexSerif-Bold",
    "IBMPlexSerif" / "IBMPlexSerif-Italic",
    "IBMPlexSerif" / "IBMPlexSerif-BoldItalic",
    "IBMPlexSerif" / "IBMPlexSerif-SemiBold",
    "IBMPlexSerif" / "IBMPlexSerif-SemiBoldItalic",
    "CascadiaMono" / "CascadiaMono-Regular",
    "CascadiaMono" / "CascadiaMono-Bold",
    "CascadiaMono" / "CascadiaMono-Italic",
    "CascadiaMono" / "CascadiaMono-BoldItalic",
    "CascadiaMono" / "CascadiaMono-SemiBold",
    "CascadiaMono" / "CascadiaMono-SemiBoldItalic",
];

thread_local! {
    static ALL_FACES: HashMap<&'static str, Arc<[u8]>> =
        ALL.iter().map(|(name, bytes)| (*name, Arc::from(*bytes))).collect();
}

/// Any face of fonts/, as a font loader gives it
pub fn any_face(name: &str) -> Result<Arc<[u8]>, String> {
    ALL_FACES.with(|f| f.get(name).cloned()).ok_or_else(|| format!("The font {name} is not one of fonts/."))
}
