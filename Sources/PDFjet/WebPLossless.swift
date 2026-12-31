/*
 * WebPLossless.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The decoder of a lossless WebP image, and of the alpha of a lossy one.
final class WebPLossless {
    private static let literals = 256       // The values of a color, before the lengths in the first code
    private static let lengths = 24
    private static let tableBits = 8

    private static let redBlue: UInt32 = 0x00FF00FF
    private static let alphaGreen: UInt32 = 0xFF00FF00
    private static let black: UInt32 = 0xFF000000

    // The bits, the least of a byte first
    private let data: [UInt8]
    private let end: Int
    private var next: Int           // The next byte
    private var value: UInt64 = 0   // The bits read from the bytes and not yet taken
    private var count = 0           // How many they are; past the end of the data they are zeros
    private var past: Int64 = 0     // The zeros added past the end

    private init(_ data: [UInt8], _ at: Int, _ end: Int) {
        self.data = data
        self.next = at
        self.end = end
    }

    // Returns the size in the header of a lossless image, 5 bytes.
    static func sizeOf(_ buf: [UInt8], _ at: Int, _ end: Int) throws -> (Int, Int) {
        if end - at < 5 {
            throw WebPImage.end
        }
        if buf[at] != 0x2F {
            throw PDFjetError(message: "Invalid header of the lossless WebP image.")
        }
        let header = WebPImage.uint32(buf, at + 1)
        if header >> 29 != 0 {
            throw PDFjetError(message: "Unknown version of the lossless WebP image.")
        }
        return (Int(header & 0x3FFF) + 1, Int((header >> 14) & 0x3FFF) + 1)
    }

    // Makes at least 32 bits ready.
    private func fill() {
        while count < 32 {
            if next < end {
                value |= UInt64(data[next]) &<< UInt64(count)
                next += 1
            } else {
                past += 8
            }
            count += 8
        }
    }

    // Returns the number in the next n bits, at most 24.
    private func read(_ n: Int) -> Int {
        fill()
        let number = Int(value & ((1 << UInt64(n)) - 1))
        value >>= UInt64(n)
        count -= n
        return number
    }

    // Throws when bits past the end of the data were taken.
    private func check() throws {
        if past > Int64(count) {
            throw WebPImage.end
        }
    }

    private static let invalidCode = PDFjetError(message: "Invalid prefix code in the WebP image.")

    // Returns the n bits of the value from the last to the first.
    private static func reverse(_ value: Int, _ n: Int) -> Int {
        var reversed = 0
        for i in 0..<n {
            reversed = (reversed << 1) | ((value >> i) & 1)
        }
        return reversed
    }

    /// A prefix code: a table of the symbols of the codes of up to 8 bits, by the
    /// next bits, and the symbols of the longer ones in the order of their codes.
    private struct Code {
        var bits = 0            // Of the table
        var table: [UInt16]     // A symbol, shifted by 4, and the length of its code, or 0 for a longer one
        // Of the longer codes: how many have each length, and the symbols
        var counts = [UInt16]()
        var symbols = [UInt16]()
        var first = 0           // The first code of a bit more than the table

        // The prefix code whose symbols have codes of the lengths, 0 for a symbol
        // without one. The code has to be complete, but for that of one symbol,
        // which takes no bits.
        init(_ lengths: [Int]) throws {
            var numbers = [Int](repeating: 0, count: 16)
            var last = 0
            for (symbol, length) in lengths.enumerated() where length > 0 {
                numbers[length] += 1
                last = symbol
            }
            var used = 0
            var longest = 0
            var space = 0
            for length in 1..<16 {
                used += numbers[length]
                space += numbers[length] << (15 - length)
                if numbers[length] > 0 {
                    longest = length
                }
            }
            if used == 1 {
                table = [UInt16(last << 4)]
                return
            }
            if space != 1 << 15 {
                throw WebPLossless.invalidCode
            }
            bits = min(longest, WebPLossless.tableBits)
            var codes = [Int](repeating: 0, count: 16)      // The next code of each length
            var offsets = [Int](repeating: 0, count: 16)    // And the place of its symbol
            var code = 0
            var longer = 0
            for length in 1..<16 {
                code <<= 1
                codes[length] = code
                code += numbers[length]
                if length > bits {
                    offsets[length] = longer
                    longer += numbers[length]
                }
            }
            table = [UInt16](repeating: 0, count: 1 << bits)
            if longer > 0 {
                first = codes[bits + 1]
                symbols = [UInt16](repeating: 0, count: longer)
                counts = numbers[(bits + 1)...longest].map { UInt16($0) }
            }
            for (symbol, length) in lengths.enumerated() where length > 0 {
                if length > bits {
                    symbols[offsets[length]] = UInt16(symbol)
                    offsets[length] += 1
                    continue
                }
                // A code is read from its first bit, the least of the table's index
                let reversed = WebPLossless.reverse(codes[length], length)
                codes[length] += 1
                for i in stride(from: reversed, to: table.count, by: 1 << length) {
                    table[i] = UInt16((symbol << 4) | length)
                }
            }
        }
    }

    // Reads a symbol of the prefix code.
    @inline(__always)
    private func symbol(_ c: borrowing Code) throws -> Int {
        if count < 32 {
            fill()
        }
        let index = Int(truncatingIfNeeded: value & 0xFF) & (c.table.count - 1)
        let entry = Int(c.table[index])
        let length = entry & 15
        if length != 0 || c.bits == 0 {
            value &>>= UInt64(length)
            count -= length
            return entry >> 4
        }
        return try longSymbol(c, index)
    }

    // Reads a symbol whose code is longer than the table's.
    private func longSymbol(_ c: borrowing Code, _ index: Int) throws -> Int {
        // The codes of a length follow one another, and those of the next length
        // follow the last of them with a bit more
        var code = WebPLossless.reverse(index, c.bits)
        var rest = value >> UInt64(c.bits)
        var first = c.first
        var at = 0
        for i in 0..<c.counts.count {
            let number = Int(c.counts[i])
            code = (code << 1) | Int(rest & 1)
            rest >>= 1
            if code - first < number {
                value = rest
                count -= c.bits + i + 1
                return Int(c.symbols[at + code - first])
            }
            at += number
            first = (first + number) << 1
        }
        throw WebPLossless.invalidCode
    }

    // Reads a prefix code of the number of symbols.
    private func readCode(_ size: Int) throws -> Code {
        var lengths = [Int](repeating: 0, count: size)
        if read(1) == 1 {       // One or two symbols
            let two = read(1) == 1
            var symbol = read(1 + 7*read(1))
            // A distance has 40 symbols, and the numbers here can be larger
            if symbol >= size {
                throw WebPLossless.invalidCode
            }
            lengths[symbol] = 1
            if two {
                symbol = read(8)
                if symbol >= size {
                    throw WebPLossless.invalidCode
                }
                lengths[symbol] = 1
            }
            return try Code(lengths)
        }
        var codeLengths = [Int](repeating: 0, count: 19)
        let number = 4 + read(4)
        for i in 0..<number {
            codeLengths[Int(WebPTables.codeLengthOrder[i])] = read(3)
        }
        var left = size         // The lengths and the repeats to read
        if read(1) == 1 {
            left = 2 + read(2 + 2*read(3))
            if left > size {
                throw WebPLossless.invalidCode
            }
        }
        let code = try Code(codeLengths)
        var previous = 8
        var at = 0
        while at < size && left > 0 {
            left -= 1
            let symbol = try self.symbol(code)
            if symbol < 16 {
                lengths[at] = symbol
                at += 1
                if symbol != 0 {
                    previous = symbol
                }
                continue
            }
            var length = 0
            let `repeat`: Int
            if symbol == 16 {
                length = previous
                `repeat` = 3 + read(2)
            } else if symbol == 17 {
                `repeat` = 3 + read(3)
            } else {
                `repeat` = 11 + read(7)
            }
            if at + `repeat` > size {
                throw WebPLossless.invalidCode
            }
            for _ in 0..<`repeat` {
                lengths[at] = length
                at += 1
            }
        }
        return try Code(lengths)
    }

    /// The five prefix codes of a part of the image.
    private final class Group {
        let green: Code         // And of the lengths and the color cache
        let red: Code
        let blue: Code
        let alpha: Code
        let distance: Code

        init(_ r: WebPLossless, _ cacheSize: Int) throws {
            green = try r.readCode(WebPLossless.literals + WebPLossless.lengths + cacheSize)
            try r.check()
            red = try r.readCode(WebPLossless.literals)
            try r.check()
            blue = try r.readCode(WebPLossless.literals)
            try r.check()
            alpha = try r.readCode(WebPLossless.literals)
            try r.check()
            distance = try r.readCode(40)
            try r.check()
        }
    }

    // Returns the length or the distance of the prefix, with its bits.
    private func readLZ77(_ prefix: Int) -> Int {
        if prefix < 4 {
            return prefix + 1
        }
        let extra = (prefix - 2) >> 1
        return ((2 + (prefix & 1)) << extra) + read(extra) + 1
    }

    // Returns how many blocks of 1 << bits pixels the size takes.
    private static func blocksOf(_ size: Int, _ bits: Int) -> Int {
        return (size + (1 << bits) - 1) >> bits
    }

    // Reads the pixels of an image, or of one of the small images of its
    // transforms and its groups of codes, which has a single group.
    // The array has room for the pixels of the capacity, when they are more.
    private func readPixels(_ width: Int, _ height: Int, main: Bool, capacity: Int = 0) throws -> [UInt32] {
        var cacheBits = 0
        var cache = [UInt32]()
        if read(1) == 1 {
            cacheBits = read(4)
            if cacheBits < 1 || cacheBits > 11 {
                throw PDFjetError(message: "Invalid color cache in the WebP image.")
            }
            cache = [UInt32](repeating: 0, count: 1 << cacheBits)
        }
        // The groups by their number, and which of them each block has
        var groups = [Group?]()
        var blocks = [UInt32]()
        var blockBits = 0
        var blockColumns = 0
        if main && read(1) == 1 {
            blockBits = read(3) + 2
            blockColumns = WebPLossless.blocksOf(width, blockBits)
            blocks = try readPixels(blockColumns, WebPLossless.blocksOf(height, blockBits), main: false)
            var last = 0
            for i in 0..<blocks.count {
                blocks[i] = (blocks[i] >> 8) & 0xFFFF
                last = max(last, Int(blocks[i]))
            }
            var used = [Bool](repeating: false, count: last + 1)
            for block in blocks {
                used[Int(block)] = true
            }
            // A group no block has is read and not kept: the number of a block
            // can be 65,535 in an image of a few pixels
            for i in 0...last {
                let group = try Group(self, cache.count)
                groups.append(used[i] ? group : nil)
            }
        } else {
            groups.append(try Group(self, cache.count))
        }

        let size = width*height
        var pixels = [UInt32]()
        pixels.reserveCapacity(max(capacity, size))
        pixels.append(contentsOf: repeatElement(0, count: size))
        try pixels.withUnsafeMutableBufferPointer { pixels in
            var cached = 0          // The pixels in the color cache
            var at = 0
            var x = 0
            var y = 0
            var block = -1
            var group: Group! = groups[0]
            while at < size {
                if !blocks.isEmpty {
                    let number = Int(blocks[(y >> blockBits)*blockColumns + (x >> blockBits)])
                    if number != block {
                        block = number
                        group = groups[number]
                    }
                }
                let symbol = try self.symbol(group.green)
                if symbol < WebPLossless.literals {
                    let red = UInt32(try self.symbol(group.red))
                    let blue = UInt32(try self.symbol(group.blue))
                    let alpha = UInt32(try self.symbol(group.alpha))
                    pixels[at] = (alpha << 24) | (red << 16) | (UInt32(symbol) << 8) | blue
                    at += 1
                    x += 1
                } else if symbol < WebPLossless.literals + WebPLossless.lengths {
                    let length = readLZ77(symbol - WebPLossless.literals)
                    var distance = readLZ77(try self.symbol(group.distance))
                    if distance > 120 {
                        distance -= 120
                    } else {
                        distance = max(1, Int(WebPTables.distances[2*distance - 2])
                                + Int(WebPTables.distances[2*distance - 1])*width)
                    }
                    if distance > at || length > size - at {
                        try check()
                        throw PDFjetError(message: "Invalid distance in the WebP image.")
                    }
                    for i in at..<(at + length) {
                        pixels[i] = pixels[i - distance]
                    }
                    at += length
                    x += length
                } else {
                    while cached < at {
                        let pixel = pixels[cached]
                        cache[Int((pixel &* 0x1E35A7BD) >> UInt32(32 - cacheBits))] = pixel
                        cached += 1
                    }
                    pixels[at] = cache[symbol - WebPLossless.literals - WebPLossless.lengths]
                    at += 1
                    x += 1
                }
                if x >= width {
                    // A stream that ended is not read as zeros for all of the rows
                    try check()
                    y += x/width
                    x %= width
                }
            }
        }
        return pixels
    }

    /// What is undone after the pixels are read. The bits are of the size of a
    /// block, or of the pixels in one for a table, and the width is that of the
    /// image it gives.
    private enum Transform {
        /// A prediction of each pixel from those before it
        case predictor(bits: Int, width: Int, blocks: [UInt32])
        /// A prediction of its red and blue from its green
        case color(bits: Int, width: Int, blocks: [UInt32])
        /// Its green, subtracted from its red and blue
        case subtractGreen
        /// Its color, as a number in a table
        case colorTable(bits: Int, width: Int, colors: [UInt32])
    }

    // Returns the pixels of a lossless image, each its alpha, red, green and blue,
    // from the bytes after its size.
    static func decode(_ buf: [UInt8], _ from: Int, _ end: Int, _ width: Int, _ height: Int) throws -> [UInt32] {
        let r = WebPLossless(buf, from, end)
        var transforms = [Transform]()
        var seen = 0
        var columns = width     // Fewer when a table has several pixels in one
        while r.read(1) == 1 {
            let kind = r.read(2)
            if seen & (1 << kind) != 0 {
                throw PDFjetError(message: "Repeated transform in the WebP image.")
            }
            seen |= 1 << kind
            if kind < 2 {
                let bits = r.read(3) + 2
                let blocks = try r.readPixels(blocksOf(columns, bits), blocksOf(height, bits), main: false)
                transforms.append(kind == 0 ?
                        .predictor(bits: bits, width: columns, blocks: blocks) :
                        .color(bits: bits, width: columns, blocks: blocks))
            } else if kind == 2 {
                transforms.append(.subtractGreen)
            } else {
                let size = r.read(8) + 1
                var colors = try r.readPixels(size, 1, main: false)
                for i in 1..<max(1, size) {
                    colors[i] = add(colors[i], colors[i - 1])
                }
                // Transparent black past the colors
                colors += [UInt32](repeating: 0, count: 256 - size)
                let bits = (size <= 2) ? 3 : ((size <= 4) ? 2 : ((size <= 16) ? 1 : 0))
                transforms.append(.colorTable(bits: bits, width: columns, colors: colors))
                columns = blocksOf(columns, bits)
            }
        }
        var pixels = try r.readPixels(columns, height, main: true, capacity: width*height)
        try r.check()
        for transform in transforms.reversed() {
            switch transform {
            case .predictor(let bits, let width, let blocks):
                pixels.withUnsafeMutableBufferPointer { undoPredictor($0, bits, width, height, blocks) }
            case .color(let bits, let width, let blocks):
                pixels.withUnsafeMutableBufferPointer { undoColor($0, bits, width, height, blocks) }
            case .subtractGreen:
                pixels.withUnsafeMutableBufferPointer { pixels in
                    for i in 0..<pixels.count {
                        let pixel = pixels[i]
                        let green = (pixel >> 8) & 0xFF
                        pixels[i] = (pixel & alphaGreen) | (((pixel & redBlue) + ((green << 16) | green)) & redBlue)
                    }
                }
            case .colorTable(let bits, let width, let colors):
                undoColorTable(&pixels, bits, width, height, colors)
            }
        }
        return pixels
    }

    // Adds two pixels, each of the four values on its own.
    @inline(__always)
    private static func add(_ a: UInt32, _ b: UInt32) -> UInt32 {
        return (((a & alphaGreen) &+ (b & alphaGreen)) & alphaGreen) |
                (((a & redBlue) &+ (b & redBlue)) & redBlue)
    }

    // Returns the average of two pixels, each of the four values on its own and
    // rounded down.
    @inline(__always)
    private static func average(_ a: UInt32, _ b: UInt32) -> UInt32 {
        return (a & b) &+ (((a ^ b) & 0xFEFEFEFE) >> 1)
    }

    // Adds to each pixel its prediction from those before it.
    private static func undoPredictor(
            _ pixels: UnsafeMutableBufferPointer<UInt32>,
            _ bits: Int, _ width: Int, _ height: Int, _ blocks: [UInt32]) {
        pixels[0] = add(pixels[0], black)
        for i in 1..<max(1, width) {    // The top row, from the left
            pixels[i] = add(pixels[i], pixels[i - 1])
        }
        let blockColumns = blocksOf(width, bits)
        for y in 1..<max(1, height) {
            let row = y*width
            pixels[row] = add(pixels[row], pixels[row - width])     // The left column, from above
            let modes = (y >> bits)*blockColumns
            var x = 1
            while x < width {
                let mode = (blocks[modes + (x >> bits)] >> 8) & 0x0F
                let to = min(width, ((x >> bits) + 1) << bits)
                for i in (row + x)..<(row + to) {
                    // The pixel after the one above the last of a row is the
                    // first of the row, as the specification has it
                    pixels[i] = add(pixels[i], predict(mode,
                            pixels[i - 1], pixels[i - width], pixels[i - width - 1], pixels[i - width + 1]))
                }
                x = to
            }
        }
    }

    // Returns the prediction of a pixel from the one to its left, the one above it,
    // and those before and after that.
    @inline(__always)
    private static func predict(
            _ mode: UInt32, _ left: UInt32, _ above: UInt32, _ before: UInt32, _ after: UInt32) -> UInt32 {
        switch mode {
        case 1:
            return left
        case 2:
            return above
        case 3:
            return after
        case 4:
            return before
        case 5:
            return average(average(left, after), above)
        case 6:
            return average(left, before)
        case 7:
            return average(left, above)
        case 8:
            return average(before, above)
        case 9:
            return average(above, after)
        case 10:
            return average(average(left, before), average(above, after))
        case 11:
            return select(left, above, before)
        case 12:
            return clampFull(left, above, before)
        case 13:
            return clampHalf(average(left, above), before)
        default:
            return black
        }
    }

    // Returns the value of the pixel at the shift.
    @inline(__always)
    private static func part(_ pixel: UInt32, _ shift: UInt32) -> Int {
        return Int((pixel &>> shift) & 0xFF)
    }

    // Returns the left pixel or the one above, that closer to the sum of the two
    // less the one before.
    private static func select(_ left: UInt32, _ above: UInt32, _ before: UInt32) -> UInt32 {
        var toLeft = 0
        var toAbove = 0
        for i: UInt32 in 0..<4 {
            let b = part(before, 8*i)
            toLeft += abs(part(above, 8*i) - b)
            toAbove += abs(part(left, 8*i) - b)
        }
        return (toLeft < toAbove) ? left : above
    }

    // Returns a + b - c, each of the four values on its own.
    private static func clampFull(_ a: UInt32, _ b: UInt32, _ c: UInt32) -> UInt32 {
        var pixel: UInt32 = 0
        for i: UInt32 in 0..<4 {
            pixel |= UInt32(WebPImage.clamp(part(a, 8*i) + part(b, 8*i) - part(c, 8*i))) &<< (8*i)
        }
        return pixel
    }

    // Returns a + (a - b)/2, each of the four values on its own.
    private static func clampHalf(_ a: UInt32, _ b: UInt32) -> UInt32 {
        var pixel: UInt32 = 0
        for i: UInt32 in 0..<4 {
            let value = part(a, 8*i)
            // Rounded toward 0
            pixel |= UInt32(WebPImage.clamp(value + (value - part(b, 8*i))/2)) &<< (8*i)
        }
        return pixel
    }

    // Returns the change of a color for another, as the factor has it.
    @inline(__always)
    private static func change(_ factor: UInt32, _ color: Int) -> Int {
        return (Int(Int8(truncatingIfNeeded: factor))*Int(Int8(truncatingIfNeeded: color))) >> 5
    }

    // Adds to the red and the blue of each pixel their predictions, of the red from
    // the green and of the blue from the green and the red.
    private static func undoColor(
            _ pixels: UnsafeMutableBufferPointer<UInt32>,
            _ bits: Int, _ width: Int, _ height: Int, _ blocks: [UInt32]) {
        let blockColumns = blocksOf(width, bits)
        var i = 0
        for y in 0..<height {
            let row = (y >> bits)*blockColumns
            for x in 0..<width {
                let block = blocks[row + (x >> bits)]
                let pixel = pixels[i]
                let green = part(pixel, 8)
                let red = part(pixel, 16) + change(block, green)
                let blue = part(pixel, 0) + change(block >> 8, green) + change(block >> 16, red)
                pixels[i] = (pixel & alphaGreen) | (UInt32(red & 0xFF) << 16) | UInt32(blue & 0xFF)
                i += 1
            }
        }
    }

    // Makes the pixels those whose colors are those of the table at their green,
    // which has 1, 2, 4 or 8 of them. They are written over the others, from the last
    // to the first, as none is before the one it is made of.
    private static func undoColorTable(
            _ pixels: inout [UInt32], _ bits: Int, _ width: Int, _ height: Int, _ table: [UInt32]) {
        let columns = blocksOf(width, bits)
        let each = 8 >> bits    // The bits of a pixel
        pixels.append(contentsOf: repeatElement(0, count: width*height - pixels.count))
        pixels.withUnsafeMutableBufferPointer { pixels in
            var i = width*height - 1
            while i >= 0 {
                let (y, x) = (i/width, i % width)
                let green = part(pixels[y*columns + (x >> bits)], 8)
                let shift = (x & ((1 << bits) - 1))*each
                pixels[i] = table[(green >> shift) & ((1 << each) - 1)]
                i -= 1
            }
        }
    }
}
