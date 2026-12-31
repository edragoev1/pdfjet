#![no_main]

//! The bytes as the JSON of a document (flow::write_json), with the logo of
//! json-examples as its image "logo", as the samples have it.

mod common;
use libfuzzer_sys::fuzz_target;
use std::collections::HashMap;

const LOGO: &[u8] = include_bytes!("../../json-examples/logo.svg");

fuzz_target!(|data: &[u8]| {
    let images = HashMap::from([("logo".to_string(), LOGO.to_vec())]);
    let csv = b"Month,Sales\nJanuary,100\n".to_vec();
    let files = HashMap::from([("sales-2026.csv".to_string(), csv.clone()), ("csv".to_string(), csv)]);
    common::write(data, &images, &files, &HashMap::new());
});
