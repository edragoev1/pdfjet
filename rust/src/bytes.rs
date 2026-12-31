//! What reading PNGs and JPEGs needs.

pub fn uint32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn crc_table() -> &'static [u32; 256] {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

/// The CRC-32 of the bytes, of the IEEE polynomial, as PNG's chunks have it
pub fn crc32(bytes: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xffffffffu32;
    for &b in bytes {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffffffff
}

/// The Paeth predictor of PNG's filters
pub fn paeth(left: i32, up: i32, up_left: i32) -> i32 {
    let p = left + up - up_left;
    let (pl, pu, pul) = ((p - left).abs(), (p - up).abs(), (p - up_left).abs());
    if pl <= pu && pl <= pul {
        left
    } else if pu <= pul {
        up
    } else {
        up_left
    }
}

/// The orientation of a JPEG's Exif segment: 1 to 8, or 0 for none
pub fn exif_orientation(segment: &[u8]) -> u32 {
    if segment.len() < 14 || &segment[..6] != b"Exif\0\0" {
        return 0;
    }
    let tiff = &segment[6..];
    let le = match &tiff[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return 0,
    };
    let u16_at = |i: usize| -> u32 {
        if le { tiff[i] as u32 | (tiff[i + 1] as u32) << 8 } else { (tiff[i] as u32) << 8 | tiff[i + 1] as u32 }
    };
    let u32_at = |i: usize| -> u32 {
        if le { u16_at(i) + u16_at(i + 2) * 0x10000 } else { u16_at(i) * 0x10000 + u16_at(i + 2) }
    };
    if u16_at(2) != 42 {
        return 0;
    }
    let ifd = u32_at(4) as usize;
    if ifd < 8 || ifd + 2 > tiff.len() {
        return 0;
    }
    let count = u16_at(ifd) as usize;
    for n in 0..count {
        let entry = ifd + 2 + 12 * n;
        if entry + 12 > tiff.len() {
            return 0;
        }
        if u16_at(entry) == 0x0112 {
            if u16_at(entry + 2) != 3 || u32_at(entry + 4) != 1 {
                return 0;
            }
            let v = u16_at(entry + 8);
            return if (1..=8).contains(&v) { v } else { 0 };
        }
    }
    0
}
