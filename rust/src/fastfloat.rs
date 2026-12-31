//! The text of a number as PDFjet writes it in a PDF: a float32, rounded to
//! hundredths, halves away from zero, its trailing zeros left out, no
//! exponent; 0 for a number a PDF cannot hold. The same number always gives
//! the same text.

/// The words before the message of what failed a PDF as it was drawn
pub const EARLIER_ERROR: &str = "The PDF was not completed because of an earlier error: ";

/// The words a PDF is failed with when a number it was given cannot be written
pub const NOT_WRITABLE: &str = "A coordinate, size or width is NaN, infinite or too large for a PDF.";

pub fn format_float32(input: f64) -> String {
    let mut out = String::new();
    append_float32(&mut out, input);
    out
}

pub fn append_float32(out: &mut String, input: f64) {
    use std::fmt::Write;
    let value = input as f32 as f64;
    if value.is_nan() || value.abs() >= 2147483648.0 {
        out.push('0');
        return;
    }
    let magnitude = value.abs();
    if magnitude >= 8388608.0 {
        if value < 0.0 {
            out.push('-');
        }
        let _ = write!(out, "{}", magnitude as u64);
        return;
    }
    let scaled = magnitude * 100.0;
    let mut hundredths = scaled.trunc() as u64;
    if scaled - hundredths as f64 >= 0.5 {
        hundredths += 1;
    }
    if value < 0.0 && hundredths > 0 {
        out.push('-');
    }
    let _ = write!(out, "{}", hundredths / 100);
    let decimals = hundredths % 100;
    if decimals > 0 {
        out.push('.');
        out.push((b'0' + (decimals / 10) as u8) as char);
        if !decimals.is_multiple_of(10) {
            out.push((b'0' + (decimals % 10) as u8) as char);
        }
    }
}

/// The number, a float32, to five decimals, halves away from zero, its
/// trailing zeros left out, as a scale is written; 0 for one a PDF cannot
/// hold, as AppendPrecise of Go writes it
pub fn append_precise(out: &mut String, value: f64) {
    use std::fmt::Write;
    if !is_writable(value) {
        out.push('0');
        return;
    }
    let scaled = value.abs() * 100000.0;
    let mut units = scaled.trunc() as i64;
    if scaled - units as f64 >= 0.5 {
        units += 1;
    }
    if value < 0.0 && units > 0 {
        out.push('-');
    }
    let _ = write!(out, "{}", units / 100000);
    let mut fraction = units % 100000;
    if fraction == 0 {
        return;
    }
    let mut digits = 5;
    while fraction % 10 == 0 {
        fraction /= 10;
        digits -= 1;
    }
    let _ = write!(out, ".{fraction:0digits$}");
}

/// Whether a number can be written: finite and below 2^31 as a float32
pub fn is_writable(value: f64) -> bool {
    ((value as f32) as f64).abs() < 2147483648.0
}

/// The text of a number written as the PDF is completed; a number a PDF
/// cannot hold fails it with NOT_WRITABLE
pub fn writable_float32(value: f64) -> Result<String, String> {
    if !is_writable(value) {
        return Err(NOT_WRITABLE.to_string());
    }
    Ok(format_float32(value))
}

/// The number as format_float32 writes it, appended to bytes, with no
/// String made on the way: what a page writes for every number
#[inline]
pub fn push_float32(out: &mut Vec<u8>, input: f64) {
    let value = input as f32 as f64;
    if value.is_nan() || value.abs() >= 2147483648.0 {
        out.push(b'0');
        return;
    }
    let magnitude = value.abs();
    if magnitude >= 8388608.0 {
        if value < 0.0 {
            out.push(b'-');
        }
        push_u64(out, magnitude as u64);
        return;
    }
    let scaled = magnitude * 100.0;
    let mut hundredths = scaled.trunc() as u64;
    if scaled - hundredths as f64 >= 0.5 {
        hundredths += 1;
    }
    if value < 0.0 && hundredths > 0 {
        out.push(b'-');
    }
    push_u64(out, hundredths / 100);
    let decimals = hundredths % 100;
    if decimals > 0 {
        out.push(b'.');
        out.push(b'0' + (decimals / 10) as u8);
        if !decimals.is_multiple_of(10) {
            out.push(b'0' + (decimals % 10) as u8);
        }
    }
}

#[inline]
pub fn push_u64(out: &mut Vec<u8>, n: u64) {
    let mut buf = [0u8; 20];
    out.extend_from_slice(u64_digits(&mut buf, n));
}

/// The decimal digits of n, written into the end of buf, on the stack
pub fn u64_digits(buf: &mut [u8; 20], mut n: u64) -> &[u8] {
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    &buf[i..]
}
