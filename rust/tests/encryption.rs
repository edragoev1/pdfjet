//! A PDF encrypted with AES-256, read back: opened with the
//! user or the owner password, the password prepared with SASLprep (an
//! accent typed as a letter and a mark), and refused without one or with a
//! wrong one, in the engine's words. With the feature "encryption" only.
#![cfg(feature = "encryption")]

use std::sync::Arc;

use pdfjet::encryption::user_access::{COPY_CONTENTS, PRINT};
use pdfjet::pdf::{Compliance, Pdf, PdfOptions, joined};
use pdfjet::pdf_reader::{read_pdf, read_pdf_with_password};
use pdfjet::svg::draw_svg_on;
use pdfjet::svg_image::SvgImage;
use pdfjet::text_line::TextLine;

fn encrypted(user: &str, owner: &str) -> Vec<u8> {
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_encryption(user, owner, PRINT | COPY_CONTENTS).unwrap();
    pdf.set_title("A title of its own");
    pdf.set_language("en-US");
    let bytes: Arc<[u8]> =
        std::fs::read(format!("{}/fonts/IBMPlexSans/IBMPlexSans-Regular.otf", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .into();
    let font = pdf.add_font(bytes).unwrap();
    let id = pdf.new_page(612.0, 792.0).unwrap();
    let mut line = TextLine::new(font, 12.0, "Hello, secret world");
    line.set_location(72.0, 72.0);
    line.draw_on(&mut pdf.page(id));
    pdf.add_associated_file("data.json", b"{\"a\":1}", "application/json", "/Source", "Its source.");
    joined(pdf.complete().unwrap())
}

// The data of the embedded file, decoded, as read
fn embedded(objects: &[pdfjet::pdf_obj::PdfObj]) -> Vec<u8> {
    objects.iter().find(|o| o.get_value("/Type") == b"/EmbeddedFile").and_then(|o| o.get_data()).unwrap().to_vec()
}

#[test]
fn opens_with_either_password_and_not_without() {
    let pdf = encrypted("caf\u{e9}", "owner");
    assert!(!pdf.windows(19).any(|w| w == b"A title of its own"), "the title is not encrypted");
    for password in ["caf\u{e9}", "cafe\u{301}", "owner"] {
        let objects = read_pdf_with_password(&pdf, password).unwrap_or_else(|e| panic!("{password:?}: {e}"));
        assert_eq!(embedded(&objects), b"{\"a\":1}");
        let info = objects.iter().find(|o| !o.get_value("/Producer").is_empty()).unwrap();
        // The title, decrypted to UTF-16BE with its byte order mark, in hex
        let title: String = "A title of its own".encode_utf16().map(|u| format!("{u:04x}")).collect();
        assert_eq!(String::from_utf8(info.get_value("/Title")).unwrap(), format!("<feff{title}>"));
    }
    assert_eq!(read_pdf(&pdf).err().as_deref(), Some("The PDF needs a password."));
    assert_eq!(read_pdf_with_password(&pdf, "wrong").err().as_deref(), Some("The password of the PDF is not correct."));
}

#[test]
fn the_function_that_recolors_a_jpeg_is_encrypted() {
    let image = SvgImage::new(include_str!("testdata/images/sepia.svg")).unwrap();
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_encryption("a", "a", 0).unwrap();
    pdf.set_title("Sepia");
    let id = pdf.new_page(300.0, 300.0).unwrap();
    draw_svg_on(&mut pdf.page(id), &image, "Sepia", "en", None, None).unwrap();
    let objects = read_pdf_with_password(&joined(pdf.complete().unwrap()), "a").unwrap();
    let function = objects.iter().find(|o| o.get_value("/FunctionType") == b"0").unwrap();
    assert_eq!(function.get_data().unwrap().len(), 3 * 17 * 17 * 17);
}

#[test]
fn refused_where_go_refuses() {
    // PDF/A allows no encryption
    let mut pdf = Pdf::new(PdfOptions::default());
    assert_eq!(pdf.set_encryption("a", "a", 0).err().as_deref(), Some("A PDF/A document cannot be encrypted."));
    // A password of a character PDF 2.0 does not allow
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    assert_eq!(
        pdf.set_encryption("\u{7}", "a", 0).err().as_deref(),
        Some("The password has the character U+0007, which PDF 2.0 does not allow in one.")
    );
}

// A palette PNG of two colors, 2 by 1, one bit a pixel
fn palette_png(palette: &[u8; 6]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(name);
        png.extend_from_slice(data);
        let crc = pdfjet::bytes::crc32(&png[start..]);
        png.extend_from_slice(&crc.to_be_bytes());
    };
    chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 1, 3, 0, 0, 0]);
    chunk(b"PLTE", palette);
    chunk(b"IDAT", &pdfjet::pdf::deflate(&[0, 0b0100_0000]));
    chunk(b"IEND", &[]);
    png
}

#[test]
fn a_palette_is_encrypted_with_the_rest() {
    // Its colors a string of the image's dictionary: written in the clear
    // in an encrypted PDF, they were decrypted to noise, and Poppler drew
    // no image ("Bad Indexed color space")
    let colors = [0x12, 0x34, 0x56, 0xab, 0xcd, 0xef];
    let mut pdf = Pdf::new(PdfOptions { compliance: Compliance::PdfUa1, ..PdfOptions::default() });
    pdf.set_encryption("user", "owner", PRINT).unwrap();
    pdf.set_title("A palette");
    pdf.set_language("en-US");
    let id = pdf.new_page(612.0, 792.0).unwrap();
    let data = pdfjet::image::read_image(&palette_png(&colors)).unwrap();
    let mut image = pdfjet::image::Image::from(&mut pdf.core, data);
    image.set_alt_description("Two colors");
    image.set_location(72.0, 72.0);
    image.draw_on(&mut pdf.page(id));
    let bytes = joined(pdf.complete().unwrap());
    let objects = read_pdf_with_password(&bytes, "user").unwrap();
    let image = objects.iter().find(|o| o.get_value("/Subtype") == b"/Image").unwrap();
    let space = String::from_utf8(image.get_value("/ColorSpace")).unwrap();
    assert_eq!(space, "[ /Indexed /DeviceRGB 1 <123456abcdef> ]");
}
