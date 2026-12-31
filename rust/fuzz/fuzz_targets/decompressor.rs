#![no_main]

//! The bytes after the first as the data of a filter of a PDF stream; the
//! first byte picks the filter and the predictor applied after it.

use libfuzzer_sys::fuzz_target;
use pdfjet::decompressor::*;

const MAX: i64 = 1 << 20;

fuzz_target!(|data: &[u8]| {
    let Some((&pick, buf)) = data.split_first() else { return };
    let decoded = match pick % 6 {
        0 => inflate_stream(buf, MAX).ok(),
        1 => lzw_decode(buf, MAX, i64::from(pick >> 7)).ok(),
        2 => Some(ascii_hex_decode(buf)),
        3 => ascii85_decode(buf, MAX).ok(),
        4 => run_length_decode(buf, MAX).ok(),
        _ => pdfjet::inflate::zlib_inflate(buf, MAX as usize, &|| "too long".into()).ok(),
    };
    if let Some(d) = decoded {
        let predictor = [1, 2, 10, 11, 12, 13, 14, 15][(pick >> 3 & 7) as usize];
        let colors = i64::from(pick >> 6) + 1;
        let _ = apply_predictor(d, predictor, colors, [1, 2, 4, 8, 16][(pick % 5) as usize], 7);
    }
});
