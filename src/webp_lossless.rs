//! The decoder of a lossless WebP image, and of the alpha of a lossy one

use crate::webp::{END, clamp};
use crate::webp_tables::{CODE_LENGTH_ORDER, DISTANCES};

type R<T> = Result<T, String>;

const LITERALS: usize = 256; // The values of a color, before the lengths in the first code
const LENGTHS: usize = 24;
const TABLE_BITS: usize = 8;

const RED_BLUE: u32 = 0x00FF00FF;
const ALPHA_GREEN: u32 = 0xFF00FF00;
const BLACK: u32 = 0xFF000000;

/// The size in the header of a lossless image, 5 bytes
pub(crate) fn size_of(data: &[u8]) -> R<(usize, usize)> {
    let &[signature, a, b, c, d, ..] = data else { return Err(END.into()) };
    if signature != 0x2F {
        return Err("Invalid header of the lossless WebP image.".into());
    }
    let header = u32::from_le_bytes([a, b, c, d]) as usize;
    if header >> 29 != 0 {
        return Err("Unknown version of the lossless WebP image.".into());
    }
    Ok(((header & 0x3FFF) + 1, (header >> 14 & 0x3FFF) + 1))
}

fn invalid_code<T>() -> R<T> {
    Err("Invalid prefix code in the WebP image.".into())
}

/// The bits, the least of a byte first
struct Bits<'a> {
    data: &'a [u8],
    at: usize,    // The next byte
    value: u64,   // The bits read from the bytes and not yet taken
    count: usize, // How many they are; past the end of the data they are zeros
    past: usize,  // The zeros added past the end
}

/// A prefix code: a table of the symbols of the codes of up to 8 bits, by the
/// next bits, and the symbols of the longer ones in the order of their codes
struct Code {
    bits: usize,
    table: Vec<u16>,  // A symbol, shifted by 4, and the length of its code, or 0 for a longer one
    counts: Vec<u16>, // How many of the longer codes have each length
    symbols: Vec<u16>,
    first: usize, // The first code of a bit more than the table
}

/// The n bits of the value from the last to the first
fn reverse(value: usize, n: usize) -> usize {
    (value as u32).reverse_bits() as usize >> (32 - n)
}

impl Code {
    /// The prefix code whose symbols have codes of the lengths, 0 for a symbol
    /// without one. The code has to be complete, but for that of one symbol,
    /// which takes no bits.
    fn new(lengths: &[u8]) -> R<Code> {
        let mut numbers = [0usize; 16];
        let mut last = 0;
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                numbers[length as usize] += 1;
                last = symbol;
            }
        }
        let (mut used, mut longest, mut space) = (0, 0, 0);
        for (length, &number) in numbers.iter().enumerate().skip(1) {
            used += number;
            space += number << (15 - length);
            if number > 0 {
                longest = length;
            }
        }
        if used == 1 {
            let table = vec![(last << 4) as u16];
            return Ok(Code { bits: 0, table, counts: Vec::new(), symbols: Vec::new(), first: 0 });
        }
        if space != 1 << 15 {
            return invalid_code();
        }
        let bits = longest.min(TABLE_BITS);
        let mut codes = [0usize; 17]; // The next code of each length
        let mut offsets = [0usize; 16]; // And the place of its symbol
        let (mut code, mut longer) = (0, 0);
        for length in 1..16 {
            code <<= 1;
            codes[length] = code;
            code += numbers[length];
            if length > bits {
                offsets[length] = longer;
                longer += numbers[length];
            }
        }
        let first = codes[bits + 1];
        let counts = numbers[bits + 1..longest + 1].iter().map(|&n| n as u16).collect();
        let mut table = vec![0u16; 1 << bits];
        let mut symbols = vec![0u16; longer];
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = length as usize;
            if length == 0 {
                continue;
            }
            if length > bits {
                symbols[offsets[length]] = symbol as u16;
                offsets[length] += 1;
                continue;
            }
            // A code is read from its first bit, the least of the table's index
            let reversed = reverse(codes[length], length);
            codes[length] += 1;
            for entry in table[reversed..].iter_mut().step_by(1 << length) {
                *entry = (symbol << 4 | length) as u16;
            }
        }
        Ok(Code { bits, table, counts, symbols, first })
    }
}

/// The five prefix codes of a part of the image: of the green, the lengths and
/// the color cache; of the red; the blue; the alpha; the distances
type Group = [Code; 5];

/// How many blocks of 1 << bits pixels the size takes
fn blocks_of(size: usize, bits: usize) -> usize {
    size.div_ceil(1 << bits)
}

impl Bits<'_> {
    /// Makes at least 32 bits ready
    fn fill(&mut self) {
        while self.count < 32 {
            if let Some(&byte) = self.data.get(self.at) {
                self.value |= (byte as u64) << self.count;
                self.at += 1;
            } else {
                self.past += 8;
            }
            self.count += 8;
        }
    }

    /// The number in the next n bits, at most 24
    fn read(&mut self, n: usize) -> usize {
        self.fill();
        let number = self.value & ((1 << n) - 1);
        self.value >>= n;
        self.count -= n;
        number as usize
    }

    /// The error of bits taken past the end of the data
    fn check(&self) -> R<()> {
        if self.past > self.count { Err(END.into()) } else { Ok(()) }
    }

    /// Reads a symbol of the prefix code
    fn symbol(&mut self, c: &Code) -> R<usize> {
        if self.count < 32 {
            self.fill();
        }
        let index = self.value as usize & (c.table.len() - 1);
        let entry = c.table[index] as usize;
        let length = entry & 15;
        if length != 0 || c.bits == 0 {
            self.value >>= length;
            self.count -= length;
            return Ok(entry >> 4);
        }
        // The codes of a length follow one another, and those of the next length
        // follow the last of them with a bit more
        let mut code = reverse(index, c.bits);
        let mut value = self.value >> c.bits;
        let (mut first, mut at) = (c.first, 0);
        for (i, &number) in c.counts.iter().enumerate() {
            let number = number as usize;
            code = code << 1 | (value & 1) as usize;
            value >>= 1;
            if code < first + number {
                self.value = value;
                self.count -= c.bits + i + 1;
                return Ok(c.symbols[at + code - first] as usize);
            }
            at += number;
            first = (first + number) << 1;
        }
        invalid_code()
    }

    /// Reads a prefix code of the number of symbols
    fn read_code(&mut self, size: usize) -> R<Code> {
        let mut lengths = vec![0u8; size];
        if self.read(1) == 1 {
            // One or two symbols. A distance has 40, and the numbers here can be larger
            let two = self.read(1) == 1;
            let bits = 1 + 7 * self.read(1);
            let symbol = self.read(bits);
            let Some(length) = lengths.get_mut(symbol) else { return invalid_code() };
            *length = 1;
            if two {
                let symbol = self.read(8);
                let Some(length) = lengths.get_mut(symbol) else { return invalid_code() };
                *length = 1;
            }
            return Code::new(&lengths);
        }
        let mut code_lengths = [0u8; 19];
        let number = 4 + self.read(4);
        for &at in &CODE_LENGTH_ORDER[..number] {
            code_lengths[at as usize] = self.read(3) as u8;
        }
        let mut left = size; // The lengths and the repeats to read
        if self.read(1) == 1 {
            let bits = 2 + 2 * self.read(3);
            left = 2 + self.read(bits);
            if left > size {
                return invalid_code();
            }
        }
        let code = Code::new(&code_lengths)?;
        let mut previous = 8;
        let mut at = 0;
        while at < size && left > 0 {
            left -= 1;
            let symbol = self.symbol(&code)?;
            let (length, repeat) = match symbol {
                0 => (0, 1),
                1..=15 => {
                    previous = symbol as u8;
                    (previous, 1)
                }
                16 => (previous, 3 + self.read(2)),
                17 => (0, 3 + self.read(3)),
                _ => (0, 11 + self.read(7)),
            };
            let Some(repeated) = lengths.get_mut(at..at + repeat) else { return invalid_code() };
            repeated.fill(length);
            at += repeat;
        }
        Code::new(&lengths)
    }

    fn read_group(&mut self, cache_size: usize) -> R<Group> {
        let mut read = |size| {
            let code = self.read_code(size)?;
            self.check()?;
            Ok::<Code, String>(code)
        };
        Ok([read(LITERALS + LENGTHS + cache_size)?, read(LITERALS)?, read(LITERALS)?, read(LITERALS)?, read(40)?])
    }

    /// The length or the distance of the prefix, with its bits
    fn read_lz77(&mut self, prefix: usize) -> usize {
        if prefix < 4 {
            return prefix + 1;
        }
        let extra = (prefix - 2) >> 1;
        ((2 + (prefix & 1)) << extra) + self.read(extra) + 1
    }

    /// Reads the pixels of an image, or of one of the small images of its
    /// transforms and its groups of codes, which has a single group
    fn read_pixels(&mut self, width: usize, height: usize, main: bool, capacity: usize) -> R<Vec<u32>> {
        let mut cache_bits = 0;
        let mut cache = Vec::new();
        if self.read(1) == 1 {
            cache_bits = self.read(4);
            if !(1..=11).contains(&cache_bits) {
                return Err("Invalid color cache in the WebP image.".into());
            }
            cache = vec![0u32; 1 << cache_bits];
        }
        // The groups by their number, and which of them each block has
        let mut groups = Vec::new();
        let mut blocks = Vec::new();
        let (mut block_bits, mut block_columns) = (0, 0);
        if main && self.read(1) == 1 {
            block_bits = self.read(3) + 2;
            block_columns = blocks_of(width, block_bits);
            blocks = self.read_pixels(block_columns, blocks_of(height, block_bits), false, 0)?;
            for block in &mut blocks {
                *block = *block >> 8 & 0xFFFF;
            }
            let last = blocks.iter().max().map_or(0, |&last| last as usize);
            let mut used = vec![false; last + 1];
            for &group in &blocks {
                used[group as usize] = true;
            }
            // A group no block has is read and not kept: the number of a block
            // can be 65,535 in an image of a few pixels
            for used in used {
                let group = self.read_group(cache.len())?;
                groups.push(used.then_some(group));
            }
        } else {
            groups.push(Some(self.read_group(cache.len())?));
        }

        let size = width * height;
        let mut pixels: Vec<u32> = Vec::with_capacity(size.max(capacity));
        let mut group_at = 0;
        let mut cached = 0; // The pixels in the color cache
        let (mut x, mut y) = (0, 0);
        while pixels.len() < size {
            if !blocks.is_empty() {
                group_at = blocks[(y >> block_bits) * block_columns + (x >> block_bits)] as usize;
            }
            let Some(group) = &groups[group_at] else { return invalid_code() };
            let symbol = self.symbol(&group[0])?;
            if symbol < LITERALS {
                let red = self.symbol(&group[1])? as u8;
                let blue = self.symbol(&group[2])? as u8;
                let alpha = self.symbol(&group[3])? as u8;
                pixels.push(u32::from_be_bytes([alpha, red, symbol as u8, blue]));
                x += 1;
            } else if symbol < LITERALS + LENGTHS {
                let length = self.read_lz77(symbol - LITERALS);
                let prefix = self.symbol(&group[4])?;
                let mut distance = self.read_lz77(prefix);
                if distance > 120 {
                    distance -= 120;
                } else {
                    let (left, up) = DISTANCES[distance - 1];
                    distance = (left as i64 + up as i64 * width as i64).max(1) as usize;
                }
                if distance > pixels.len() || length > size - pixels.len() {
                    self.check()?;
                    return Err("Invalid distance in the WebP image.".into());
                }
                let from = pixels.len() - distance;
                if distance >= length {
                    pixels.extend_from_within(from..from + length);
                } else {
                    for i in from..from + length {
                        pixels.push(pixels[i]);
                    }
                }
                x += length;
            } else {
                for &pixel in &pixels[cached..] {
                    cache[(pixel.wrapping_mul(0x1E35A7BD) >> (32 - cache_bits)) as usize] = pixel;
                }
                cached = pixels.len();
                pixels.push(cache[symbol - LITERALS - LENGTHS]);
                x += 1;
            }
            if x >= width {
                // A stream that ended is not read as zeros for all of the rows
                self.check()?;
                y += x / width;
                x %= width;
            }
        }
        Ok(pixels)
    }
}

/// What is undone after the pixels are read. The bits are of the size of a
/// block, or of the pixels in one for a table, and the width is that of the
/// image it gives.
enum Transform {
    /// A prediction of each pixel from those before it
    Predictor { bits: usize, width: usize, blocks: Vec<u32> },
    /// A prediction of its red and blue from its green
    Color { bits: usize, width: usize, blocks: Vec<u32> },
    /// Its green, subtracted from its red and blue
    SubtractGreen,
    /// Its color, as a number in a table
    ColorTable { bits: usize, width: usize, colors: Vec<u32> },
}

/// The pixels of a lossless image, each its alpha, red, green and blue, from
/// the bytes after its size
pub(crate) fn decode(data: &[u8], width: usize, height: usize) -> R<Vec<u32>> {
    let mut r = Bits { data, at: 0, value: 0, count: 0, past: 0 };
    let mut transforms = Vec::new();
    let mut seen = 0;
    let mut columns = width; // Fewer when a table has several pixels in one
    while r.read(1) == 1 {
        let kind = r.read(2);
        if seen & 1 << kind != 0 {
            return Err("Repeated transform in the WebP image.".into());
        }
        seen |= 1 << kind;
        transforms.push(match kind {
            0 | 1 => {
                let bits = r.read(3) + 2;
                let blocks = r.read_pixels(blocks_of(columns, bits), blocks_of(height, bits), false, 0)?;
                if kind == 0 {
                    Transform::Predictor { bits, width: columns, blocks }
                } else {
                    Transform::Color { bits, width: columns, blocks }
                }
            }
            2 => Transform::SubtractGreen,
            _ => {
                let size = r.read(8) + 1;
                let mut colors = r.read_pixels(size, 1, false, 0)?;
                for i in 1..size {
                    colors[i] = add(colors[i], colors[i - 1]);
                }
                colors.resize(256, 0); // Transparent black past the colors
                let bits = match size {
                    0..=2 => 3,
                    3..=4 => 2,
                    5..=16 => 1,
                    _ => 0,
                };
                let width = columns;
                columns = blocks_of(columns, bits);
                Transform::ColorTable { bits, width, colors }
            }
        });
    }
    let mut pixels = r.read_pixels(columns, height, true, width * height)?;
    r.check()?;
    for transform in transforms.iter().rev() {
        match transform {
            Transform::Predictor { bits, width, blocks } => undo_predictor(&mut pixels, *bits, *width, blocks),
            Transform::Color { bits, width, blocks } => undo_color(&mut pixels, *bits, *width, blocks),
            Transform::SubtractGreen => {
                for pixel in &mut pixels {
                    let green = *pixel >> 8 & 0xFF;
                    *pixel = *pixel & ALPHA_GREEN | ((*pixel & RED_BLUE) + (green << 16 | green)) & RED_BLUE;
                }
            }
            Transform::ColorTable { bits, width, colors } => {
                undo_color_table(&mut pixels, *bits, *width, height, colors);
            }
        }
    }
    Ok(pixels)
}

/// The sum of two pixels, each of the four values on its own
fn add(a: u32, b: u32) -> u32 {
    (a & ALPHA_GREEN).wrapping_add(b & ALPHA_GREEN) & ALPHA_GREEN | ((a & RED_BLUE) + (b & RED_BLUE)) & RED_BLUE
}

/// The average of two pixels, each of the four values on its own and rounded
/// down
fn average(a: u32, b: u32) -> u32 {
    (a & b) + (((a ^ b) & 0xFEFEFEFE) >> 1)
}

/// Adds to each pixel its prediction from those before it
fn undo_predictor(pixels: &mut [u32], bits: usize, width: usize, blocks: &[u32]) {
    pixels[0] = add(pixels[0], BLACK);
    for i in 1..width {
        pixels[i] = add(pixels[i], pixels[i - 1]); // The top row, from the left
    }
    let block_columns = blocks_of(width, bits);
    for y in 1..pixels.len() / width {
        let row = y * width;
        pixels[row] = add(pixels[row], pixels[row - width]); // The left column, from above
        let modes = &blocks[(y >> bits) * block_columns..];
        let mut x = 1;
        while x < width {
            let mode = modes[x >> bits] >> 8 & 0x0F;
            let end = width.min(((x >> bits) + 1) << bits);
            for i in row + x..row + end {
                // The pixel after the one above the last of a row is the first of
                // the row, as the specification has it
                let (left, above) = (pixels[i - 1], pixels[i - width]);
                let (before, after) = (pixels[i - width - 1], pixels[i - width + 1]);
                let prediction = match mode {
                    1 => left,
                    2 => above,
                    3 => after,
                    4 => before,
                    5 => average(average(left, after), above),
                    6 => average(left, before),
                    7 => average(left, above),
                    8 => average(before, above),
                    9 => average(above, after),
                    10 => average(average(left, before), average(above, after)),
                    11 => select(left, above, before),
                    12 => clamp_full(left, above, before),
                    13 => clamp_half(average(left, above), before),
                    _ => BLACK,
                };
                pixels[i] = add(pixels[i], prediction);
            }
            x = end;
        }
    }
}

/// The left pixel or the one above, that closer to the sum of the two less the
/// one before
fn select(left: u32, above: u32, before: u32) -> u32 {
    let distance = |a: u32| -> u32 {
        let pairs = a.to_be_bytes().into_iter().zip(before.to_be_bytes());
        pairs.map(|(a, b)| a.abs_diff(b) as u32).sum()
    };
    // The distance of the sum from the left one is that of the others
    if distance(above) < distance(left) { left } else { above }
}

/// a + b - c, each of the four values on its own
fn clamp_full(a: u32, b: u32, c: u32) -> u32 {
    let (a, b, c) = (a.to_be_bytes(), b.to_be_bytes(), c.to_be_bytes());
    u32::from_be_bytes(std::array::from_fn(|i| clamp(a[i] as i32 + b[i] as i32 - c[i] as i32)))
}

/// a + (a - b)/2, each of the four values on its own
fn clamp_half(a: u32, b: u32) -> u32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    // Rounded toward 0
    u32::from_be_bytes(std::array::from_fn(|i| clamp(a[i] as i32 + (a[i] as i32 - b[i] as i32) / 2)))
}

/// Adds to the red and the blue of each pixel their predictions, of the red
/// from the green and of the blue from the green and the red
fn undo_color(pixels: &mut [u32], bits: usize, width: usize, blocks: &[u32]) {
    let block_columns = blocks_of(width, bits);
    let part = |factor: u8, color: u8| ((factor as i8 as i32 * color as i8 as i32) >> 5) as u8;
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        let blocks = &blocks[(y >> bits) * block_columns..];
        for (x, pixel) in row.iter_mut().enumerate() {
            let [_, red_to_blue, green_to_blue, green_to_red] = blocks[x >> bits].to_be_bytes();
            let [alpha, red, green, blue] = pixel.to_be_bytes();
            let red = red.wrapping_add(part(green_to_red, green));
            let blue = blue.wrapping_add(part(green_to_blue, green)).wrapping_add(part(red_to_blue, red));
            *pixel = u32::from_be_bytes([alpha, red, green, blue]);
        }
    }
}

/// Makes the pixels those whose colors are those of the table at their green,
/// which has 1, 2, 4 or 8 of them. They are written over the others, from the
/// last to the first, as none is before the one it is made of.
fn undo_color_table(pixels: &mut Vec<u32>, bits: usize, width: usize, height: usize, table: &[u32]) {
    let columns = blocks_of(width, bits);
    let each = 8 >> bits; // The bits of a pixel
    pixels.resize(width * height, 0);
    for y in (0..height).rev() {
        for x in (0..width).rev() {
            let green = (pixels[y * columns + (x >> bits)] >> 8 & 0xFF) as usize;
            let shift = (x & ((1 << bits) - 1)) * each;
            pixels[y * width + x] = table[green >> shift & ((1 << each) - 1)];
        }
    }
}
