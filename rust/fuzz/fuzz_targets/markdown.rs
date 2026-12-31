#![no_main]

//! The bytes, as lossy UTF-8, as the markdown element of a document.

mod common;
use libfuzzer_sys::fuzz_target;
use std::collections::HashMap;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let doc = serde_json::json!({"title": "Markdown", "language": "en-US", "content": [{"markdown": text}]});
    common::write(doc.to_string().as_bytes(), &HashMap::new(), &HashMap::new(), &HashMap::new());
});
