//! The decoder of a lossy WebP image, a key frame of VP8

use crate::webp::{END, clamp, u24};
use crate::webp_tables::{
    BANDS, CHANCE_UPDATES, CHANCES, EXTRA_BASES, EXTRA_CHANCES, FIRST_FACTORS, MODE_CHANCES, OTHER_FACTORS, ZIGZAG,
};

type R<T> = Result<T, String>;

/// The size in the header of a lossy image, 10 bytes
pub(crate) fn size_of(data: &[u8]) -> R<(usize, usize)> {
    let &[tag, _, _, start @ .., a, b, c, d] = data.first_chunk::<10>().ok_or(END)?;
    // The first bit is 0 for a key frame, one drawn without another before it;
    // the version and the bit of a frame that is shown follow
    if tag & 1 != 0 || tag >> 1 & 7 > 3 || tag & 0x10 == 0 || start != [0x9D, 0x01, 0x2A] {
        return Err("Invalid header of the lossy WebP image.".into());
    }
    let size = |low, high| (u16::from_le_bytes([low, high]) & 0x3FFF) as usize;
    let (width, height) = (size(a, b), size(c, d));
    if width == 0 || height == 0 {
        return Err("Invalid size of the lossy WebP image.".into());
    }
    Ok((width, height))
}

/// Reads the bits of a lossy image, each coded with the probability that it is
/// 0, of 256
struct Bools<'a> {
    data: &'a [u8],
    at: usize,   // The next byte
    value: u64,  // The bits read, less the start of the interval
    count: i32,  // How many of them are past the first 8
    width: u32,  // The width of the interval, 128 to 255
    past: usize, // The bytes of zeros read past the end
}

impl<'a> Bools<'a> {
    fn new(data: &'a [u8]) -> Bools<'a> {
        Bools { data, at: 0, value: 0, count: -8, width: 255, past: 0 }
    }

    /// Reads a bit that is 0 with the probability, of 256
    fn bit(&mut self, probability: u8) -> bool {
        while self.count < 0 {
            self.value <<= 8;
            if let Some(&byte) = self.data.get(self.at) {
                self.value |= byte as u64;
                self.at += 1;
            } else {
                self.past += 1;
            }
            self.count += 8;
        }
        let split = 1 + (((self.width - 1) * probability as u32) >> 8);
        let at = (split as u64) << self.count;
        let bit = self.value >= at;
        if bit {
            self.value -= at;
            self.width -= split;
        } else {
            self.width = split;
        }
        let shift = self.width.leading_zeros() - 24;
        self.width <<= shift;
        self.count -= shift as i32;
        bit
    }

    fn flag(&mut self) -> bool {
        self.bit(128)
    }

    /// Reads a number of n bits, the first the largest
    fn number(&mut self, n: usize) -> i32 {
        (0..n).fold(0, |number, _| number << 1 | self.flag() as i32)
    }

    /// Reads a bit and, when it is 1, a number of n bits and its sign, or
    /// gives 0
    fn optional(&mut self, n: usize) -> i32 {
        if !self.flag() {
            return 0;
        }
        let number = self.number(n);
        if self.flag() { -number } else { number }
    }

    /// The error of a reader that went past the end of its data. A writer may
    /// leave out the last bytes when they are 0. And the error of data whose
    /// first byte is 255: the number the data is starts below the interval's
    /// width, which is 255.
    fn check(&self) -> R<()> {
        if self.data.first() == Some(&255) {
            return Err("Invalid data of the lossy WebP image.".into());
        }
        if self.past > 8 { Err(END.into()) } else { Ok(()) }
    }
}

/// The predictions of a macroblock and of its blocks of 4 by 4 pixels, in the
/// order of their numbers in the tables. The first four are of both.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The average of the pixels above and to the left
    Dc,
    /// The pixel above and that to the left, less the one between
    TrueMotion,
    /// The pixels above
    Vertical,
    /// The pixels to the left
    Horizontal,
    LeftDown,
    RightDown,
    VerticalRight,
    VerticalLeft,
    HorizontalDown,
    HorizontalUp,
    /// A macroblock whose 16 blocks have each their own
    Blocks4,
}

/// The factors of the first coefficient of a block and of the others, for the
/// blocks of the luma, of its averages, and of the chroma
#[derive(Clone, Copy, Default)]
struct Factors {
    luma: [i32; 2],
    averages: [i32; 2],
    chroma: [i32; 2],
}

/// The header of the frame
#[derive(Default)]
struct Header {
    segmented: bool, // If a macroblock has one of four levels
    reads_segments: bool,
    segment_absolute: bool,
    segment_quantity: [i32; 4],
    segment_level: [i32; 4],
    segment_chances: [u8; 3],
    simple_filter: bool,
    filter_level: i32,
    sharpness: i32,
    filter_deltas: bool,
    intra_delta: i32,   // The change of the level of a macroblock, all of a key frame
    blocks4_delta: i32, // and of one whose blocks have each a prediction
    factors: [Factors; 4],
    skip_chance: Option<u8>,
    chances: Vec<u8>, // By the kind of the block, the band, the context and the node
}

/// A plane of the image, with a column to the left and a row above of the
/// pixels outside it, and four pixels to the right in the rows of the luma
struct Plane {
    pixels: Vec<u8>,
    stride: usize,
}

/// The planes of an image and its size
pub(crate) struct Planes {
    y: Plane,
    u: Plane,
    v: Plane,
    width: usize,
    height: usize,
}

struct Decoder<'a> {
    columns: usize, // Of macroblocks, 16 by 16 pixels
    rows: usize,
    header: Header,
    planes: Planes,
    bools: Bools<'a>,       // The predictions
    above_modes: Vec<Mode>, // The predictions of the blocks above, four a macroblock
    left_modes: [Mode; 4],
    above_full: Vec<[u8; 9]>, // If the blocks above had coefficients: 4 Y, 2 U, 2 V and 1 of the averages
    left_full: [u8; 9],
    filters: Vec<(i32, bool)>, // The level of each macroblock, and if the edges of the blocks in it are smoothed too
    coefficients: [[i16; 16]; 25], // Of the 16 blocks of Y, the 4 of U, the 4 of V and the averages
    has_block: [bool; 25],     // The blocks with coefficients other than 0
    modes: [Mode; 16],         // The predictions of the blocks of the macroblock
}

/// The planes of a lossy image
pub(crate) fn decode(data: &[u8], width: usize, height: usize) -> R<Planes> {
    let size = u24(data, 0) >> 5;
    let data = &data[10..];
    let mut bools = Bools::new(data.get(..size).ok_or(END)?);
    let (header, mut parts) = Header::read(&mut bools, &data[size..])?;
    let (columns, rows) = (width.div_ceil(16), height.div_ceil(16));
    let planes = Planes {
        y: Plane::new(16 * columns + 5, 16 * rows),
        u: Plane::new(8 * columns + 1, 8 * rows),
        v: Plane::new(8 * columns + 1, 8 * rows),
        width,
        height,
    };
    let mut d = Decoder {
        columns,
        rows,
        header,
        planes,
        bools,
        above_modes: vec![Mode::Dc; 4 * columns],
        left_modes: [Mode::Dc; 4],
        above_full: vec![[0; 9]; columns],
        left_full: [0; 9],
        filters: Vec::with_capacity(columns * rows),
        coefficients: [[0; 16]; 25],
        has_block: [false; 25],
        modes: [Mode::Dc; 16],
    };
    let count = parts.len();
    for row in 0..rows {
        d.left_modes = [Mode::Dc; 4];
        d.left_full = [0; 9];
        let part = &mut parts[row % count];
        for column in 0..columns {
            d.read_macroblock(row, column, part);
        }
        d.bools.check()?;
        part.check()?;
    }
    if d.header.filter_level > 0 {
        d.smooth();
    }
    Ok(d.planes)
}

impl Header {
    /// Reads the header, and finds the parts of the coefficients
    fn read<'a>(r: &mut Bools, data: &'a [u8]) -> R<(Header, Vec<Bools<'a>>)> {
        let mut h = Header { segment_chances: [255; 3], ..Header::default() };
        r.check()?;
        r.number(2); // The color space, of which there is one, and if values can be past 255
        h.segmented = r.flag();
        if h.segmented {
            h.reads_segments = r.flag();
            if r.flag() {
                h.segment_absolute = r.flag();
                h.segment_quantity = std::array::from_fn(|_| r.optional(7));
                h.segment_level = std::array::from_fn(|_| r.optional(6));
            }
            if h.reads_segments {
                for chance in &mut h.segment_chances {
                    if r.flag() {
                        *chance = r.number(8) as u8;
                    }
                }
            }
        }
        h.simple_filter = r.flag();
        h.filter_level = r.number(6);
        h.sharpness = r.number(3);
        h.filter_deltas = r.flag();
        if h.filter_deltas && r.flag() {
            // Four of the frame a macroblock is predicted from, the first this
            // one, and four of its prediction, the first that of 16 blocks
            let deltas: [i32; 8] = std::array::from_fn(|_| r.optional(6));
            (h.intra_delta, h.blocks4_delta) = (deltas[0], deltas[4]);
        }
        let parts = parts_of(data, 1 << r.number(2))?;
        h.read_factors(r);
        r.number(1); // If the probabilities are kept for the next frame
        h.chances = CHANCES.to_vec();
        for (chance, &update) in h.chances.iter_mut().zip(&CHANCE_UPDATES) {
            if r.bit(update) {
                *chance = r.number(8) as u8;
            }
        }
        h.skip_chance = r.flag().then(|| r.number(8) as u8);
        r.check()?;
        Ok((h, parts))
    }

    /// Reads the factors of the coefficients, one set or one for each of the
    /// four segments
    fn read_factors(&mut self, r: &mut Bools) {
        let common = r.number(7);
        let deltas: [i32; 5] = std::array::from_fn(|_| r.optional(4));
        for (factors, quantity) in self.factors.iter_mut().zip(self.segment_quantity) {
            let index = match (self.segmented, self.segment_absolute) {
                (false, _) => common,
                (true, true) => quantity,
                (true, false) => common + quantity,
            };
            let first = |delta: i32| FIRST_FACTORS[(index + delta).clamp(0, 127) as usize] as i32;
            let other = |delta: i32| OTHER_FACTORS[(index + delta).clamp(0, 127) as usize] as i32;
            factors.luma = [first(deltas[0]), other(0)];
            factors.averages = [2 * first(deltas[1]), (other(deltas[2]) * 155 / 100).max(8)];
            factors.chroma = [first(deltas[3]).min(132), other(deltas[4])];
        }
    }

    /// Reads the coefficients of a block, times their factors, from the first
    /// given, or gives false for a block that ends before the first. The context
    /// is how many of the blocks above and to the left had any.
    fn read_block(
        &self,
        r: &mut Bools,
        kind: usize,
        context: u8,
        first: usize,
        factors: [i32; 2],
        block: &mut [i16; 16],
    ) -> bool {
        let chances_at = |i: usize, context: usize| -> &[u8; 11] {
            let at = 264 * kind + 33 * BANDS[i] as usize + 11 * context;
            self.chances[at..].first_chunk().expect("eleven for each")
        };
        let mut chances = chances_at(first, context as usize);
        if !r.bit(chances[0]) {
            return false;
        }
        let mut i = first;
        loop {
            // A coefficient of 0 is not the last, so the end is not asked after it
            if !r.bit(chances[1]) {
                i += 1;
                if i == 16 {
                    return true;
                }
                chances = chances_at(i, 0);
                continue;
            }
            let value = if r.bit(chances[2]) { read_value(r, chances) } else { 1 };
            let next = if value > 1 { 2 } else { 1 };
            let value = if r.flag() { -value } else { value };
            // In 16 bits, as the specification has it
            block[ZIGZAG[i] as usize] = (value * factors[i.min(1)]) as i16;
            i += 1;
            if i == 16 {
                return true;
            }
            chances = chances_at(i, next);
            if !r.bit(chances[0]) {
                return true;
            }
        }
    }

    /// The level the edges of a macroblock are smoothed at
    fn level_of(&self, segment: usize, mode: Mode) -> i32 {
        let mut level = self.filter_level;
        if self.segmented {
            level = self.segment_level[segment] + if self.segment_absolute { 0 } else { level };
            level = level.clamp(0, 63);
        }
        if self.filter_deltas {
            level += self.intra_delta;
            if mode == Mode::Blocks4 {
                level += self.blocks4_delta;
            }
            level = level.clamp(0, 63);
        }
        level
    }
}

/// The parts of the coefficients, whose lengths, but for the last, come before
/// them
fn parts_of(data: &[u8], count: usize) -> R<Vec<Bools<'_>>> {
    let (lengths, mut data) = data.split_at_checked(3 * (count - 1)).ok_or(END)?;
    let mut parts = Vec::with_capacity(count);
    for i in 0..count - 1 {
        let (part, rest) = data.split_at_checked(u24(lengths, 3 * i)).ok_or(END)?;
        parts.push(Bools::new(part));
        data = rest;
    }
    parts.push(Bools::new(data));
    Ok(parts)
}

/// Reads a coefficient of 2 or more, without its sign
fn read_value(r: &mut Bools, chances: &[u8; 11]) -> i32 {
    if !r.bit(chances[3]) {
        return if r.bit(chances[4]) { 3 + r.bit(chances[5]) as i32 } else { 2 };
    }
    // The ranges of the values, each with the probabilities of its bits
    let kind = if !r.bit(chances[6]) {
        r.bit(chances[7]) as usize
    } else if !r.bit(chances[8]) {
        2 + r.bit(chances[9]) as usize
    } else {
        4 + r.bit(chances[10]) as usize
    };
    let extra = EXTRA_CHANCES[kind].iter().fold(0, |value, &chance| value << 1 | r.bit(chance) as i32);
    EXTRA_BASES[kind] as i32 + extra
}

/// Reads the prediction of a block of 4 by 4 pixels
fn read_block_mode(r: &mut Bools, chances: &[u8]) -> Mode {
    if !r.bit(chances[0]) {
        Mode::Dc
    } else if !r.bit(chances[1]) {
        Mode::TrueMotion
    } else if !r.bit(chances[2]) {
        Mode::Vertical
    } else if !r.bit(chances[3]) {
        if !r.bit(chances[4]) {
            Mode::Horizontal
        } else if !r.bit(chances[5]) {
            Mode::RightDown
        } else {
            Mode::VerticalRight
        }
    } else if !r.bit(chances[6]) {
        Mode::LeftDown
    } else if !r.bit(chances[7]) {
        Mode::VerticalLeft
    } else if !r.bit(chances[8]) {
        Mode::HorizontalDown
    } else {
        Mode::HorizontalUp
    }
}

impl Decoder<'_> {
    /// Reads a macroblock, its predictions and its coefficients, and draws it
    fn read_macroblock(&mut self, row: usize, column: usize, part: &mut Bools) {
        let r = &mut self.bools;
        let mut segment = 0;
        if self.header.reads_segments {
            let chances = self.header.segment_chances;
            segment = if r.bit(chances[0]) { 2 + r.bit(chances[2]) as usize } else { r.bit(chances[1]) as usize };
        }
        let skipped = self.header.skip_chance.is_some_and(|chance| r.bit(chance));
        let mode = self.read_luma_mode(column);
        let r = &mut self.bools;
        let chroma_mode = if !r.bit(142) {
            Mode::Dc
        } else if !r.bit(114) {
            Mode::Vertical
        } else if !r.bit(183) {
            Mode::Horizontal
        } else {
            Mode::TrueMotion
        };

        let mut coded = false;
        self.has_block = [false; 25];
        if skipped {
            // The averages of a macroblock without them are those of the last
            // one that has them
            let last = if mode == Mode::Blocks4 { 8 } else { 9 };
            self.above_full[column][..last].fill(0);
            self.left_full[..last].fill(0);
        } else {
            self.coefficients = [[0; 16]; 25];
            coded = self.read_coefficients(part, mode, column, segment);
        }
        self.filters.push((self.header.level_of(segment, mode), coded || mode == Mode::Blocks4));

        let plane = &mut self.planes.y;
        let at = plane.at(16 * column, 16 * row);
        if mode == Mode::Blocks4 {
            self.draw_blocks(at, row, column);
        } else {
            plane.predict(at, 16, mode, row > 0, column > 0);
            for i in (0..16).filter(|&i| self.has_block[i]) {
                plane.add_block(at + 4 * (i >> 2) * plane.stride + 4 * (i & 3), &self.coefficients[i]);
            }
        }
        for (plane, first) in [(&mut self.planes.u, 16), (&mut self.planes.v, 20)] {
            let at = plane.at(8 * column, 8 * row);
            plane.predict(at, 8, chroma_mode, row > 0, column > 0);
            for i in (0..4).filter(|&i| self.has_block[first + i]) {
                plane.add_block(at + 4 * (i >> 1) * plane.stride + 4 * (i & 1), &self.coefficients[first + i]);
            }
        }
    }

    /// Reads the prediction of the luma of a macroblock, and those of its
    /// blocks, each by those above and to the left of it
    fn read_luma_mode(&mut self, column: usize) -> Mode {
        let r = &mut self.bools;
        let above = &mut self.above_modes[4 * column..4 * column + 4];
        if !r.bit(145) {
            for (i, mode) in self.modes.iter_mut().enumerate() {
                let (x, y) = (i & 3, i >> 2);
                let at = 9 * (10 * above[x] as usize + self.left_modes[y] as usize);
                *mode = read_block_mode(r, &MODE_CHANCES[at..at + 9]);
                above[x] = *mode;
                self.left_modes[y] = *mode;
            }
            return Mode::Blocks4;
        }
        let mode = match (r.bit(156), r) {
            (false, r) => {
                if r.bit(163) {
                    Mode::Vertical
                } else {
                    Mode::Dc
                }
            }
            (true, r) => {
                if r.bit(128) {
                    Mode::TrueMotion
                } else {
                    Mode::Horizontal
                }
            }
        };
        above.fill(mode);
        self.left_modes = [mode; 4];
        mode
    }

    /// Reads the coefficients of the blocks of a macroblock, and gives whether it
    /// has any
    fn read_coefficients(&mut self, r: &mut Bools, mode: Mode, column: usize, segment: usize) -> bool {
        let factors = self.header.factors[segment];
        let above = &mut self.above_full[column];
        let left = &mut self.left_full;
        let mut coded = false;
        let (mut kind, mut first) = (3, 0); // Of the blocks of the luma: whole, or without their averages
        if mode != Mode::Blocks4 {
            (kind, first) = (0, 1);
            let averages = &mut self.coefficients[24];
            let full = self.header.read_block(r, 1, above[8] + left[8], 0, factors.averages, averages);
            (above[8], left[8]) = (full as u8, full as u8);
            if full {
                coded = true;
                for (i, average) in undo_averages(&self.coefficients[24]).into_iter().enumerate() {
                    self.coefficients[i][0] = average;
                    self.has_block[i] = average != 0;
                }
            }
        }
        for i in 0..24 {
            // Four across and four down of Y, and then two and two of U and of V
            let (x, y, kind, first, factors) = if i < 16 {
                (i & 3, i >> 2, kind, first, factors.luma)
            } else {
                let plane = if i < 20 { 4 } else { 6 };
                (plane + (i & 1), plane + (i >> 1 & 1), 2, 0, factors.chroma)
            };
            let full = self.header.read_block(r, kind, above[x] + left[y], first, factors, &mut self.coefficients[i]);
            (above[x], left[y]) = (full as u8, full as u8);
            if full {
                coded = true;
                self.has_block[i] = true;
            }
        }
        coded
    }

    /// Draws the luma of a macroblock whose blocks have each a prediction
    fn draw_blocks(&mut self, at: usize, row: usize, column: usize) {
        let plane = &mut self.planes.y;
        let stride = plane.stride;
        // The four pixels above and to the right of the macroblock are those of its
        // blocks at the right that are lower too, as the macroblock there is not
        // drawn. There are none for the last of a row but the first
        let mut corner = [0u8; 4];
        corner.copy_from_slice(&plane.pixels[at - stride + 16..at - stride + 20]);
        if row > 0 && column == self.columns - 1 {
            corner = [plane.pixels[at - stride + 15]; 4];
        }
        for i in 0..16 {
            let block = at + 4 * (i >> 2) * stride + 4 * (i & 3);
            // The pixels to the left, from below, the corner and those above
            let mut edge = [0i32; 13];
            for (j, pixel) in edge[..4].iter_mut().enumerate() {
                *pixel = plane.pixels[block + (3 - j) * stride - 1] as i32;
            }
            for (j, pixel) in edge[4..].iter_mut().enumerate() {
                *pixel = match j {
                    5.. if i & 3 == 3 => corner[j - 5] as i32,
                    _ => plane.pixels[block - stride - 1 + j] as i32,
                };
            }
            plane.predict_block(block, self.modes[i], &edge);
            if self.has_block[i] {
                plane.add_block(block, &self.coefficients[i]);
            }
        }
    }

    /// Smooths the edges of the macroblocks and of the blocks in them, once all
    /// of them are drawn: for each the edge to its left, those down it, the edge
    /// above it and those across it
    fn smooth(&mut self) {
        let sharpness = self.header.sharpness;
        for (i, &(level, has_inner)) in self.filters.iter().enumerate().take(self.rows * self.columns) {
            if level == 0 {
                continue;
            }
            let (row, column) = (i / self.columns, i % self.columns);
            let mut inside = level; // The most two pixels on a side of the edge differ
            if sharpness > 0 {
                inside = (inside >> if sharpness > 4 { 2 } else { 1 }).min(9 - sharpness);
            }
            let inside = inside.max(1);
            let inner = 2 * level + inside; // The most the pixels across it do
            let outer = inner + 4;
            let steep = if level >= 40 { 2 } else { (level >= 15) as i32 };
            for (first, down) in [(column == 0, true), (row == 0, false)] {
                let mut planes = [(&mut self.planes.y, 16), (&mut self.planes.u, 8), (&mut self.planes.v, 8)];
                let planes = if self.header.simple_filter { &mut planes[..1] } else { &mut planes[..] };
                for (plane, size) in planes {
                    // The pixels across the edge are a step from one another, and
                    // those along it another step
                    let (across, along) = if down { (1, plane.stride) } else { (plane.stride, 1) };
                    let at = plane.at(*size * column, *size * row);
                    for edge in (0..*size).step_by(4) {
                        if if edge == 0 { first } else { !has_inner } {
                            continue;
                        }
                        let limit = if edge == 0 { outer } else { inner };
                        for j in 0..*size {
                            let at = at + edge * across + j * along;
                            if self.header.simple_filter {
                                if !plane.edge_differs(at, across, limit) {
                                    plane.smooth_pair(at, across, true);
                                }
                            } else if plane.is_smooth(at, across, limit, inside) {
                                let steep = plane.is_steep(at, across, steep);
                                if edge == 0 {
                                    plane.smooth_outer(at, across, steep);
                                } else {
                                    plane.smooth_inner(at, across, steep);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Undoes the Walsh-Hadamard transform of the averages of the 16 blocks of the
/// luma, each the first coefficient of its block
fn undo_averages(block: &[i16; 16]) -> [i16; 16] {
    let mut t = [0i32; 16];
    let short = |value: i32| value as i16 as i32;
    for i in 0..4 {
        let [i0, i1, i2, i3] = [block[i], block[4 + i], block[8 + i], block[12 + i]].map(i32::from);
        let (a, b, c, d) = (i0 + i3, i1 + i2, i1 - i2, i0 - i3);
        t[i] = short(a + b);
        t[4 + i] = short(c + d);
        t[8 + i] = short(a - b);
        t[12 + i] = short(d - c);
    }
    let mut out = [0; 16];
    for (t, out) in t.as_chunks::<4>().0.iter().zip(out.as_chunks_mut::<4>().0) {
        let (a, b, c, d) = (t[0] + t[3] + 3, t[1] + t[2], t[1] - t[2], t[0] - t[3] + 3);
        *out = [a + b, c + d, a - b, d - c].map(|sum| (sum >> 3) as i16);
    }
    out
}

/// Undoes the cosine transform of four values
fn undo_cosine(i0: i32, i1: i32, i2: i32, i3: i32) -> [i32; 4] {
    const COSINE: i32 = 20091; // sqrt(2)*cos(pi/8) - 1, of 65,536
    const SINE: i32 = 35468; // sqrt(2)*sin(pi/8), of 65,536
    let (a, b) = (i0 + i2, i0 - i2);
    let c = ((i1 * SINE) >> 16) - i3 - ((i3 * COSINE) >> 16);
    let d = i1 + ((i1 * COSINE) >> 16) + ((i3 * SINE) >> 16);
    [a + d, b + c, b - c, a - d]
}

/// The value kept to a signed byte
fn signed(value: i32) -> i32 {
    value.clamp(-128, 127)
}

impl Plane {
    /// A plane with 127 above the image and 129 to its left
    fn new(stride: usize, rows: usize) -> Plane {
        let mut pixels = vec![0u8; stride * (rows + 1)];
        pixels[..stride].fill(127);
        for pixel in pixels[stride..].iter_mut().step_by(stride) {
            *pixel = 129;
        }
        Plane { pixels, stride }
    }

    /// Where the pixel is
    fn at(&self, x: usize, y: usize) -> usize {
        (y + 1) * self.stride + x + 1
    }

    fn get(&self, at: usize) -> i32 {
        self.pixels[at] as i32
    }

    /// Adds the change to a pixel, kept to a byte
    fn change(&mut self, at: usize, change: i32) {
        self.pixels[at] = clamp(self.get(at) + change);
    }

    /// Undoes the cosine transform of a block of 4 by 4 pixels and adds it to the
    /// prediction
    fn add_block(&mut self, at: usize, block: &[i16; 16]) {
        let mut t = [[0i32; 4]; 4];
        for i in 0..4 {
            let column = undo_cosine(block[i].into(), block[4 + i].into(), block[8 + i].into(), block[12 + i].into());
            for (row, value) in t.iter_mut().zip(column) {
                row[i] = value as i16 as i32;
            }
        }
        for (y, t) in t.iter().enumerate() {
            let row = undo_cosine(t[0] + 4, t[1], t[2], t[3]);
            for (x, value) in row.into_iter().enumerate() {
                self.change(at + y * self.stride + x, value >> 3);
            }
        }
    }

    /// Draws the prediction of a square, 16 pixels of the luma or 8 of the
    /// chroma, from the row above it and the column to its left
    fn predict(&mut self, at: usize, size: usize, mode: Mode, has_above: bool, has_left: bool) {
        let stride = self.stride;
        let above = at - stride;
        match mode {
            Mode::Vertical => {
                for y in 0..size {
                    self.pixels.copy_within(above..above + size, at + y * stride);
                }
            }
            Mode::Horizontal => {
                for row in (0..size).map(|y| at + y * stride) {
                    let left = self.pixels[row - 1];
                    self.pixels[row..row + size].fill(left);
                }
            }
            Mode::TrueMotion => self.predict_true_motion(at, size),
            _ => {
                // The average of the pixels that are in the image
                let (mut sum, mut count) = (0, 0);
                if has_above {
                    sum += (above..above + size).map(|i| self.get(i)).sum::<i32>();
                    count += size as i32;
                }
                if has_left {
                    sum += (0..size).map(|y| self.get(at + y * stride - 1)).sum::<i32>();
                    count += size as i32;
                }
                let average = if count > 0 { (sum + count / 2) / count } else { 128 };
                for row in (0..size).map(|y| at + y * stride) {
                    self.pixels[row..row + size].fill(average as u8);
                }
            }
        }
    }

    /// Draws a square, each pixel the one above the square and the one to its
    /// left, less the one at the corner
    fn predict_true_motion(&mut self, at: usize, size: usize) {
        let above = at - self.stride;
        let corner = self.get(above - 1);
        for row in (0..size).map(|y| at + y * self.stride) {
            let change = self.get(row - 1) - corner;
            for x in 0..size {
                self.pixels[row + x] = clamp(self.get(above + x) + change);
            }
        }
    }

    /// Draws the prediction of a block of 4 by 4 pixels from its edge: the four
    /// pixels to its left from below, the corner, and eight above
    fn predict_block(&mut self, at: usize, mode: Mode, edge: &[i32; 13]) {
        if mode == Mode::TrueMotion {
            return self.predict_true_motion(at, 4);
        }
        // The average of three pixels of the edge, the one in the middle twice,
        // that of two, and that of the last two to the left
        let three = |i: usize| (edge[i - 1] + 2 * edge[i] + edge[i + 1] + 2) >> 2;
        let two = |i: usize| (edge[i] + edge[i + 1] + 1) >> 1;
        let last_left = (edge[1] + 3 * edge[0] + 2) >> 2;
        let average = (edge[..4].iter().sum::<i32>() + edge[5..9].iter().sum::<i32>() + 4) >> 3;
        for y in 0..4 {
            for x in 0..4 {
                let pixel = match mode {
                    Mode::Vertical => three(5 + x),
                    Mode::Horizontal if y == 3 => last_left,
                    Mode::Horizontal => three(3 - y),
                    Mode::LeftDown if x + y == 6 => (edge[11] + 3 * edge[12] + 2) >> 2,
                    Mode::LeftDown => three(6 + x + y),
                    Mode::RightDown => three(4 + x - y),
                    // Two pixels down for one across: along the row above, between
                    // its pixels in the even rows, and then down the column to the
                    // left
                    Mode::VerticalRight => match (2 * x).checked_sub(y) {
                        None => three(5 + 2 * x - y),
                        Some(place) if place & 1 == 0 => two(4 + place / 2),
                        Some(place) => three(5 + place / 2),
                    },
                    // The same, across for down
                    Mode::HorizontalDown => match (2 * y).checked_sub(x) {
                        None => three(3 + x - 2 * y),
                        Some(place) if place & 1 == 0 => two(3 - place / 2),
                        Some(place) => three(3 - place / 2),
                    },
                    Mode::VerticalLeft if x == 3 && y >= 2 => three(8 + y), // These two do not follow the others
                    Mode::VerticalLeft if y & 1 == 0 => two(5 + x + y / 2),
                    Mode::VerticalLeft => three(6 + x + y / 2),
                    Mode::HorizontalUp => match 2 * y + x {
                        6.. => edge[0],
                        5 => last_left,
                        place if place & 1 == 0 => two(2 - place / 2),
                        place => three(2 - place / 2),
                    },
                    _ => average,
                };
                self.pixels[at + y * self.stride + x] = pixel as u8;
            }
        }
    }

    /// How much the pixels at the two offsets differ
    fn difference(&self, a: usize, b: usize) -> i32 {
        self.pixels[a].abs_diff(self.pixels[b]).into()
    }

    /// Whether the two pixels on each side of the edge differ by more than the
    /// limit
    fn edge_differs(&self, at: usize, across: usize, limit: i32) -> bool {
        2 * self.difference(at - across, at) + (self.difference(at - 2 * across, at + across) >> 1) > limit
    }

    /// Whether the four pixels on each side of the edge differ little enough from
    /// the next for the edge to be smoothed
    fn is_smooth(&self, at: usize, across: usize, limit: i32, inside: i32) -> bool {
        !self.edge_differs(at, across, limit)
            && (0..3).all(|i| {
                self.difference(at + i * across, at + (i + 1) * across) <= inside
                    && self.difference(at - (i + 1) * across, at - (i + 2) * across) <= inside
            })
    }

    /// Whether the two pixels on a side of the edge differ by more than the limit
    fn is_steep(&self, at: usize, across: usize, limit: i32) -> bool {
        self.difference(at - 2 * across, at - across) > limit || self.difference(at + across, at) > limit
    }

    /// Brings the two pixels at the edge closer, by the pixels past them too when
    /// wide is true, and gives the change
    fn smooth_pair(&mut self, at: usize, across: usize, wide: bool) -> i32 {
        let mut change = 3 * (self.get(at) - self.get(at - across));
        if wide {
            change += signed(self.get(at - 2 * across) - self.get(at + across));
        }
        let change = signed(change);
        let after = signed(change + 4) >> 3;
        self.change(at - across, signed(change + 3) >> 3);
        self.change(at, -after);
        after
    }

    /// Smooths the edge between two macroblocks
    fn smooth_outer(&mut self, at: usize, across: usize, steep: bool) {
        if steep {
            self.smooth_pair(at, across, true);
            return;
        }
        let w = signed(self.get(at - 2 * across) - self.get(at + across));
        let w = signed(w + 3 * (self.get(at) - self.get(at - across)));
        for (i, part) in [27, 18, 9].into_iter().enumerate() {
            let change = (part * w + 63) >> 7;
            self.change(at - (i + 1) * across, change);
            self.change(at + i * across, -change);
        }
    }

    /// Smooths the edge between two blocks of a macroblock
    fn smooth_inner(&mut self, at: usize, across: usize, steep: bool) {
        let change = (self.smooth_pair(at, across, steep) + 1) >> 1;
        if !steep {
            self.change(at - 2 * across, change);
            self.change(at + across, -change);
        }
    }
}

impl Planes {
    /// Writes the red, green and blue of a row. The chroma, a pixel for two by two
    /// of the luma, is weighed by its distance: 9 parts of the nearest, 3 of each
    /// of the two beside it and 1 of the one across.
    pub(crate) fn colors(&self, y: usize, rgb: &mut [u8]) {
        let beside = |i: usize, size: usize| {
            let near = i / 2;
            (near, if i & 1 == 1 { (near + 1).min(size.div_ceil(2) - 1) } else { near.saturating_sub(1) })
        };
        let luma = &self.y.pixels[self.y.at(0, y)..];
        let (near, far) = beside(y, self.height);
        let (near, far) = (self.u.at(0, near), self.u.at(0, far));
        for (x, (rgb, &luma)) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(luma).enumerate() {
            let (a, b) = beside(x, self.width);
            let chroma = |plane: &Plane| {
                let sum = 9 * plane.get(near + a) + 3 * plane.get(near + b) + 3 * plane.get(far + a);
                ((sum + plane.get(far + b) + 8) >> 4) - 128
            };
            let (u, v) = (chroma(&self.u), chroma(&self.v));
            // ITU-R BT.601, whose luma is 16 to 235, in parts of 65,536
            let c = 76309 * (luma as i32 - 16) + 32768;
            *rgb = [c + 104597 * v, c - 25675 * u - 53279 * v, c + 132201 * u].map(|value| clamp(value >> 16));
        }
    }
}
