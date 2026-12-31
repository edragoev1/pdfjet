//! QR codes, as PDFjet makes them, after the QR code generator of Kazuhiko
//! Arase, Copyright (c) 2009 Kazuhiko Arase, under the MIT License: byte
//! mode, an ECI of UTF-8 when the data is not all ASCII, versions 4 to 40.

/// The error correction levels, by their bits in the format information
pub const LEVEL_L: u32 = 1;
pub const LEVEL_M: u32 = 0;
pub const LEVEL_Q: u32 = 3;
pub const LEVEL_H: u32 = 2;

const RS_BLOCK_TABLE: &[&[usize]] = &[
    &[1, 26, 19],
    &[1, 26, 16],
    &[1, 26, 13],
    &[1, 26, 9],
    &[1, 44, 34],
    &[1, 44, 28],
    &[1, 44, 22],
    &[1, 44, 16],
    &[1, 70, 55],
    &[1, 70, 44],
    &[2, 35, 17],
    &[2, 35, 13],
    &[1, 100, 80],
    &[2, 50, 32],
    &[2, 50, 24],
    &[4, 25, 9],
    &[1, 134, 108],
    &[2, 67, 43],
    &[2, 33, 15, 2, 34, 16],
    &[2, 33, 11, 2, 34, 12],
    &[2, 86, 68],
    &[4, 43, 27],
    &[4, 43, 19],
    &[4, 43, 15],
    &[2, 98, 78],
    &[4, 49, 31],
    &[2, 32, 14, 4, 33, 15],
    &[4, 39, 13, 1, 40, 14],
    &[2, 121, 97],
    &[2, 60, 38, 2, 61, 39],
    &[4, 40, 18, 2, 41, 19],
    &[4, 40, 14, 2, 41, 15],
    &[2, 146, 116],
    &[3, 58, 36, 2, 59, 37],
    &[4, 36, 16, 4, 37, 17],
    &[4, 36, 12, 4, 37, 13],
    &[2, 86, 68, 2, 87, 69],
    &[4, 69, 43, 1, 70, 44],
    &[6, 43, 19, 2, 44, 20],
    &[6, 43, 15, 2, 44, 16],
    &[4, 101, 81],
    &[1, 80, 50, 4, 81, 51],
    &[4, 50, 22, 4, 51, 23],
    &[3, 36, 12, 8, 37, 13],
    &[2, 116, 92, 2, 117, 93],
    &[6, 58, 36, 2, 59, 37],
    &[4, 46, 20, 6, 47, 21],
    &[7, 42, 14, 4, 43, 15],
    &[4, 133, 107],
    &[8, 59, 37, 1, 60, 38],
    &[8, 44, 20, 4, 45, 21],
    &[12, 33, 11, 4, 34, 12],
    &[3, 145, 115, 1, 146, 116],
    &[4, 64, 40, 5, 65, 41],
    &[11, 36, 16, 5, 37, 17],
    &[11, 36, 12, 5, 37, 13],
    &[5, 109, 87, 1, 110, 88],
    &[5, 65, 41, 5, 66, 42],
    &[5, 54, 24, 7, 55, 25],
    &[11, 36, 12, 7, 37, 13],
    &[5, 122, 98, 1, 123, 99],
    &[7, 73, 45, 3, 74, 46],
    &[15, 43, 19, 2, 44, 20],
    &[3, 45, 15, 13, 46, 16],
    &[1, 135, 107, 5, 136, 108],
    &[10, 74, 46, 1, 75, 47],
    &[1, 50, 22, 15, 51, 23],
    &[2, 42, 14, 17, 43, 15],
    &[5, 150, 120, 1, 151, 121],
    &[9, 69, 43, 4, 70, 44],
    &[17, 50, 22, 1, 51, 23],
    &[2, 42, 14, 19, 43, 15],
    &[3, 141, 113, 4, 142, 114],
    &[3, 70, 44, 11, 71, 45],
    &[17, 47, 21, 4, 48, 22],
    &[9, 39, 13, 16, 40, 14],
    &[3, 135, 107, 5, 136, 108],
    &[3, 67, 41, 13, 68, 42],
    &[15, 54, 24, 5, 55, 25],
    &[15, 43, 15, 10, 44, 16],
    &[4, 144, 116, 4, 145, 117],
    &[17, 68, 42],
    &[17, 50, 22, 6, 51, 23],
    &[19, 46, 16, 6, 47, 17],
    &[2, 139, 111, 7, 140, 112],
    &[17, 74, 46],
    &[7, 54, 24, 16, 55, 25],
    &[34, 37, 13],
    &[4, 151, 121, 5, 152, 122],
    &[4, 75, 47, 14, 76, 48],
    &[11, 54, 24, 14, 55, 25],
    &[16, 45, 15, 14, 46, 16],
    &[6, 147, 117, 4, 148, 118],
    &[6, 73, 45, 14, 74, 46],
    &[11, 54, 24, 16, 55, 25],
    &[30, 46, 16, 2, 47, 17],
    &[8, 132, 106, 4, 133, 107],
    &[8, 75, 47, 13, 76, 48],
    &[7, 54, 24, 22, 55, 25],
    &[22, 45, 15, 13, 46, 16],
    &[10, 142, 114, 2, 143, 115],
    &[19, 74, 46, 4, 75, 47],
    &[28, 50, 22, 6, 51, 23],
    &[33, 46, 16, 4, 47, 17],
    &[8, 152, 122, 4, 153, 123],
    &[22, 73, 45, 3, 74, 46],
    &[8, 53, 23, 26, 54, 24],
    &[12, 45, 15, 28, 46, 16],
    &[3, 147, 117, 10, 148, 118],
    &[3, 73, 45, 23, 74, 46],
    &[4, 54, 24, 31, 55, 25],
    &[11, 45, 15, 31, 46, 16],
    &[7, 146, 116, 7, 147, 117],
    &[21, 73, 45, 7, 74, 46],
    &[1, 53, 23, 37, 54, 24],
    &[19, 45, 15, 26, 46, 16],
    &[5, 145, 115, 10, 146, 116],
    &[19, 75, 47, 10, 76, 48],
    &[15, 54, 24, 25, 55, 25],
    &[23, 45, 15, 25, 46, 16],
    &[13, 145, 115, 3, 146, 116],
    &[2, 74, 46, 29, 75, 47],
    &[42, 54, 24, 1, 55, 25],
    &[23, 45, 15, 28, 46, 16],
    &[17, 145, 115],
    &[10, 74, 46, 23, 75, 47],
    &[10, 54, 24, 35, 55, 25],
    &[19, 45, 15, 35, 46, 16],
    &[17, 145, 115, 1, 146, 116],
    &[14, 74, 46, 21, 75, 47],
    &[29, 54, 24, 19, 55, 25],
    &[11, 45, 15, 46, 46, 16],
    &[13, 145, 115, 6, 146, 116],
    &[14, 74, 46, 23, 75, 47],
    &[44, 54, 24, 7, 55, 25],
    &[59, 46, 16, 1, 47, 17],
    &[12, 151, 121, 7, 152, 122],
    &[12, 75, 47, 26, 76, 48],
    &[39, 54, 24, 14, 55, 25],
    &[22, 45, 15, 41, 46, 16],
    &[6, 151, 121, 14, 152, 122],
    &[6, 75, 47, 34, 76, 48],
    &[46, 54, 24, 10, 55, 25],
    &[2, 45, 15, 64, 46, 16],
    &[17, 152, 122, 4, 153, 123],
    &[29, 74, 46, 14, 75, 47],
    &[49, 54, 24, 10, 55, 25],
    &[24, 45, 15, 46, 46, 16],
    &[4, 152, 122, 18, 153, 123],
    &[13, 74, 46, 32, 75, 47],
    &[48, 54, 24, 14, 55, 25],
    &[42, 45, 15, 32, 46, 16],
    &[20, 147, 117, 4, 148, 118],
    &[40, 75, 47, 7, 76, 48],
    &[43, 54, 24, 22, 55, 25],
    &[10, 45, 15, 67, 46, 16],
    &[19, 148, 118, 6, 149, 119],
    &[18, 75, 47, 31, 76, 48],
    &[34, 54, 24, 34, 55, 25],
    &[20, 45, 15, 61, 46, 16],
];

const PATTERN_POSITION_TABLE: &[&[i32]] = &[
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
    &[6, 26, 50, 74],
    &[6, 30, 54, 78],
    &[6, 30, 56, 82],
    &[6, 30, 58, 86],
    &[6, 34, 62, 90],
    &[6, 28, 50, 72, 94],
    &[6, 26, 50, 74, 98],
    &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106],
    &[6, 32, 58, 84, 110],
    &[6, 30, 58, 86, 114],
    &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122],
    &[6, 30, 54, 78, 102, 126],
    &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134],
    &[6, 34, 60, 86, 112, 138],
    &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146],
    &[6, 30, 54, 78, 102, 126, 150],
    &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158],
    &[6, 32, 58, 84, 110, 136, 162],
    &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];

const PAD0: u32 = 0xec;
const PAD1: u32 = 0x11;
const ECI_BITS: usize = 12;

struct Tables {
    exp: [u32; 256],
    log: [u32; 256],
}

fn tables() -> &'static Tables {
    static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut exp = [0u32; 256];
        let mut log = [0u32; 256];
        for (i, e) in exp.iter_mut().enumerate().take(8) {
            *e = 1 << i;
        }
        for i in 8..256 {
            exp[i] = exp[i - 4] ^ exp[i - 5] ^ exp[i - 6] ^ exp[i - 8];
        }
        for i in 0..255 {
            log[exp[i] as usize] = i as u32;
        }
        Tables { exp, log }
    })
}

fn glog(n: u32) -> i64 {
    assert!(n >= 1, "The index value must be between 0 and 255.");
    tables().log[n as usize] as i64
}

fn gexp(mut n: i64) -> u32 {
    while n < 0 {
        n += 255;
    }
    while n >= 256 {
        n -= 255;
    }
    tables().exp[n as usize]
}

struct Polynomial(Vec<u32>);

impl Polynomial {
    fn new(num: &[u32], shift: usize) -> Self {
        let offset = num.iter().take_while(|&&n| n == 0).count();
        let mut v = vec![0; num.len() - offset + shift];
        v[..num.len() - offset].copy_from_slice(&num[offset..]);
        Polynomial(v)
    }

    fn multiply(&self, e: &Polynomial) -> Polynomial {
        let mut num = vec![0u32; self.0.len() + e.0.len() - 1];
        for i in 0..self.0.len() {
            for j in 0..e.0.len() {
                num[i + j] ^= gexp(glog(self.0[i]) + glog(e.0[j]));
            }
        }
        Polynomial::new(&num, 0)
    }

    /// The remainder of the division by e, worked out in one vector: each
    /// step's leading zeros skipped, not copied off into a new one
    fn modulo(&self, e: &Polynomial) -> Polynomial {
        let mut num = self.0.clone();
        let mut start = 0;
        let mut logs: Vec<i64> = Vec::new();
        while num.len() - start >= e.0.len() {
            if logs.is_empty() {
                logs = e.0.iter().map(|&c| glog(c)).collect();
            }
            let ratio = glog(num[start]) - logs[0];
            for (i, &l) in logs.iter().enumerate() {
                num[start + i] ^= gexp(l + ratio);
            }
            while start < num.len() && num[start] == 0 {
                start += 1;
            }
        }
        num.drain(..start);
        Polynomial(num)
    }
}

fn error_correct_polynomial(length: usize) -> Polynomial {
    let mut p = Polynomial::new(&[1], 0);
    for i in 0..length {
        p = p.multiply(&Polynomial::new(&[1, gexp(i as i64)], 0));
    }
    p
}

fn mask(pattern: u32, i: usize, j: usize) -> bool {
    match pattern {
        0 => (i + j).is_multiple_of(2),
        1 => i.is_multiple_of(2),
        2 => j.is_multiple_of(3),
        3 => (i + j).is_multiple_of(3),
        4 => (i / 2 + j / 3).is_multiple_of(2),
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3).is_multiple_of(2),
        _ => ((i * j) % 3 + (i + j) % 2).is_multiple_of(2),
    }
}

fn lost_point(modules: &[Vec<bool>]) -> i64 {
    let n = modules.len() as i64;
    let mut lost = 0i64;
    let dark = |across: bool, i: i64, j: i64| -> bool {
        if j < 0 || j >= n {
            return false;
        }
        if across { modules[j as usize][i as usize] } else { modules[i as usize][j as usize] }
    };
    let is_light = |across: bool, i: i64, from: i64, to: i64| (from..to).all(|j| !dark(across, i, j));
    for across in [false, true] {
        for i in 0..n {
            let mut run = 1;
            for j in 1..=n {
                if j < n && dark(across, i, j) == dark(across, i, j - 1) {
                    run += 1;
                    continue;
                }
                if run >= 5 {
                    lost += 3 + run - 5;
                }
                run = 1;
            }
            let mut j = 0;
            while j + 6 < n {
                if dark(across, i, j)
                    && !dark(across, i, j + 1)
                    && dark(across, i, j + 2)
                    && dark(across, i, j + 3)
                    && dark(across, i, j + 4)
                    && !dark(across, i, j + 5)
                    && dark(across, i, j + 6)
                    && (is_light(across, i, j - 4, j) || is_light(across, i, j + 7, j + 11))
                {
                    lost += 40;
                }
                j += 1;
            }
        }
    }
    let n = n as usize;
    for r in 0..n - 1 {
        for c in 0..n - 1 {
            let d = modules[r][c];
            if d == modules[r + 1][c] && d == modules[r][c + 1] && d == modules[r + 1][c + 1] {
                lost += 3;
            }
        }
    }
    let dark_count = modules.iter().flatten().filter(|&&d| d).count() as i64;
    let total = (n * n) as i64;
    lost += ((2 * dark_count - total).abs() * 10 / total) * 10;
    lost
}

fn bch_digit(mut data: u32) -> i32 {
    let mut d = 0;
    while data != 0 {
        d += 1;
        data >>= 1;
    }
    d
}

const G15: u32 = (1 << 10) | (1 << 8) | (1 << 5) | (1 << 4) | (1 << 2) | (1 << 1) | 1;
const G15_MASK: u32 = (1 << 14) | (1 << 12) | (1 << 10) | (1 << 4) | (1 << 1);
const G18: u32 = (1 << 12) | (1 << 11) | (1 << 10) | (1 << 9) | (1 << 8) | (1 << 5) | (1 << 2) | 1;

fn bch_type_info(data: u32) -> u32 {
    let mut d = data << 10;
    while bch_digit(d) - bch_digit(G15) >= 0 {
        d ^= G15 << (bch_digit(d) - bch_digit(G15));
    }
    ((data << 10) | d) ^ G15_MASK
}

fn bch_type_number(data: u32) -> u32 {
    let mut d = data << 12;
    while bch_digit(d) - bch_digit(G18) >= 0 {
        d ^= G18 << (bch_digit(d) - bch_digit(G18));
    }
    (data << 12) | d
}

fn table_index(level: u32) -> usize {
    match level {
        LEVEL_L => 0,
        LEVEL_M => 1,
        LEVEL_Q => 2,
        _ => 3,
    }
}

/// (total count, data count) of each block
fn rs_blocks(type_number: usize, level: u32) -> Vec<(usize, usize)> {
    let row = RS_BLOCK_TABLE[(type_number - 1) * 4 + table_index(level)];
    let mut list = Vec::new();
    for i in 0..row.len() / 3 {
        for _ in 0..row[3 * i] {
            list.push((row[3 * i + 1], row[3 * i + 2]));
        }
    }
    list
}

fn data_count(type_number: usize, level: u32) -> usize {
    rs_blocks(type_number, level).iter().map(|b| b.1).sum()
}

fn character_count_bits(type_number: usize) -> usize {
    if type_number < 10 { 8 } else { 16 }
}

fn length_in_bits(data_length: usize, eci: bool, type_number: usize) -> usize {
    4 + character_count_bits(type_number) + 8 * data_length + if eci { ECI_BITS } else { 0 }
}

fn level_name(level: u32) -> &'static str {
    ["M", "L", "H", "Q"][level as usize]
}

struct BitBuffer {
    buffer: Vec<u8>,
    length: usize,
}

impl BitBuffer {
    fn put(&mut self, num: u32, length: usize) {
        for i in 0..length {
            self.put_bit((num >> (length - i - 1)) & 1 == 1);
        }
    }
    fn put_bit(&mut self, bit: bool) {
        if self.length == self.buffer.len() * 8 {
            self.buffer.extend_from_slice(&[0; 32]);
        }
        if bit {
            self.buffer[self.length / 8] |= 0x80 >> (self.length % 8);
        }
        self.length += 1;
    }
}

/// How many bytes the text is, and the most a QR code at the level takes
pub fn qr_bytes(text: &str, level: u32) -> (usize, usize) {
    let eci = text.bytes().any(|b| b > 127);
    (text.len(), (data_count(40, level) * 8 - length_in_bits(0, eci, 40)) / 8)
}

/// The dark modules of the QR code of the text, row by row
pub fn qr_modules(text: &str, level: u32) -> Result<Vec<Vec<bool>>, String> {
    let data = text.as_bytes();
    let eci = data.iter().any(|&b| b > 127);
    let type_number =
        (4..=40).find(|&t| length_in_bits(data.len(), eci, t) <= data_count(t, level) * 8).ok_or_else(|| {
            let max = (data_count(40, level) * 8 - length_in_bits(0, eci, 40)) / 8;
            format!(
                "The data is too long for a QR code at level {}: {} bytes, at most {}.",
                level_name(level),
                data.len(),
                max
            )
        })?;
    let count = 4 * type_number + 17;
    let mut q =
        Maker { modules: vec![vec![false; count]; count], reserved: vec![vec![false; count]; count], count, level };
    let bytes = create_data(data, eci, type_number, level)?;
    q.setup_position_probe_pattern(0, 0);
    q.setup_position_probe_pattern(count as i32 - 7, 0);
    q.setup_position_probe_pattern(0, count as i32 - 7);
    q.setup_position_adjust_pattern(type_number);
    q.setup_timing_pattern();
    let mut modules = std::mem::take(&mut q.modules);
    q.setup_type_info(&mut modules, 0);
    q.modules = modules;
    if type_number >= 7 {
        q.setup_type_number(type_number);
    }
    q.map_data(&bytes);
    let mut best: Option<(i64, Vec<Vec<bool>>)> = None;
    for pattern in 0..8 {
        let m = q.apply_mask(pattern);
        let lost = lost_point(&m);
        if best.as_ref().is_none_or(|b| lost < b.0) {
            best = Some((lost, m));
        }
    }
    Ok(best.unwrap().1)
}

struct Maker {
    modules: Vec<Vec<bool>>,
    reserved: Vec<Vec<bool>>,
    count: usize,
    level: u32,
}

impl Maker {
    fn set(&mut self, row: usize, col: usize, dark: bool) {
        self.modules[row][col] = dark;
        self.reserved[row][col] = true;
    }

    fn apply_mask(&mut self, pattern: u32) -> Vec<Vec<bool>> {
        let n = self.count;
        let mut m = vec![vec![false; n]; n];
        for (r, row) in m.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                let mut d = self.modules[r][c];
                if !self.reserved[r][c] && mask(pattern, r, c) {
                    d = !d;
                }
                *cell = d;
            }
        }
        self.setup_type_info(&mut m, pattern);
        m
    }

    fn map_data(&mut self, data: &[u8]) {
        let n = self.count as i64;
        let mut inc = -1i64;
        let mut row = n - 1;
        let mut bit_index = 7i32;
        let mut byte_index = 0usize;
        let mut col = n - 1;
        while col > 0 {
            if col == 6 {
                col -= 1;
            }
            loop {
                for c in 0..2 {
                    let (r, cc) = (row as usize, (col - c) as usize);
                    if !self.reserved[r][cc] {
                        let dark = byte_index < data.len() && (data[byte_index] >> bit_index) & 1 == 1;
                        self.modules[r][cc] = dark;
                        bit_index -= 1;
                        if bit_index == -1 {
                            byte_index += 1;
                            bit_index = 7;
                        }
                    }
                }
                row += inc;
                if row < 0 || n <= row {
                    row -= inc;
                    inc = -inc;
                    break;
                }
            }
            col -= 2;
        }
    }

    fn setup_position_adjust_pattern(&mut self, type_number: usize) {
        let pos = PATTERN_POSITION_TABLE[type_number - 1];
        for &row in pos {
            for &col in pos {
                if self.reserved[row as usize][col as usize] {
                    continue;
                }
                for r in -2i32..=2 {
                    for c in -2i32..=2 {
                        self.set(
                            (row + r) as usize,
                            (col + c) as usize,
                            r == -2 || r == 2 || c == -2 || c == 2 || (r == 0 && c == 0),
                        );
                    }
                }
            }
        }
    }

    fn setup_position_probe_pattern(&mut self, row: i32, col: i32) {
        let n = self.count as i32;
        for r in -1..=7 {
            for c in -1..=7 {
                if row + r <= -1 || n <= row + r || col + c <= -1 || n <= col + c {
                    continue;
                }
                let dark = ((0..=6).contains(&r) && (c == 0 || c == 6))
                    || ((0..=6).contains(&c) && (r == 0 || r == 6))
                    || ((2..=4).contains(&r) && (2..=4).contains(&c));
                self.set((row + r) as usize, (col + c) as usize, dark);
            }
        }
    }

    fn setup_timing_pattern(&mut self) {
        for r in 8..self.count - 8 {
            if !self.reserved[r][6] {
                self.set(r, 6, r % 2 == 0);
            }
        }
        for c in 8..self.count - 8 {
            if !self.reserved[6][c] {
                self.set(6, c, c % 2 == 0);
            }
        }
    }

    fn setup_type_number(&mut self, type_number: usize) {
        let bits = bch_type_number(type_number as u32);
        for i in 0..18 {
            let dark = (bits >> i) & 1 == 1;
            self.set(i / 3, i % 3 + self.count - 8 - 3, dark);
            self.set(i % 3 + self.count - 8 - 3, i / 3, dark);
        }
    }

    fn setup_type_info(&mut self, modules: &mut [Vec<bool>], pattern: u32) {
        let bits = bch_type_info((self.level << 3) | pattern);
        let n = self.count;
        let reserved = &mut self.reserved;
        let mut put = |row: usize, col: usize, dark: bool| {
            modules[row][col] = dark;
            reserved[row][col] = true;
        };
        for i in 0..15 {
            let dark = (bits >> i) & 1 == 1;
            if i < 6 {
                put(i, 8, dark);
            } else if i < 8 {
                put(i + 1, 8, dark);
            } else {
                put(n - 15 + i, 8, dark);
            }
        }
        for i in 0..15 {
            let dark = (bits >> i) & 1 == 1;
            if i < 8 {
                put(8, n - i - 1, dark);
            } else if i < 9 {
                put(8, 15 - i, dark);
            } else {
                put(8, 15 - i - 1, dark);
            }
        }
        put(n - 8, 8, true);
    }
}

fn create_data(data: &[u8], eci: bool, type_number: usize, level: u32) -> Result<Vec<u8>, String> {
    let blocks = rs_blocks(type_number, level);
    let mut buffer = BitBuffer { buffer: vec![0; 32], length: 0 };
    if eci {
        buffer.put(7, 4);
        buffer.put(26, 8);
    }
    buffer.put(4, 4);
    buffer.put(data.len() as u32, character_count_bits(type_number));
    for &b in data {
        buffer.put(b as u32, 8);
    }
    let total: usize = blocks.iter().map(|b| b.1).sum();
    if buffer.length > total * 8 {
        return Err(format!("String length overflow. ({}>{})", buffer.length, total * 8));
    }
    if buffer.length + 4 <= total * 8 {
        buffer.put(0, 4);
    }
    while !buffer.length.is_multiple_of(8) {
        buffer.put_bit(false);
    }
    loop {
        if buffer.length >= total * 8 {
            break;
        }
        buffer.put(PAD0, 8);
        if buffer.length >= total * 8 {
            break;
        }
        buffer.put(PAD1, 8);
    }
    let mut offset = 0;
    let (mut max_dc, mut max_ec) = (0, 0);
    let mut dcdata = Vec::new();
    let mut ecdata = Vec::new();
    // The blocks of a code share one count of error correction bytes, or
    // two: its polynomial made once for each, not for every block
    let mut generators: Vec<(usize, Polynomial)> = Vec::new();
    for &(total_count, dc_count) in &blocks {
        let ec_count = total_count - dc_count;
        max_dc = max_dc.max(dc_count);
        max_ec = max_ec.max(ec_count);
        let dc: Vec<u32> = (0..dc_count).map(|i| buffer.buffer[i + offset] as u32).collect();
        offset += dc_count;
        if !generators.iter().any(|(n, _)| *n == ec_count) {
            generators.push((ec_count, error_correct_polynomial(ec_count)));
        }
        let rs = &generators.iter().find(|(n, _)| *n == ec_count).unwrap().1;
        let raw = Polynomial::new(&dc, rs.0.len() - 1);
        let m = raw.modulo(rs);
        let ec_len = rs.0.len() - 1;
        let ec: Vec<u32> = (0..ec_len)
            .map(|i| {
                let k = i as i64 + m.0.len() as i64 - ec_len as i64;
                if k >= 0 { m.0[k as usize] } else { 0 }
            })
            .collect();
        dcdata.push(dc);
        ecdata.push(ec);
    }
    let mut out = Vec::with_capacity(blocks.iter().map(|b| b.0).sum());
    for i in 0..max_dc {
        for d in &dcdata {
            if i < d.len() {
                out.push(d[i] as u8);
            }
        }
    }
    for i in 0..max_ec {
        for e in &ecdata {
            if i < e.len() {
                out.push(e[i] as u8);
            }
        }
    }
    Ok(out)
}

/// A QR code drawn on the page as the rows of its dark modules: in a Figure of its description, or an artifact
pub fn draw_qr_code(
    page: &mut crate::page::PageRef,
    text: &str,
    x_in: f64,
    y_in: f64,
    module_length: f64,
    alt: &str,
    level: u32,
) -> Result<(), String> {
    draw_qr_code_in(page, text, x_in, y_in, module_length, alt, level, 0x000000)
}

/// draw_qr_code, its modules in the color, as 0xRRGGBB
#[allow(clippy::too_many_arguments)]
pub fn draw_qr_code_in(
    page: &mut crate::page::PageRef,
    text: &str,
    x_in: f64,
    y_in: f64,
    module_length: f64,
    alt: &str,
    level: u32,
    color: i64,
) -> Result<(), String> {
    use crate::font::f;
    let modules = qr_modules(text, level)?;
    let count = modules.len();
    let (x, y) = (f(x_in), f(y_in));
    let m1 = if module_length > 0.0 { f(module_length) } else { 2.0 };
    let size = f(m1 * count as f64);
    if !alt.is_empty() {
        page.add_bdc("Figure", "", "", alt);
    } else {
        page.add_artifact_bmc();
    }
    page.save_graphics_state();
    page.set_brush_color(color);
    for (row, r) in modules.iter().enumerate() {
        let mut col = 0;
        while col < count {
            if !r[col] {
                col += 1;
                continue;
            }
            let start = col;
            while col < count && r[col] {
                col += 1;
            }
            page.fill_rect(f(x + f(start as f64 * m1)), f(y + f(row as f64 * m1)), f((col - start) as f64 * m1), m1);
        }
    }
    page.restore_graphics_state();
    if !alt.is_empty() {
        page.set_figure_bounding_box(x, y, size, size);
    }
    page.add_emc();
    Ok(())
}
