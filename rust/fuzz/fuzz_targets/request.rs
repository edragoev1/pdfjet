#![no_main]

//! The bytes as a request of the engine's own format (request::write_request),
//! with every face of fonts/.

mod common;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let has_font = |name: &str| common::any_face(name).is_ok();
    let result = pdfjet::request::write_request(data, &common::any_face, &has_font, common::options());
    if std::env::var_os("FUZZ_DEBUG").is_some() {
        eprintln!("{:?}", result.as_ref().err());
    }
    drop(result);
    pdfjet::font::release_unused_fonts();
});
