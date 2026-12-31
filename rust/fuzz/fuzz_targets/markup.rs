#![no_main]

//! The bytes, as lossy UTF-8, as a paragraph of markup.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = pdfjet::markup::markup_runs(&String::from_utf8_lossy(data));
});
