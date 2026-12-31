//! Flate and zlib data inflated for the PDF reader (RFC 1950 and 1951), by
//! miniz_oxide: what a stream decodes to, or why it could not be decoded,
//! the data cut short or corrupt ("flate: corrupt input before offset 37"),
//! which the reader gives back as the error of a PDF whose stream is
//! broken.

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

/// Why Flate data stopped: corrupt, with how many of its bytes were read,
/// or cut short
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlateError {
    Corrupt(usize),
    UnexpectedEof,
}

impl FlateError {
    pub fn message(&self) -> String {
        match self {
            FlateError::Corrupt(offset) => format!("flate: corrupt input before offset {offset}"),
            FlateError::UnexpectedEof => "unexpected EOF".to_string(),
        }
    }
}

/// How inflating ended: at the end of the last block, after the bytes it
/// read; with an error, and with UnexpectedEof the bytes decoded before the
/// data ended on out; or past the limit of the output, where reading stops
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    End(usize),
    Error(FlateError),
    Limit,
}

/// Deflate data inflated onto out, at most limit bytes of it. The output
/// is decoded into one buffer that holds all of it, so that a distance
/// back past the start of the data is an error, as RFC 1951 has it, and
/// not bytes of an empty window
pub fn inflate_raw(input: &[u8], limit: usize, out: &mut Vec<u8>) -> Outcome {
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut state = Box::<DecompressorOxide>::default();
    let mut buf = vec![0u8; input.len().saturating_mul(2).clamp(64, 1 << 20).min(limit)];
    let (mut read, mut written) = (0, 0);
    loop {
        let (status, consumed, produced) = decompress(&mut state, &input[read..], &mut buf, written, flags);
        read += consumed;
        written += produced;
        match status {
            TINFLStatus::Done => {
                hand_over(buf, written, out);
                return Outcome::End(read);
            }
            TINFLStatus::HasMoreOutput => {
                if buf.len() >= limit {
                    hand_over(buf, written, out);
                    return Outcome::Limit;
                }
                let grown = buf.len().saturating_mul(2).max(64).min(limit);
                buf.resize(grown, 0);
            }
            // What was decoded before the data ended is handed over, as Go's
            // io.Copy of a zlib reader gives it before io.ErrUnexpectedEOF
            TINFLStatus::FailedCannotMakeProgress | TINFLStatus::NeedsMoreInput => {
                hand_over(buf, written, out);
                return Outcome::Error(FlateError::UnexpectedEof);
            }
            _ => return Outcome::Error(FlateError::Corrupt(read)),
        }
    }
}

/// The Adler-32 of the data (RFC 1950)
pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    // 5552 bytes is the most that can be added before the sums overflow
    for block in data.chunks(5552) {
        for &x in block {
            a += x as u32;
            b += a;
        }
        a %= MOD;
        b %= MOD;
    }
    (b << 16) | a
}

/// An error of zlib data, and whether the data ended too soon
#[derive(Debug, Clone)]
pub struct ZlibError {
    pub message: String,
    pub unexpected_eof: bool,
}

/// Zlib data inflated (RFC 1950): the header, the Deflate data, and the
/// The bytes decoded onto out: the buffer itself when out is empty, as it
/// is for every caller, so that the output is never held twice
fn hand_over(mut buf: Vec<u8>, written: usize, out: &mut Vec<u8>) {
    buf.truncate(written);
    if out.is_empty() {
        *out = buf;
    } else {
        out.extend_from_slice(&buf);
    }
}

/// Adler-32 after it, whose bytes after are ignored; more than limit bytes of output fail, with
/// too_long's error.
pub fn zlib_inflate(buf: &[u8], limit: usize, too_long: &dyn Fn() -> String) -> Result<Vec<u8>, ZlibError> {
    let eof = |prefix: &str| ZlibError { message: format!("{prefix}unexpected EOF"), unexpected_eof: true };
    let other = |message: String| ZlibError { message, unexpected_eof: false };
    if buf.len() < 2 {
        return Err(eof("invalid zlib data: "));
    }
    let h = (buf[0] as u16) << 8 | buf[1] as u16;
    if buf[0] & 0x0f != 8 || buf[0] >> 4 > 7 || !h.is_multiple_of(31) {
        return Err(other("invalid zlib data: zlib: invalid header".to_string()));
    }
    let mut start = 2;
    if buf[1] & 0x20 != 0 {
        if buf.len() < 6 {
            return Err(eof("invalid zlib data: "));
        }
        // The dictionary is none, whose checksum is 1
        if u32::from_be_bytes([buf[2], buf[3], buf[4], buf[5]]) != 1 {
            return Err(other("invalid zlib data: zlib: invalid dictionary".to_string()));
        }
        start = 6;
    }
    let mut out = Vec::with_capacity(buf.len().min(limit));
    match inflate_raw(&buf[start..], limit.saturating_add(1), &mut out) {
        Outcome::Limit => Err(other(too_long())),
        Outcome::Error(e) => Err(ZlibError {
            message: format!("decompression failed: {}", e.message()),
            unexpected_eof: e == FlateError::UnexpectedEof,
        }),
        Outcome::End(read) => {
            let at = start + read;
            if buf.len() - at < 4 {
                return Err(eof("decompression failed: "));
            }
            let checksum = u32::from_be_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]);
            if checksum != adler32(&out) {
                return Err(other("decompression failed: zlib: invalid checksum".to_string()));
            }
            if out.len() > limit {
                return Err(other(too_long()));
            }
            Ok(out)
        }
    }
}
