//! The bytes of Base64 data, read without an error: the whole groups of
//! four before the first character that is not Base64, and a last group of
//! padding; \r and \n skipped. Any character above U+007F is "not Base64",
//! as a byte above 0x7F is.

pub fn base64_bytes(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut values = [-1i8; 128];
    for (i, &c) in ALPHABET.iter().enumerate() {
        values[c as usize] = i as i8;
    }
    values[b'=' as usize] = -2;
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let (mut group, mut count, mut padding) = (0u32, 0, 0);
    for &c in text.as_bytes() {
        if c == b'\r' || c == b'\n' {
            continue;
        }
        let value = if c < 128 { values[c as usize] } else { -1 };
        if padding > 0 {
            if value == -2 {
                out.push((group >> 4) as u8);
            }
            return out;
        }
        if value >= 0 {
            group = group << 6 | value as u32;
            count += 1;
            if count == 4 {
                out.extend_from_slice(&[(group >> 16) as u8, (group >> 8) as u8, group as u8]);
                group = 0;
                count = 0;
            }
            continue;
        }
        if value == -2 && count == 3 {
            out.extend_from_slice(&[(group >> 10) as u8, (group >> 2) as u8]);
            return out;
        }
        if value == -2 && count == 2 {
            padding = 1;
            continue;
        }
        return out;
    }
    out
}
