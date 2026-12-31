//! A document of PDFjet's JSON drawn by the Rust engine (src/flow.rs): its
//! images are the files of the JSON's folder, by their names without the
//! extension (logo.svg is "logo"); the files it attaches are those of the
//! folder by their names (data.csv is "data.csv"). Its fonts are those of
//! @pdfjet/core's module: Plex Sans and Cascadia Mono instances of their
//! variable fonts (BuiltinFonts); Plex Serif the static files of fonts/.
//!
//!   cargo run --release --example json_pdf <document.json> <out.pdf>

use pdfjet::builtin_faces::BuiltinFonts;
use pdfjet::flow::write_json;
use pdfjet::pdf::{PdfOptions, joined};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let json = Path::new(&args[1]);
    let mut images = HashMap::new();
    let mut files = HashMap::new();
    for entry in std::fs::read_dir(json.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "svg" || e == "png" || e == "jpg") {
            images.insert(path.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read(&path).unwrap());
        }
        // The files it attaches, by their names in the folder
        if path.is_file() && path.extension().is_none_or(|e| e != "json" && e != "pdf") {
            files.insert(path.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&path).unwrap());
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let builtin = BuiltinFonts::from_folder(&root.join("fonts")).unwrap();
    let fonts = |name: &str| -> Result<Arc<[u8]>, String> {
        let family = name.split('-').next().unwrap();
        if family != "IBMPlexSerif" {
            return builtin.face(name).ok_or_else(|| format!("{name}: not built in"));
        }
        std::fs::read(root.join(format!("fonts/{family}/{name}.otf")))
            .map(Into::into)
            .map_err(|e| format!("{name}: {e}"))
    };
    let data = std::fs::read(json).unwrap();
    match write_json(&data, &images, &files, &fonts, &HashMap::new(), PdfOptions::default()) {
        Ok(pieces) => std::fs::write(&args[2], joined(pieces)).unwrap(),
        Err(e) => {
            eprintln!("refused: {e}");
            std::process::exit(1);
        }
    }
}
