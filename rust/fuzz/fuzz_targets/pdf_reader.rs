#![no_main]

//! The bytes as a PDF read by pdf_reader::read_pdf, every stream decoded.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(objects) = pdfjet::pdf_reader::read_pdf(data) {
        for o in &objects {
            let _ = o.get_value("/Type");
            let _ = o.get_data();
        }
    }
});
