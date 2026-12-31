#![no_main]

//! The bytes as the regular face of the user's font, drawing a heading and a line of text in it; with
//! the document's ligatures on for half of the inputs, so that the reading of the GSUB table and the
//! drawing, measuring and wrapping of ligatures are fuzzed too.

mod common;
use libfuzzer_sys::fuzz_target;
use std::collections::HashMap;
use std::sync::Arc;

const DOC: &[u8] = br#"{"title":"Font","language":"en-US","styles":{"paragraph":{"font":"f"}},
"content":[{"heading":"Fonts AVfi","level":1,"font":"f"},{"paragraph":"Hello, world: AV To fi \u0416 \u03ac 123"},
{"paragraph":"office affluent fjord ffi ffl ft \ufb01 fifty of\u00adfice Toffi","align":"justify"}]}"#;

/// DOC with "ligatures": true
const LIGATURES: &[u8] = br#"{"title":"Font","language":"en-US","ligatures":true,"styles":{"paragraph":{"font":"f"}},
"content":[{"heading":"Fonts AVfi","level":1,"font":"f"},{"paragraph":"Hello, world: AV To fi \u0416 \u03ac 123"},
{"paragraph":"office affluent fjord ffi ffl ft \ufb01 fifty of\u00adfice Toffi","align":"justify"}]}"#;

fuzz_target!(|data: &[u8]| {
    // The same bytes as its bold face too, for the heading
    let face = Arc::<[u8]>::from(data);
    let fonts = HashMap::from([("f".to_string(), face.clone()), ("f/bold".to_string(), face)]);
    let doc = if data.len() / 2 % 2 == 1 { LIGATURES } else { DOC };
    common::write(doc, &HashMap::new(), &HashMap::new(), &fonts);
});
