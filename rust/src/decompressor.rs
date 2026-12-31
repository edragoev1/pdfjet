//! The filters of the streams of a PDF that was read: Flate (inflate.rs,
//! and a stream whose Adler-32 is cut off), LZW with its EarlyChange, the PNG and
//! TIFF predictors, ASCIIHex, ASCII85 and RunLength. Each fails past a limit
//! of what it decodes to, in the words the reader has always given.

use crate::inflate::{Outcome, adler32, inflate_raw, zlib_inflate};

/// The largest number of bytes that a stream may decode to: 256 MiB
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_DECODED_LENGTH: i64 = 256 * 1024 * 1024;
/// The largest number of bytes that a stream may decode to: 64 MiB in
/// WebAssembly, whose Worker has 128 MB for the PDF, its objects and all
#[cfg(target_arch = "wasm32")]
pub const MAX_DECODED_LENGTH: i64 = 64 * 1024 * 1024;

/// An error of a filter, in the words the reader has always given
pub struct DecodeError {
    pub message: String,
}

fn too_long(filter: &str, max_length: i64) -> String {
    format!("{filter} data decodes to more than {max_length} bytes")
}

/// Zlib data that decodes to at most max_length bytes,
/// or the Deflate data alone when its Adler-32 is cut off, all or part of
/// it, and what is left of it is right
pub fn inflate_stream(buf: &[u8], max_length: i64) -> Result<Vec<u8>, DecodeError> {
    let limit = max_length.max(0) as usize;
    let err = match zlib_inflate(buf, limit, &|| too_long("Flate", max_length)) {
        Ok(data) => return Ok(data),
        Err(e) => e,
    };
    if buf.len() < 2 || !err.unexpected_eof {
        return Err(DecodeError { message: err.message });
    }
    let mut inflated = Vec::new();
    let input = &buf[2..];
    let read = match inflate_raw(input, limit.saturating_add(1), &mut inflated) {
        Outcome::End(read) => read,
        _ => return Err(DecodeError { message: err.message }),
    };
    let left = input.len() - read;
    if inflated.len() > limit || left >= 4 {
        return Err(DecodeError { message: err.message });
    }
    let checksum = adler32(&inflated).to_be_bytes();
    if !checksum.starts_with(&buf[buf.len() - left..]) {
        return Err(DecodeError { message: err.message });
    }
    Ok(inflated)
}

/// LZW with its EarlyChange: data that ends without the end code, or
/// with a code that is not valid, is what was decoded up to there
pub fn lzw_decode(buf: &[u8], max_length: i64, early_change: i64) -> Result<Vec<u8>, DecodeError> {
    let early = early_change.clamp(0, 1) as usize;
    let max = max_length.max(0) as usize;
    let mut decoded: Vec<u8> = Vec::with_capacity((buf.len() * 2).min(max));
    // Each entry of the table is the entry it extends, its last byte and its
    // length: the codes below 256 a byte each, 256 and 257 none
    let mut prefix = [0u16; 4096];
    let mut last = [0u8; 4096];
    let mut length = [0u32; 4096];
    for i in 0..256 {
        last[i] = i as u8;
        length[i] = 1;
    }
    let mut next = 258usize;
    let mut code_length = 9u32;
    let mut bits: u64 = 0;
    let mut bit_count = 0u32;
    let mut previous: Option<usize> = None;
    // The bytes of the entry added at the end of decoded, written from its
    // last byte back
    let write = |decoded: &mut Vec<u8>, mut code: usize, prefix: &[u16], last: &[u8], length: &[u32]| {
        let start = decoded.len();
        decoded.resize(start + length[code] as usize, 0);
        for i in (start..decoded.len()).rev() {
            decoded[i] = last[code];
            code = prefix[code] as usize;
        }
    };
    for &b in buf {
        bits = (bits << 8) | b as u64;
        bit_count += 8;
        while bit_count >= code_length {
            bit_count -= code_length;
            let code = ((bits >> bit_count) & ((1 << code_length) - 1)) as usize;
            if code == 256 {
                next = 258;
                code_length = 9;
                previous = None;
                continue;
            }
            let start = decoded.len();
            if code < next && code != 257 {
                write(&mut decoded, code, &prefix, &last, &length);
            } else if let Some(p) = previous
                && code == next
            {
                write(&mut decoded, p, &prefix, &last, &length);
                decoded.push(decoded[start]);
            } else {
                return Ok(decoded);
            }
            if decoded.len() > max {
                return Err(DecodeError { message: too_long("LZW", max_length) });
            }
            if let Some(p) = previous
                && next < 4096
            {
                prefix[next] = p as u16;
                last[next] = decoded[start];
                length[next] = length[p] + 1;
                next += 1;
            }
            previous = Some(code);
            if next + early >= 1 << code_length && code_length < 12 {
                code_length += 1;
            }
        }
        // Only the low bit_count bits are still unread
        bits &= (1u64 << bit_count) - 1;
    }
    Ok(decoded)
}

/// The predictors: 2 is the TIFF predictor, undone in buf itself, and
/// 10 to 15 the PNG ones, each row after the type of its PNG filter
pub fn apply_predictor(buf: Vec<u8>, predictor: i64, colors: i64, bits_per_component: i64, columns: i64) -> Vec<u8> {
    if !(1..=256).contains(&colors) || !(1..=16).contains(&bits_per_component) || !(1..=1 << 18).contains(&columns) {
        return buf;
    }
    let (colors, bpc, columns) = (colors as usize, bits_per_component as usize, columns as usize);
    if predictor == 2 {
        apply_tiff_predictor(buf, colors, bpc, columns)
    } else if predictor >= 10 {
        apply_png_predictor(&buf, (colors * bpc).div_ceil(8), (colors * bpc * columns).div_ceil(8))
    } else {
        buf
    }
}

fn apply_tiff_predictor(mut decoded: Vec<u8>, colors: usize, bpc: usize, columns: usize) -> Vec<u8> {
    let row_length = (colors * bpc * columns).div_ceil(8);
    let mut row = 0;
    while row < decoded.len() {
        if bpc == 8 {
            let end = (row + row_length).min(decoded.len());
            for i in row + colors..end {
                decoded[i] = decoded[i].wrapping_add(decoded[i - colors]);
            }
        } else {
            let samples = (colors * columns).min((decoded.len() - row) * 8 / bpc);
            for i in colors..samples {
                let left = get_sample(&decoded, row, (i - colors) * bpc, bpc);
                let sample = get_sample(&decoded, row, i * bpc, bpc);
                set_sample(&mut decoded, row, i * bpc, bpc, left + sample);
            }
        }
        row += row_length;
    }
    decoded
}

fn get_sample(buf: &[u8], row: usize, bit: usize, bpc: usize) -> u64 {
    let mut sample = 0u64;
    for i in bit..bit + bpc {
        sample = (sample << 1) | ((buf[row + (i >> 3)] >> (7 - (i & 7))) & 1) as u64;
    }
    sample
}

fn set_sample(buf: &mut [u8], row: usize, bit: usize, bpc: usize, mut sample: u64) {
    for i in (bit..bit + bpc).rev() {
        let k = row + (i >> 3);
        let mask = 1u8 << (7 - (i & 7));
        if sample & 1 != 0 {
            buf[k] |= mask;
        } else {
            buf[k] &= !mask;
        }
        sample >>= 1;
    }
}

fn apply_png_predictor(buf: &[u8], bytes_per_pixel: usize, row_length: usize) -> Vec<u8> {
    let mut decoded: Vec<u8> = Vec::with_capacity(buf.len());
    let mut i = 0;
    while i < buf.len() {
        let filter = buf[i];
        let n = row_length.min(buf.len() - i - 1);
        for x in 0..n {
            let j = decoded.len();
            let (mut left, mut up, mut up_left) = (0i32, 0i32, 0i32);
            if x >= bytes_per_pixel {
                left = decoded[j - bytes_per_pixel] as i32;
            }
            if j >= row_length {
                up = decoded[j - row_length] as i32;
                if x >= bytes_per_pixel {
                    up_left = decoded[j - row_length - bytes_per_pixel] as i32;
                }
            }
            let mut value = buf[i + 1 + x] as i32;
            match filter {
                1 => value += left,
                2 => value += up,
                3 => value += (left + up) / 2,
                4 => value += crate::bytes::paeth(left, up, up_left),
                _ => {}
            }
            decoded.push(value as u8);
        }
        i += row_length + 1;
    }
    decoded
}

fn hex_value(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'a'..=b'f' => (c - b'a' + 10) as i32,
        b'A'..=b'F' => (c - b'A' + 10) as i32,
        _ => -1,
    }
}

/// ASCIIHex: white space skipped, > the end, and a last digit
/// without a pair followed by 0
pub fn ascii_hex_decode(buf: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(buf.len() / 2);
    let mut high = -1;
    for &b in buf {
        if b == b'>' {
            break;
        }
        let digit = hex_value(b);
        if digit == -1 {
            continue;
        }
        if high == -1 {
            high = digit;
        } else {
            decoded.push((high << 4 | digit) as u8);
            high = -1;
        }
    }
    if high != -1 {
        decoded.push((high << 4) as u8);
    }
    decoded
}

/// ASCII85: groups of five, z for four zeros, ~>
/// the end, and a last group of n characters n - 1 bytes
pub fn ascii85_decode(buf: &[u8], max_length: i64) -> Result<Vec<u8>, DecodeError> {
    let max = max_length.max(0) as usize;
    let mut decoded: Vec<u8> = Vec::with_capacity((buf.len() * 4 / 5 + 4).min(max));
    let mut value: i64 = 0;
    let mut count = 0;
    let mut i = 0;
    if buf.len() >= 2 && buf[0] == b'<' && buf[1] == b'~' {
        i = 2;
    }
    while i < buf.len() {
        let c = buf[i] as i64;
        if c == b'~' as i64 {
            break;
        } else if c == b'z' as i64 && count == 0 {
            decoded.extend_from_slice(&[0, 0, 0, 0]);
        } else if (b'!' as i64..=b'u' as i64).contains(&c) {
            value = value * 85 + (c - b'!' as i64);
            count += 1;
            if count == 5 {
                for j in [24, 16, 8, 0] {
                    decoded.push((value >> j) as u8);
                }
                value = 0;
                count = 0;
            }
        }
        if decoded.len() > max {
            return Err(DecodeError { message: too_long("ASCII85", max_length) });
        }
        i += 1;
    }
    if count > 1 {
        for _ in count..5 {
            value = value * 85 + 84;
        }
        for j in 0..count - 1 {
            decoded.push((value >> (24 - 8 * j)) as u8);
        }
    }
    if decoded.len() > max {
        return Err(DecodeError { message: too_long("ASCII85", max_length) });
    }
    Ok(decoded)
}

/// RunLength: 0 to 127 copies that many plus one
/// bytes, 129 to 255 repeats the next byte 257 minus that many times, and
/// 128 is the end
pub fn run_length_decode(buf: &[u8], max_length: i64) -> Result<Vec<u8>, DecodeError> {
    let max = max_length.max(0) as usize;
    let mut decoded: Vec<u8> = Vec::with_capacity((buf.len() * 2).min(max));
    let mut i = 0;
    while i < buf.len() {
        let length = buf[i] as usize;
        i += 1;
        if length < 128 {
            let n = (length + 1).min(buf.len() - i);
            decoded.extend_from_slice(&buf[i..i + n]);
            i += n;
        } else if length > 128 && i < buf.len() {
            let b = buf[i];
            i += 1;
            decoded.resize(decoded.len() + 257 - length, b);
        } else {
            break;
        }
        if decoded.len() > max {
            return Err(DecodeError { message: too_long("RunLength", max_length) });
        }
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The LZW decoder before its table kept prefixes: each entry its bytes
    fn lzw_decode_cloned(buf: &[u8], max_length: i64, early_change: i64) -> Option<Vec<u8>> {
        let early = early_change.clamp(0, 1) as usize;
        let max = max_length.max(0) as usize;
        let mut decoded = Vec::new();
        let mut table: Vec<Option<Vec<u8>>> = vec![None; 4096];
        for (i, entry) in table.iter_mut().enumerate().take(256) {
            *entry = Some(vec![i as u8]);
        }
        let (mut next, mut code_length, mut bits, mut bit_count) = (258usize, 9u32, 0u64, 0u32);
        let mut previous: Option<Vec<u8>> = None;
        for &b in buf {
            bits = (bits << 8) | b as u64;
            bit_count += 8;
            while bit_count >= code_length {
                bit_count -= code_length;
                let code = ((bits >> bit_count) & ((1 << code_length) - 1)) as usize;
                if code == 256 {
                    next = 258;
                    code_length = 9;
                    previous = None;
                    continue;
                }
                let entry = if code < next && code != 257 && table[code].is_some() {
                    table[code].clone().unwrap()
                } else if code == next && previous.is_some() {
                    let p = previous.as_ref().unwrap();
                    let mut e = p.clone();
                    e.push(p[0]);
                    e
                } else {
                    return Some(decoded);
                };
                decoded.extend_from_slice(&entry);
                if decoded.len() > max {
                    return None;
                }
                if let Some(p) = &previous
                    && next < 4096
                {
                    let mut e = p.clone();
                    e.push(entry[0]);
                    table[next] = Some(e);
                    next += 1;
                }
                previous = Some(entry);
                if next + early >= 1 << code_length && code_length < 12 {
                    code_length += 1;
                }
            }
            bits &= (1u64 << bit_count) - 1;
        }
        Some(decoded)
    }

    /// LZW data of the bytes, as the decoder with the early change reads it,
    /// the table cleared when it is full
    fn lzw_encode(data: &[u8], early: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let (mut bits, mut count) = (0u64, 0u32);
        let mut table: std::collections::HashMap<Vec<u8>, usize> = std::collections::HashMap::new();
        // The decoder adds an entry for each code after the first after a
        // clear, one code later than the encoder
        let (mut next, mut width, mut codes) = (258usize, 9u32, 0usize);
        let mut emit = |code: usize, width: &mut u32, codes: &mut usize, out: &mut Vec<u8>| {
            bits = (bits << *width) | code as u64;
            count += *width;
            while count >= 8 {
                count -= 8;
                out.push((bits >> count) as u8);
            }
            if code == 256 {
                *width = 9;
                *codes = 0;
                return;
            }
            *codes += 1;
            let decoder_next = 258 + *codes - 1;
            if decoder_next + early >= 1 << *width && *width < 12 {
                *width += 1;
            }
        };
        emit(256, &mut width, &mut codes, &mut out);
        let mut w: Vec<u8> = Vec::new();
        for &c in data {
            let mut wc = w.clone();
            wc.push(c);
            if wc.len() == 1 || table.contains_key(&wc) {
                w = wc;
                continue;
            }
            let code = if w.len() == 1 { w[0] as usize } else { table[&w] };
            emit(code, &mut width, &mut codes, &mut out);
            table.insert(wc, next);
            next += 1;
            if next >= 4000 {
                emit(256, &mut width, &mut codes, &mut out);
                table.clear();
                next = 258;
            }
            w = vec![c];
        }
        if !w.is_empty() {
            let code = if w.len() == 1 { w[0] as usize } else { table[&w] };
            emit(code, &mut width, &mut codes, &mut out);
        }
        emit(257, &mut width, &mut codes, &mut out);
        let mut seven = 7; // The last bits to a byte
        emit(0, &mut seven, &mut codes, &mut out);
        out
    }

    #[test]
    fn lzw_same_as_cloned_entries() {
        let mut seed = 12345u64;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..300 {
            let len = (random() % 4000) as usize;
            // Small codes keep most of them valid, and the KwKwK case comes
            let narrow = round % 2 == 0;
            let buf: Vec<u8> = (0..len).map(|_| if narrow { (random() % 3) as u8 } else { random() as u8 }).collect();
            for early in [0usize, 1] {
                // Repetitive data, so that entries extend entries
                let data: Vec<u8> = (0..len * 4).map(|_| b'a' + (random() % 4) as u8).collect();
                let encoded = lzw_encode(&data, early);
                assert_eq!(lzw_decode(&encoded, 1 << 24, early as i64).ok(), Some(data.clone()));
                assert_eq!(
                    lzw_decode(&encoded, 1 << 24, early as i64).ok(),
                    lzw_decode_cloned(&encoded, 1 << 24, early as i64)
                );
                for max in [1 << 20, 3000] {
                    let new = lzw_decode(&buf, max, early as i64).ok();
                    assert_eq!(new, lzw_decode_cloned(&buf, max, early as i64), "round {round}");
                }
            }
        }
    }
}
