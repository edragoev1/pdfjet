#![no_main]

//! The bytes as an image of a request, measured before it is drawn: its
//! kind, a PNG's pixels and an SVG's cost (limits::check_image_limits).

use libfuzzer_sys::fuzz_target;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            s.push(if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fuzz_target!(|data: &[u8]| {
    let _ = pdfjet::limits::image_kind(data);
    let _ = pdfjet::svg_cost::svg_cost(data, 10_001);
    let document = serde_json::json!({ "images": { "i": { "data": base64(data) } } });
    let _ = pdfjet::limits::check_image_limits(&document);
});
