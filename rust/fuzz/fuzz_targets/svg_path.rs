#![no_main]

//! The bytes, as lossy UTF-8, as the d of an SVG path.

use libfuzzer_sys::fuzz_target;
use pdfjet::svg_path_data::{get_operations, to_pdf};

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let _ = to_pdf(&get_operations(&text));
});
