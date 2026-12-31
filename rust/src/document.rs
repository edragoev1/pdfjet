//! The front door of the crate: a document of PDFjet's JSON, the one of
//! npm/README.md, to the bytes of its PDF, with the built-in fonts of the
//! feature bundled-fonts (on by default), and the images, fonts and files
//! of the document by their names, as @pdfjet/core's options give them.
//!
//! ```no_run
//! let doc = r#"{"title": "Hello", "language": "en-US", "content": [{"heading": "Hello", "level": 1}]}"#;
//! let bytes = pdfjet::pdf(doc, &pdfjet::Options::new()).unwrap();
//! std::fs::write("hello.pdf", bytes).unwrap();
//! ```

use crate::builtin_faces::bundled_face;
use crate::flow::{user_face_key, write_json};
use crate::pdf::{PdfOptions, joined};
use std::collections::HashMap;
use std::sync::Arc;

/// A font of your own, for the document's "font": its regular face, and
/// the bold, italic and bold italic ones the document's runs ask for
#[derive(Clone, Debug, Default)]
pub struct Font {
    pub regular: Vec<u8>,
    pub bold: Option<Vec<u8>>,
    pub italic: Option<Vec<u8>>,
    pub bold_italic: Option<Vec<u8>>,
}

impl Font {
    /// A font of one face, the bytes of a .otf or .ttf
    pub fn new(regular: Vec<u8>) -> Font {
        Font { regular, ..Font::default() }
    }

    pub fn bold(mut self, bytes: Vec<u8>) -> Font {
        self.bold = Some(bytes);
        self
    }

    pub fn italic(mut self, bytes: Vec<u8>) -> Font {
        self.italic = Some(bytes);
        self
    }

    pub fn bold_italic(mut self, bytes: Vec<u8>) -> Font {
        self.bold_italic = Some(bytes);
        self
    }
}

/// What the document names, by its names: its images ("image": "logo"),
/// its fonts ("font": "brand") and the files it attaches
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub images: HashMap<String, Vec<u8>>,
    pub fonts: HashMap<String, Font>,
    pub files: HashMap<String, Vec<u8>>,
}

impl Options {
    pub fn new() -> Options {
        Options::default()
    }

    /// An image, the bytes of a PNG, JPEG or SVG, by the name the document gives it
    pub fn image(mut self, name: &str, bytes: Vec<u8>) -> Options {
        self.images.insert(name.into(), bytes);
        self
    }

    /// A font, by the name the document gives it
    pub fn font(mut self, name: &str, font: Font) -> Options {
        self.fonts.insert(name.into(), font);
        self
    }

    /// A file the document attaches, by its name in "attachments"
    pub fn file(mut self, name: &str, bytes: Vec<u8>) -> Options {
        self.files.insert(name.into(), bytes);
        self
    }
}

/// The PDF of a document of PDFjet's JSON, PDF/UA-1 and PDF/A-3a, or the
/// words of its refusal, which say where and what:
/// "content[2].table.rows[1]: 3 cells, and a header of 4"
pub fn pdf(document: &str, options: &Options) -> Result<Vec<u8>, String> {
    let mut faces: HashMap<String, Arc<[u8]>> = HashMap::new();
    for (name, font) in &options.fonts {
        let given = [
            (Some(&font.regular), false, false),
            (font.bold.as_ref(), true, false),
            (font.italic.as_ref(), false, true),
            (font.bold_italic.as_ref(), true, true),
        ];
        for (bytes, bold, italic) in given {
            if let Some(b) = bytes {
                faces.insert(user_face_key(name, bold, italic), b.as_slice().into());
            }
        }
    }
    let loader = |name: &str| bundled_face(name).ok_or_else(|| format!("the font {name} is not built in"));
    let pieces =
        write_json(document.as_bytes(), &options.images, &options.files, &loader, &faces, PdfOptions::default())?;
    Ok(joined(pieces))
}

/// A built-in face, for Pdf::add_font and PdfEditor::add_font, by its
/// name: "IBMPlexSans-Regular", "IBMPlexSans-Bold", "IBMPlexSans-Italic",
/// "IBMPlexSans-BoldItalic" (and Thin, ExtraLight, Light, Text, Medium,
/// SemiBold), "CascadiaMono-Regular", "CascadiaMono-Bold"; an error for
/// another name
pub fn builtin_font(name: &str) -> Result<Arc<[u8]>, String> {
    bundled_face(name).ok_or_else(|| format!("{name} is not a built-in face: IBMPlexSans-Regular, IBMPlexSans-Bold, IBMPlexSans-Italic, IBMPlexSans-BoldItalic, CascadiaMono-Regular, CascadiaMono-Bold"))
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    use super::*;

    #[test]
    fn a_document_to_a_pdf() {
        let doc = r#"{"title": "Hello", "language": "en-US", "content": [
            {"heading": "Hello", "level": 1}, {"paragraph": [{"text": "Bold ", "bold": true}, {"text": "and not"}]}]}"#;
        let bytes = pdf(doc, &Options::new()).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.7"));
    }

    #[test]
    fn a_refusal_says_where() {
        let e =
            pdf(r#"{"title": "T", "language": "en-US", "content": [{"image": "logo"}]}"#, &Options::new()).unwrap_err();
        assert!(e.starts_with("content[0]"), "{e}");
    }

    #[test]
    fn a_font_of_ones_own_by_its_name() {
        let bold = builtin_font("IBMPlexSans-Bold").unwrap().to_vec();
        let options = Options::new().font("brand", Font::new(bold));
        let doc = r#"{"title": "T", "language": "en-US", "content": [{"paragraph": "Hi", "font": "brand"}]}"#;
        assert!(pdf(doc, &options).is_ok());
        let doc =
            r#"{"title": "T", "language": "en-US", "content": [{"paragraph": "Hi", "font": "brand", "bold": true}]}"#;
        assert!(pdf(doc, &options).unwrap_err().contains("without its bold face"));
    }

    #[test]
    fn a_page_of_its_own_size() {
        let doc = r#"{"title": "Label", "language": "en-US", "page": {"size": [288, 432]}, "content": [
            {"barcode": "1Z999AA10123456784", "type": "code128", "alt": "Tracking number"}]}"#;
        let bytes = pdf(doc, &Options::new()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.contains("/MediaBox [0 0 288 432]") || text.contains("/MediaBox [0.0 0.0 288.0 432.0]"),
            "no 288 x 432 page"
        );
    }

    #[test]
    fn built_in_faces_by_name() {
        assert!(builtin_font("IBMPlexSans-BoldItalic").is_ok());
        assert!(builtin_font("CascadiaMono-Regular").is_ok());
        assert!(builtin_font("Helvetica").is_err());
    }
}
