//! PDFs read by the Rust reader (src/pdf_reader.rs), each written as a
//! dump to compare with a reference reader's: "error: " and the words of a
//! PDF refused, or for each
//! object in order "obj" and its number, "dict" and its tokens, and "data"
//! and the length and SHA-256 of what its stream decodes to, or "data
//! none". The bytes of a token that are not printable ASCII, the space and
//! the backslash are written as \xhh.
//!
//!   cargo run --release --example read_pdf <out folder> <list>   each "n<TAB>path" to <out folder>/n.txt
//!   cargo run --release --example read_pdf <file.pdf>            the dump of one PDF on stdout

use pdfjet::pdf_reader::read_pdf;
use std::fmt::Write;

fn escaped(out: &mut String, token: &[u8]) {
    for &c in token {
        if c > b' ' && c < 0x7f && c != b'\\' {
            out.push(c as char);
        } else {
            let _ = write!(out, "\\x{c:02x}");
        }
    }
}

fn dump(buf: &[u8]) -> String {
    let mut out = String::new();
    match read_pdf(buf) {
        Err(e) => {
            out.push_str("error: ");
            escaped(&mut out, e.as_bytes());
            out.push('\n');
        }
        Ok(objects) => {
            for obj in &objects {
                let _ = write!(out, "obj {}\ndict", obj.number());
                for token in obj.dict() {
                    out.push(' ');
                    escaped(&mut out, token);
                }
                match obj.get_data() {
                    None => out.push_str("\ndata none\n"),
                    Some(data) => {
                        let _ = write!(out, "\ndata {} ", data.len());
                        for b in sha256(data) {
                            let _ = write!(out, "{b:02x}");
                        }
                        out.push('\n');
                    }
                }
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 {
        print!("{}", dump(&std::fs::read(&args[1]).unwrap()));
        return;
    }
    let out = std::path::Path::new(&args[1]);
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let Some((name, path)) = line.split_once('\t') else { continue };
        let buf = std::fs::read(path).unwrap();
        std::fs::write(out.join(format!("{name}.txt")), dump(&buf)).unwrap();
    }
}

/// SHA-256 (FIPS 180-4), for the dump
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}
