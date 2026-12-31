#![no_main]

//! The bytes as XML read by xml_parser::parse_xml.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = pdfjet::xml_parser::parse_xml(data);
});
